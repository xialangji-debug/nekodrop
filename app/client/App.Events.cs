// SPDX-License-Identifier: GPL-2.0-only
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Text.Json.Nodes;
using System.Windows;
using System.Windows.Threading;
using Forms = System.Windows.Forms;

namespace NekoDrop;

public sealed partial class App
{
    internal static bool ShouldAutoAcceptOffer(string mode, bool localSend, bool untrustedName, bool trusted,
        bool waits, bool hasRelay, bool isContact, bool remembered, bool publicXiaomi = false)
    {
        if (localSend) return mode == "everyone";
        // Public Xiaomi mode has no account/contact identity, so only the
        // user's explicit "everyone" auto-accept choice accepts it unasked.
        if (publicXiaomi) return mode == "everyone";
        return (!untrustedName || trusted) &&
               (!waits || hasRelay || mode == "everyone" || mode == "contacts" && (isContact || trusted) || remembered);
    }

    /* How long a peer that is no longer being seen stays on the list, greyed out:
     * - the panel is closed: the hold, so reopening it shows the last list;
     * - a browse just restarted: the grace, because a peek sends one "peer_gone" per
     *   device before the browse has listed anything again;
     * - a browse is running: the confirmation window, enough for a driver hop to
     *   swallow a frame or two but not to leave a departed phone on the radar. */
    static readonly TimeSpan StaleHold = TimeSpan.FromMinutes(10);
    static readonly TimeSpan StaleGrace = TimeSpan.FromSeconds(20);
    static readonly TimeSpan StaleConfirm = TimeSpan.FromSeconds(5);
    DateTime _staleGraceUntil;

    void SweepStale()
    {
        var now = DateTime.UtcNow;
        var grace = !Model.Looking ? StaleHold : now < _staleGraceUntil ? StaleGrace : StaleConfirm;
        var cutoff = now - grace;
        foreach (var d in Model.Devices.Where(x => x.Stale && !x.Busy && x.Ask is null && x.StaleSince < cutoff).ToArray())
            Model.Devices.Remove(d);
    }

    void OnServiceState(JsonObject o)
    {
        var radio = (string?)o["radio"];
        // A radio (re)start recreates awdl0: the engine's sockets belong to the old
        // interface, so it starts over on the new one.
        // Not when the engine has no awdl0 yet (it binds to the new one by itself):
        // on a wake it was started a moment earlier, and a second start only sent a
        // goodbye to the iPhone (#32, #35).
        if (radio == "on" && _lastRadio != "on" && _lastRadio != "" && Settings.Discoverable &&
            !(Engine.Running && _engineIf < 0))
        {
            _airDropActive.Clear();
            SyncMtaRadioYield();
            _ = UpdateEngine(restart: true);
        }
        _lastRadio = radio ?? "";
        Model.RadioOn = radio == "on";
        var stateMode = (string?)o["effectiveMode"] ?? (string?)o["mode"] ?? "";
        var card = (string?)o["card"] ?? "";
        Model.Mode = (string?)o["mode"] ?? "";
        Model.ModeChanging = (bool?)o["modeChanging"] ?? false;
        Model.Channel = (int?)o["channel"] ?? 0;
        Model.RadioDeaf = (bool?)o["deaf"] ?? false;
        Model.Ssid = WifiPortal.ConnectedSsid(o);
        Model.Air = card == "" && stateMode != "off" ? "no_adapter" : radio switch
        {
            "on" => "ready",
            "starting" => "starting",
            "error" => "error",
            _ => stateMode == "off" ? "off" : "standby",
        };
        var channel = (int?)o["channel"] ?? 0;
        var wifi = (string?)o["wifi"] ?? "";
        var mode = (string?)o["mode"];
        Model.Status = radio switch
        {
            "on" => L.F("status.on", channel),
            "starting" => L.T("status.starting"),
            "error" => L.T("status.error"),
            _ => mode == "off" ? L.T("status.off") : L.T("status.standby"),
        };
        var fallback = (string?)o["concurrentFallback"] ?? "";
        Model.Detail = radio == "error" ? (string?)o["detail"] ?? "" :
            fallback != "" ? L.F("wifi.fallback", UnsupportedNetworkText(fallback)) :
            wifi == "" ? "" : wifi.StartsWith("unsupported") ? "Wi-Fi：" + wifi[13..] : "Wi-Fi：" + WifiText(wifi);
        Model.ModeNotice = radio == "error" || fallback != "" || wifi.StartsWith("unsupported") || wifi == "failed"
            ? Model.Detail : mode == "concurrent" && stateMode == "ondemand" ? L.T("mode.effectiveOnDemand") : "";
        _quickModes?.Observe(Model.Mode);
        Protocols.NotifyServiceState(o);
        RefreshTrayStatus();
    }

    /// <summary>Why nekodrop's station cannot join a network (#97), from the radio's reason code.</summary>
    public static string UnsupportedNetworkText(string code) => code switch
    {
        "gcmp-256" => L.T("wifi.unsupported.gcmp256"),
        "tkip-group" => L.T("wifi.unsupported.tkipGroup"),
        "24ghz-only" => L.T("wifi.unsupported.24ghzOnly"),
        "enterprise" => L.T("wifi.unsupported.enterprise"),
        "no-ccmp" => L.T("wifi.unsupported.noCcmp"),
        "wep-or-wpa" => L.T("wifi.unsupported.wep"),
        _ => code,
    };

    static string WifiText(string s) => s switch
    {
        "connected" => L.T("wifi.connected"),
        "failed" => L.T("wifi.failed"),
        "waiting for a beacon" or "authenticating" or "associating" or "4-way handshake" => L.T("wifi.connecting"),
        _ => s,
    };

    /// <summary>A protocol's worker went away: its requests, sends and devices end.</summary>
    void DropProtocol(Func<string, bool> request, Func<string, bool> peer, string protocol)
    {
        foreach (var req in _requests.Keys.Where(request).ToArray())
            OnEngine(new() { ["event"] = "lost", ["id"] = req, ["reason"] = "cancelled" });
        foreach (var tx in _sendInfo.Where(pair => peer(pair.Value.DeviceId)).Select(pair => pair.Key).ToArray())
            OnEngine(new() { ["event"] = "send", ["id"] = tx, ["state"] = "cancelled" });
        foreach (var stale in Model.Devices.Where(d => d.Protocol == protocol).ToList())
            Model.Devices.Remove(stale);
    }

    /// <summary>The protocol a request came in on, as the user knows it: the ask toast names it.</summary>
    string RequestProtocolName(string id) =>
        Plugins.ForRequest(id) is { } plugin ? plugin.Manifest.DisplayName : ProtocolDisplayName(Protocols.SpecForRequest(id)?.Name);

    internal static string ProtocolDisplayName(string? protocol) => protocol switch
    {
        null => "AirDrop",
        RelayEnd.Mta => L.T("mta.tag"),
        LocalSendEngine.ProtocolName => "LocalSend",
        QuickShareEngine.Protocol => "Quick Share",
        HuaweiShareEngine.Protocol => L.T("drag.proto.huawei"),
        XiaomiShareEngine.Protocol or XiaomiLyraShareEngine.ProtocolName => L.T("mx.tag"),
        _ => protocol,
    };

    void OnEngine(JsonObject o)
    {
        var ev = (string?)o["event"];
        var id = (string?)o["id"] ?? "";
        if (ev is not null && ev.StartsWith("plugin-stopped:", StringComparison.Ordinal))
        {
            if (Plugins.ForStopped(ev) is { } plugin) DropProtocol(plugin.IsRequest, plugin.IsPeer, plugin.Protocol);
            return;
        }
        switch (ev)
        {
            case "qs-stopped":
            case "hw-stopped":
            case "xiaomi-stopped":
            case "airdrop-stopped":
            {
                (Func<string, bool> Request, Func<string, bool> Peer, string Protocol) stopped = ev switch
                {
                    "hw-stopped" => (HuaweiShareEngine.IsRequest, HuaweiShareEngine.IsPeer, HuaweiShareEngine.Protocol),
                    "qs-stopped" => (QuickShareEngine.IsRequest, QuickShareEngine.IsPeer, QuickShareEngine.Protocol),
                    "xiaomi-stopped" => (XiaomiShareEngine.IsRequest, _ => false, XiaomiShareEngine.Protocol),
                    _ => (IsAirDropRequestId, IsAirDropPeer, "airdrop"),
                };
                DropProtocol(stopped.Request, stopped.Peer, stopped.Protocol);
                break;
            }
            case "pin":
                if (_sendInfo.TryGetValue(id, out var pending) && QuickShareEngine.IsPeer(pending.DeviceId) &&
                    (string?)o["pin"] is { Length: 4 } code && code.All(char.IsAsciiDigit) &&
                    Model.Devices.FirstOrDefault(d => d.Id == pending.DeviceId) is { } waiting)
                    waiting.Status = L.F("qs.pin", code);
                break;
            case "ready":
                /* A new engine (the watchdog starts one over when the radio
                 * moves channel and re-creates awdl0) knows no peers and is not
                 * looking: the old one's devices go, and an open window looks
                 * again (#9: the send window stayed empty after a move to 149). */
                foreach (var stale in Model.Devices.Where(x => !x.Busy && x.Protocol == "airdrop").ToList()) Model.Devices.Remove(stale);
                Model.DiscoveryBeaconUnavailable = false;
                Model.ContactsOnly = 0;
                if (HasLookingPanel) Engine.Look(true);
                break;
            case "unwilling":
                // Found, but it keeps its name to itself or refuses this PC's
                // certificate: Contacts Only. The engine never lists it (#205).
                Model.ContactsOnly = Math.Max(0, (int?)o["count"] ?? 0);
                break;
            case "receiving":
                /* Not receiving (ports or mDNS held, a socket error): the watchdog starts over after a while. */
                _notReceivingSince = (bool?)o["on"] == true ? null : _notReceivingSince ?? DateTime.UtcNow;
                break;
            case "peer":
            {
                var d = Model.Devices.FirstOrDefault(x => !x.ForAsk && DeviceRoster.SamePeer(x, id));
                var protocol = (string?)o["protocol"] ?? (MtaEngine.IsMtaPeer(id) ? "mta2" : LocalSendEngine.IsPeer(id) ? LocalSendEngine.ProtocolName :
                               QuickShareEngine.IsPeer(id) ? QuickShareEngine.Protocol : HuaweiShareEngine.IsPeer(id) ? HuaweiShareEngine.Protocol : "airdrop");
                var address = (string?)o["address"] ?? (protocol == "airdrop" ? id : "");
                if (d is null) Model.Devices.Add(d = new Device { Id = id });
                d.AirDropTargetId = protocol == "airdrop" ? (string?)o["targetId"] : null;
                if (!string.IsNullOrEmpty(address)) d.Address = address;
                d.Name = (string?)o["name"] ?? L.T("dev.apple");
                d.Model = (string?)o["model"] ?? "";
                var idle = d.Status == d.IdleStatus;
                d.ClearStale();
                d.Protocol = protocol;
                if (idle) d.Status = d.IdleStatus;
                // An ask may have arrived while this peer was not on the radar:
                // move that placeholder's request here instead of showing it twice.
                DeviceRoster.Adopt(Model.Devices, d);
                break;
            }
            case "peer_gone":
                var gone = Model.Devices.FirstOrDefault(x => x.Id == id);
                if (gone is null) break;
                /* Not removed here: the engine sends one "peer_gone" per device right before
                 * "looking: off", so this cannot tell "the phone left" from "the browse
                 * stopped" (the order is peer_gone first, so Model.Looking still says true).
                 * Mark it stale and let SweepStale decide: a browse that is running drops it
                 * after a few seconds unless a "peer" event brought it back, and a browse
                 * that stopped keeps the entry for the next time the panel opens. */
                if ((bool?)o["superseded"] == true && !gone.Busy && gone.Ask is null)
                {
                    Model.Devices.Remove(gone);
                    break;
                }
                gone.MarkStale();
                if (!gone.Busy && gone.Ask is null) gone.Status = L.T("dev.staleWaiting");
                break;
            case "asked":
            {
                Service.Touch();
                var isQuickShare = QuickShareEngine.IsRequest(id);
                // A self-reported name cannot authorize acceptance or a relay.
                var untrustedName = Protocols.IsUntrustedRequest(id);
                // Xiaomi Lyra verifies both peers with the same Xiaomi account
                // certificate before it publishes a file offer. Its display name
                // is still self-asserted, but the authenticated channel is strong
                // enough for the user's global auto-accept choice.
                var trusted = XiaomiLyraShareEngine.IsRequest(id) && (bool?)o["trusted"] == true;
                var publicXiaomi = XiaomiLyraShareEngine.IsRequest(id) && (bool?)o["public"] == true;
                var sender = (string?)o["sender"] ?? L.T("dev.someone");
                var model = (string?)o["model"] ?? "";
                var files = o["files"] as JsonArray;
                var linkCount = (int?)o["links"] ?? 0;
                var urls = o["urls"] as JsonArray;
                var waits = (bool?)o["waits"] ?? true;
                var isContact = (bool?)o["contact"] == true;
                var preview = MediaHelper.PrepareToastPreview((string?)o["icon"]);
                var what = Describe(files, linkCount, urls);
                if (isQuickShare)
                {
                    if ((string?)o["pin"] is not { Length: 4 } pin || !pin.All(char.IsAsciiDigit))
                    { Protocols.Answer(id, false); break; }
                    what += " · " + L.F("qs.pin", pin);
                }
                _askSender[id] = sender;
                if (!string.IsNullOrEmpty(preview)) _askIcon[id] = preview;
                var key = $"{sender}|{model}";
                // Remembered for Settings > Always accept from > Add (#45).
                if (!untrustedName && Settings.RecentSenders.FirstOrDefault() != key)
                {
                    Settings.RecentSenders.Remove(key);
                    Settings.RecentSenders.Insert(0, key);
                    if (Settings.RecentSenders.Count > 8) Settings.RecentSenders.RemoveRange(8, Settings.RecentSenders.Count - 8);
                    Settings.Save();
                }
                /* Relay: only the two chosen devices; anyone else is a normal receive. */
                var relayTo = untrustedName ? null : Relay.TargetFor(WorkingRelayRules, Relay.ProtocolOf(id), (string?)o["peer"], sender);
                if (relayTo is not null)
                {
                    _relayTo[id] = relayTo;
                    EngineLog($"relay: a rule sends {sender}'s files on to {relayTo.Label}");
                }
                var autoAccept = ShouldAutoAcceptOffer(Settings.AutoAcceptMode, LocalSendEngine.IsRequest(id),
                    untrustedName, trusted, waits, relayTo is not null, isContact, Settings.AlwaysAccept.Contains(key),
                    publicXiaomi);
                var peerId = (string?)o["peer"];
                var r = new Request
                {
                    Id = id,
                    Sender = sender,
                    Model = model,
                    What = what,
                    PeerId = peerId,
                    PeerAddress = (string?)o["address"] ?? (IsAirDropRequestId(id) ? peerId : null),
                    Receiving = autoAccept,
                    Status = autoAccept ? L.T("req.receiving") : L.T("req.waiting"),
                };
                _requests[id] = r;
                Model.Requests.Insert(0, r);
                AttachAsk(r);
                if (autoAccept)
                {
                    // Relay: find the other end while the sender is still uploading.
                    if (relayTo is not null) LookOn(relayTo.Protocol);
                    if (IsAirDropRequestId(id)) { _airDropActive.Add(id); SyncMtaRadioYield(); }
                    if (waits)
                    {
                        if (!Protocols.Answer(id, true)) Engine.Answer(id, true);
                    }
                }
                else
                {
                    if (Settings.FinderLook) ShowFinder();
                    if (!HasForegroundTransferWindow)
                        Shell.AskToast(
                            id, sender, what, preview,
                            allowAlways: !untrustedName,
                            protocol: RequestProtocolName(id));
                }
                break;
            }
            case "incoming":
                if (!_requests.TryGetValue(id, out var inc))
                {
                    inc = new Request
                    {
                        Id = id,
                        Sender = _askSender.GetValueOrDefault(id, L.T("dev.someone")),
                        Model = "",
                        What = L.T("what.some"),
                        PeerId = (string?)o["peer"],
                        PeerAddress = (string?)o["address"] ?? (IsAirDropRequestId(id) ? (string?)o["peer"] : null),
                        Receiving = true,
                        Status = L.T("req.receiving"),
                    };
                    _requests[id] = inc;
                    Model.Requests.Insert(0, inc);
                    AttachAsk(inc);
                }
                else
                {
                    // An engine that only learns the sender's address when the
                    // upload starts can move the request off its placeholder now.
                    var learned = false;
                    if (inc.PeerId is null && (string?)o["peer"] is { Length: > 0 } learnedPeer)
                    { inc.PeerId = learnedPeer; learned = true; }
                    if (inc.PeerAddress is null &&
                        ((string?)o["address"] ?? (IsAirDropRequestId(id) ? (string?)o["peer"] : null)) is { Length: > 0 } learnedAddress)
                    { inc.PeerAddress = learnedAddress; learned = true; }
                    if (learned) AttachAsk(inc);
                }
                var incDone = Num(o["done"]);
                var incTotal = Num(o["total"]);
                inc.ReceiveProgressKnown = incTotal > 0;
                inc.Progress = incTotal > 0 ? Math.Clamp(incDone / incTotal, 0, 1) : 0;
                var rxBase = incTotal > 0 ? L.F("req.receivingPct", inc.Progress) : L.T("req.receiving");
                var rxRate = Settings.ShowTransferSpeed ? UpdateSpeed(_rxSpeed, id, incDone) : null;
                inc.Status = rxRate is not null ? $"{rxBase} · {rxRate}" : rxBase;
                inc.Receiving = true;
                if (IsAirDropRequestId(id) && _airDropActive.Add(id)) SyncMtaRadioYield();
                Service.Touch();
                break;
            case "stored":
            {
                _rxSpeed.Remove(id);
                var hadRelay = _relayTo.Remove(id, out var relayEnd);
                _airDropActive.Remove(id);
                SyncMtaRadioYield();
                var folder = (string?)o["folder"] ?? Settings.SaveFolder;
                var from = _requests.TryGetValue(id, out var st) ? st.Sender : _askSender.GetValueOrDefault(id, "AirDrop");
                var askIcon = _askIcon.GetValueOrDefault(id);
                _askSender.Remove(id);
                _askIcon.Remove(id);
                if (st is not null) { _requests.Remove(id); Model.Requests.Remove(st); DetachAsk(st); }
                var names = new List<string>();
                if ((o["names"] as JsonArray ?? o["files"] as JsonArray) is { } stored)
                    foreach (var f in stored)
                    {
                        var name = f is JsonObject fo ? (string?)fo["name"] ?? "" : (string?)f ?? "";
                        if (!string.IsNullOrEmpty(name)) names.Add(name);
                    }
                var livePairs = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                var pairedMovies = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                if (o["live"] is JsonArray liveArr)
                    foreach (var entry in liveArr)
                        if (entry is JsonArray pair && pair.Count >= 2 &&
                            (string?)pair[0] is { Length: > 0 } still && (string?)pair[1] is { Length: > 0 } mov)
                        {
                            livePairs[still] = mov;
                            pairedMovies.Add(mov);
                        }
                // Also pair same-stem still + .mov/.mp4 within the same transfer if engine didn't tag .pvt.
                foreach (var n in names)
                {
                    if (!MediaHelper.IsImage(n) || livePairs.ContainsKey(n)) continue;
                    var stem = Path.GetFileNameWithoutExtension(n);
                    var mov = names.FirstOrDefault(m => MediaHelper.IsMotion(m) &&
                                                        string.Equals(Path.GetFileNameWithoutExtension(m), stem, StringComparison.OrdinalIgnoreCase));
                    if (mov is not null && pairedMovies.Add(mov)) livePairs[n] = mov;
                }
                var wireTimes = FileTimestamps.ParseStoredEventTimes(o["times"] as JsonObject);
                _ = HandleStoredAsync(id, from, folder, names, livePairs, pairedMovies, askIcon, hadRelay ? relayEnd : null, wireTimes);
                break;
            }
            case "lost":
                _relayTo.Remove(id);
                _airDropActive.Remove(id);
                SyncMtaRadioYield();
                _rxSpeed.Remove(id);
                _askSender.Remove(id);
                _askIcon.Remove(id);
                if (_requests.Remove(id, out var lost))
                {
                    Model.Requests.Remove(lost);
                    DetachAsk(lost);
                    var reason = (string?)o["reason"] ?? "";
                    var cancelled = string.Equals(reason, "cancelled", StringComparison.OrdinalIgnoreCase);
                    AddHistory(new TransferRecord
                    {
                        Direction = "received",
                        Peer = lost.Sender,
                        Name = lost.What,
                        Status = cancelled ? "cancelled" : "failed",
                        Error = cancelled ? "" : reason,
                    });
                    if (!cancelled && !HasForegroundTransferWindow)
                        Shell.DoneToast(id, L.F("done.lost", lost.Sender), reason, null);
                    if (_sendInfo.Count == 0 && _requests.Count == 0) Service.TransferDone();
                }
                break;
            case "send":
            {
                if (!_sendInfo.TryGetValue(id, out var info)) break;
                // Refresh the idle timer before a terminal event schedules quick release.
                Service.Touch();
                var d = Model.Devices.FirstOrDefault(x => x.Id == info.DeviceId);
                var state = (string?)o["state"];
                var reason = (string?)o["reason"] ?? "";
                if (state == "failed" && string.Equals(reason, "cancelled", StringComparison.OrdinalIgnoreCase))
                    state = "cancelled";
                var isAirDropSend = IsAirDropPeer(info.DeviceId);
                if (isAirDropSend && state is "sending" or "finishing" && _airDropActive.Add(id))
                    SyncMtaRadioYield();
                var failure = state == "failed" ? SendRules.FailureStatus(reason, info.Files) : "";
                var sent = state is "sent" or "done";
                var sentIndexes = sent && (bool?)o["allFilesSent"] == false && o["sentItems"] is JsonArray items
                    ? items.OfType<JsonValue>().Select(item => item.TryGetValue<int>(out var index) ? index : -1).ToHashSet()
                    : null;
                var sentFiles = sentIndexes is null ? info.Files : info.Files.Where((_, index) => sentIndexes.Contains(index)).ToList();
                var partial = sentIndexes is not null && sentFiles.Count != info.Files.Count;
                var partialSummary = partial ? L.F("send.partial", sentFiles.Count, info.Files.Count) : "";
                var shownState = partial ? "partial" : state is "done" ? "sent" : state ?? "";
                if (d is not null)
                {
                    d.State = shownState;
                    var total = Num(o["total"]);
                    var done = o["done"] is not null ? Num(o["done"]) : Num(o["sent"]);
                    d.Progress = total > 0 ? done / total : d.Progress;
                    var txRate = state == "sending" && Settings.ShowTransferSpeed ? UpdateSpeed(_txSpeed, id, done) : null;
                    d.Status = state switch
                    {
                        "asking" => L.T("send.asking"),
                        "sending" => txRate is not null ? $"{L.F("send.sending", d.Progress)} · {txRate}" : L.F("send.sending", d.Progress),
                        "sent" or "done" => partial ? partialSummary : L.T("send.sent"),
                        "declined" => L.T("send.declined"),
                        "cancelled" => L.T("send.cancelled"),
                        "failed" => L.T("send.failed") + failure,
                        _ => state ?? "",
                    };
                }
                if (state is "sent" or "done" or "declined" or "failed" or "cancelled")
                {
                    _txSpeed.Remove(id);
                    _sendInfo.Remove(id);
                    if (_airDropActive.Remove(id)) SyncMtaRadioYield();
                    if (d is not null)
                    {
                        d.ConfirmCancel = false;
                        d.Busy = false;
                        // A device that took the files (or was cancelled) is ready for more a moment later.
                        if (!partial && (sent || state == "cancelled"))
                        {
                            var resetDelay = state == "cancelled" ? TimeSpan.FromSeconds(2.2) : TimeSpan.FromSeconds(3.5);
                            _ = Task.Delay(resetDelay).ContinueWith(_ => Dispatcher.BeginInvoke(() =>
                            {
                                if (d.State != shownState) return;
                                d.State = "";
                                d.Progress = 0;
                                d.Status = d.IdleStatus;
                            }));
                        }
                    }
                    if (state is "sent" or "done" or "cancelled" && _sendInfo.Count == 0 && _requests.Count == 0) Service.TransferDone();
                    var summary = partial ? partialSummary : OutgoingSummary(info.Files);
                    var failureDetail = state == "failed" ? SendRules.FailureDetail(reason, info.Files) : "";
                    var targetName = d?.Name ?? info.DeviceName;
                    var historyStatus = state is "sent" or "done" ? "done" : state;
                    if (partial)
                    {
                        var notSent = info.Files.Where((_, index) => !sentIndexes!.Contains(index)).ToList();
                        RecordOutgoing(notSent, targetName, "failed", L.T("send.notDelivered"));
                        if (sentFiles.Count > 0) RecordOutgoing(sentFiles, targetName, "done", "");
                    }
                    else RecordOutgoing(info.Files, targetName, historyStatus, failureDetail);
                    if (_relayOrigin.Remove(id, out var relay))
                    {
                        if (state is "sent" or "done")
                        {
                            var keepLocal = Settings.MtaRelayKeepLocal || (bool?)o["allFilesSent"] == false;
                            if (!keepLocal)
                            {
                                foreach (var p in relay.TempPaths)
                                {
                                    try
                                    {
                                        if (MediaHelper.IsInsideFolder(p, Settings.SaveFolder) && File.Exists(p))
                                            File.Delete(p);
                                    }
                                    catch (Exception) { }
                                }
                            }
                            if (!HasForegroundTransferWindow)
                                Shell.DoneToast(
                                    id,
                                    partial ? L.T("send.partialTitle") : L.F("mta.relay.doneTitle", relay.FromName, targetName),
                                    keepLocal ? L.F("mta.relay.doneKept", summary) : L.F("mta.relay.doneClean", summary),
                                    keepLocal ? Settings.SaveFolder : null);
                        }
                        else
                        {
                            var why = failureDetail.Length > 0 ? failureDetail : L.T(state == "declined" ? "send.declined" : "send.failed");
                            if (!HasForegroundTransferWindow)
                                Shell.DoneToast(
                                    id,
                                    L.F("mta.relay.failedTitle", relay.FromName),
                                    L.F("mta.relay.keptLocal", why),
                                    Settings.SaveFolder);
                        }
                    }
                    else if (sent)
                    {
                        if (!ShowsSendResult(info.DeviceId))
                            Shell.DoneToast(id, partial ? L.T("send.partialTitle") : L.F("done.sent", targetName), summary, null);
                    }
                    else if (state == "failed")
                    {
                        // A path can become a folder, or vanish, after the
                        // preflight check (another drop, Explorer rename, a
                        // package being opened): explain it the same way.
                        if (SendRules.FromEngine(reason, info.Files) is { } problem)
                            ShowSendError(problem);
                        else if (!ShowsSendResult(info.DeviceId))
                            Shell.DoneToast(id, L.T("send.failedTitle"), failureDetail, null);
                    }
                }
                break;
            }
            case "looking":
                Model.Looking = (bool?)o["on"] ?? false;
                Model.DiscoveryBeaconUnavailable = Model.Looking && (bool?)o["beacon"] == false;
                if (!Model.Looking) Model.ContactsOnly = 0;
                /* A browse that restarts lists its peers within a second or two; hold the
                 * greyed entries for the grace period so reopening the panel does not flash
                 * empty, and let the sweep drop whatever never came back. */
                if (Model.Looking)
                {
                    _staleGraceUntil = DateTime.UtcNow + StaleGrace;
                    foreach (var held in Model.Devices.Where(x => x.Stale).ToArray()) held.MarkStale();
                }
                else SweepStale();
                break;
            case "link":
                if ((bool?)o["up"] == true) Model.Detail = Model.Detail.Replace(L.T("err.engine"), "");
                break;
            case "fatal":
                Model.Detail = L.T("err.engineStopped") + ((string?)o["detail"] ?? (string?)o["reason"] ?? "");
                break;
        }
        if (ev is "asked" or "incoming" or "stored" or "lost") RefreshTrayStatus(progress: ev == "incoming");
    }
}
