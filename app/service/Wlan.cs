// SPDX-License-Identifier: GPL-2.0-only
using System.Runtime.InteropServices;
using System.Text;
using System.Xml.Linq;

namespace NekoDrop.Service;

/// <summary>
/// The network Windows is connected to, read through the WLAN API before the
/// card is taken, so the radio can join the same network itself. The key
/// comes from the saved profile; only SYSTEM or an administrator may read it
/// in clear (WLAN_PROFILE_GET_PLAINTEXT_KEY).
/// </summary>
public static class Wlan
{
    public sealed record Network(string Ssid, string Bssid, int Channel, string Security, string? Passphrase,
                                 string? PskHex, bool Open, bool WindowsGcmp256 = false);

    /// <summary>Null when not connected; Security says what kept it from being usable.</summary>
    public static Network? Current(out string why, bool readKey = true, Guid? interfaceId = null)
    {
        why = "";
        if (WlanOpenHandle(2, IntPtr.Zero, out _, out var h) != 0) { why = "WLAN service unavailable"; return null; }
        try
        {
            if (WlanEnumInterfaces(h, IntPtr.Zero, out var listPtr) != 0) { why = "no WLAN interface"; return null; }
            try
            {
                int count = Marshal.ReadInt32(listPtr);
                var anyConnected = false;
                for (int i = 0; i < count; i++)
                {
                    // WLAN_INTERFACE_INFO: GUID (16), WCHAR[256], state (4) = 532 bytes, after 8 header bytes.
                    var item = listPtr + 8 + i * 532;
                    var guid = Marshal.PtrToStructure<Guid>(item);
                    if (interfaceId.HasValue && guid != interfaceId.Value) continue;
                    var state = Marshal.ReadInt32(item + 16 + 512);
                    if (state != 1 /* wlan_interface_state_connected */) continue;
                    anyConnected = true;
                    // A connected virtual/other WLAN interface may not answer the
                    // current-connection query; keep looking at the rest instead
                    // of returning null for all of them.
                    if (Query(h, guid, out why, readKey) is { } network) return network;
                }
                if (!anyConnected) why = "Wi-Fi is not connected";
                return null;
            }
            finally { WlanFreeMemory(listPtr); }
        }
        finally { WlanCloseHandle(h, IntPtr.Zero); }
    }

    /// <summary>
    /// True when Windows reports a connected WLAN interface. Wlan.Current can
    /// fail to read the connection details right after the card is handed back,
    /// although the interface itself is already connected. Callers must not
    /// send another WlanConnect in that state: it would cancel the association
    /// Windows has just completed.
    /// </summary>
    public static bool IsConnected(Guid interfaceId)
    {
        if (WlanOpenHandle(2, IntPtr.Zero, out _, out var h) != 0) return false;
        try
        {
            if (WlanEnumInterfaces(h, IntPtr.Zero, out var listPtr) != 0) return false;
            try
            {
                int count = Marshal.ReadInt32(listPtr);
                for (int i = 0; i < count; i++)
                {
                    var item = listPtr + 8 + i * 532;
                    if (Marshal.PtrToStructure<Guid>(item) != interfaceId) continue;
                    var state = Marshal.ReadInt32(item + 16 + 512);
                    if (state == 1 /* wlan_interface_state_connected */) return true;
                }
                return false;
            }
            finally { WlanFreeMemory(listPtr); }
        }
        finally { WlanCloseHandle(h, IntPtr.Zero); }
    }

    /// <summary>
    /// True while Windows is already associating, discovering or authenticating
    /// on a WLAN interface: worth waiting a moment instead of cutting it off,
    /// without calling WlanConnect on saved profiles (#4).
    /// </summary>
    public static bool IsConnecting(Guid? interfaceId = null)
    {
        if (WlanOpenHandle(2, IntPtr.Zero, out _, out var h) != 0) return false;
        try
        {
            if (WlanEnumInterfaces(h, IntPtr.Zero, out var listPtr) != 0) return false;
            try
            {
                int count = Marshal.ReadInt32(listPtr);
                for (int i = 0; i < count; i++)
                {
                    var item = listPtr + 8 + i * 532;
                    if (interfaceId.HasValue && Marshal.PtrToStructure<Guid>(item) != interfaceId.Value) continue;
                    var state = Marshal.ReadInt32(item + 16 + 512);
                    // 5 associating, 6 discovering, 7 authenticating.
                    if (state is 5 or 6 or 7) return true;
                }
                return false;
            }
            finally { WlanFreeMemory(listPtr); }
        }
        finally { WlanCloseHandle(h, IntPtr.Zero); }
    }

    /// <summary>
    /// True when a Windows WLAN interface has a non-APIPA IPv4 address and a
    /// default gateway. Wlan.Current only proves association; this proves the
    /// DHCP/default-route handoff actually completed after the card returns.
    /// </summary>
    public static bool Ipv4Ready(Guid interfaceId)
    {
        try
        {
            return System.Net.NetworkInformation.NetworkInterface.GetAllNetworkInterfaces().Any(n =>
                n.OperationalStatus == System.Net.NetworkInformation.OperationalStatus.Up &&
                n.NetworkInterfaceType == System.Net.NetworkInformation.NetworkInterfaceType.Wireless80211 &&
                Guid.TryParse(n.Id, out var guid) && guid == interfaceId &&
                n.GetIPProperties().UnicastAddresses.Any(a =>
                    a.Address.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork &&
                    !IsApipa(a.Address)) &&
                n.GetIPProperties().GatewayAddresses.Any(g =>
                    g.Address.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork &&
                    !g.Address.Equals(System.Net.IPAddress.Any)));
        }
        catch (System.Net.NetworkInformation.NetworkInformationException) { return false; }
    }

    /// <summary>Waits for DHCP/NLA to finish after Windows joins the network.</summary>
    public static bool WaitForIpv4(Guid interfaceId, TimeSpan timeout, CancellationToken token = default)
    {
        var end = DateTime.UtcNow + timeout;
        while (true)
        {
            if (token.IsCancellationRequested) return false;
            if (Ipv4Ready(interfaceId)) return true;
            if (DateTime.UtcNow >= end) return false;
            if (token.WaitHandle.WaitOne(250)) return false;
        }
    }

    static bool IsApipa(System.Net.IPAddress address)
    {
        var b = address.GetAddressBytes();
        return b.Length == 4 && b[0] == 169 && b[1] == 254;
    }

    /// <summary>
    /// A wired adapter is up with a default gateway (USB tethering and VPN
    /// adapters do not count).
    /// </summary>
    public static bool WiredUp()
    {
        try
        {
            return System.Net.NetworkInformation.NetworkInterface.GetAllNetworkInterfaces().Any(n =>
                n.OperationalStatus == System.Net.NetworkInformation.OperationalStatus.Up &&
                n.NetworkInterfaceType is System.Net.NetworkInformation.NetworkInterfaceType.Ethernet
                    or System.Net.NetworkInformation.NetworkInterfaceType.GigabitEthernet
                    or System.Net.NetworkInformation.NetworkInterfaceType.FastEthernetT
                    or System.Net.NetworkInformation.NetworkInterfaceType.FastEthernetFx &&
                !StationTap.IsKnownName(n.Name) &&
                !NotWired.Any(d => n.Description.Contains(d, StringComparison.OrdinalIgnoreCase)) &&
                n.GetIPProperties().GatewayAddresses.Any(g =>
                    g.Address.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork &&
                    !g.Address.Equals(System.Net.IPAddress.Any)));
        }
        catch (System.Net.NetworkInformation.NetworkInformationException) { return false; }
    }

    static readonly string[] NotWired = ["TAP-Windows", "Wintun", "WireGuard", "Remote NDIS", "Apple Mobile Device", "Bluetooth"];

    public sealed record SavedProfile(string Ssid, string? Passphrase, string? PskHex, bool Open,
                                      bool AutoConnect = true, bool Hidden = false, string Name = "");

    /// <summary>
    /// Every saved Wi-Fi profile Windows has that nekodrop's station can use
    /// (open or personal WPA/WPA2/WPA3 with a readable key), as SYSTEM.
    /// </summary>
    public static List<SavedProfile> SavedProfiles(Guid interfaceId)
    {
        var result = new List<SavedProfile>();
        if (WlanOpenHandle(2, IntPtr.Zero, out _, out var h) != 0) return result;
        try
        {
            if (WlanGetProfileList(h, ref interfaceId, IntPtr.Zero, out var profiles) != 0) return result;
            var names = new List<string>();
            try
            {
                int n = Marshal.ReadInt32(profiles);
                for (int i = 0; i < n; i++) names.Add(Marshal.PtrToStringUni(profiles + 8 + i * 516, 256).TrimEnd('\0'));
            }
            finally { WlanFreeMemory(profiles); }
            foreach (var name in names)
            {
                uint flags = 4; // WLAN_PROFILE_GET_PLAINTEXT_KEY
                if (WlanGetProfile(h, ref interfaceId, name, IntPtr.Zero, out var xmlPtr, ref flags, out _) != 0) continue;
                string xml;
                try { xml = Marshal.PtrToStringUni(xmlPtr) ?? ""; }
                finally { WlanFreeMemory(xmlPtr); }
                if (ParseProfile(xml, name) is { } p && result.All(r => r.Ssid != p.Ssid)) result.Add(p);
            }
        }
        finally { WlanCloseHandle(h, IntPtr.Zero); }
        return result;
    }

    static SavedProfile? ParseProfile(string xml, string name)
    {
        try
        {
            var doc = XDocument.Parse(xml);
            XNamespace ns = doc.Root?.Name.Namespace ?? "";
            var ssid = doc.Descendants(ns + "SSID").FirstOrDefault()?.Element(ns + "name")?.Value;
            var auth = doc.Descendants(ns + "authentication").FirstOrDefault()?.Value ?? "";
            if (string.IsNullOrEmpty(ssid)) return null;
            var autoConnect = doc.Descendants(ns + "connectionMode").FirstOrDefault()?.Value != "manual";
            var hidden = doc.Descendants(ns + "nonBroadcast").FirstOrDefault()?.Value == "true";
            if ((auth == "open" && doc.Descendants(ns + "encryption").FirstOrDefault()?.Value == "none") || auth == "OWE")
                return new SavedProfile(ssid, null, null, true, autoConnect, hidden, name);
            if (auth is not ("WPA2PSK" or "WPAPSK" or "WPA3SAE")) return null; // enterprise: not yet
            var shared = doc.Descendants(ns + "sharedKey").FirstOrDefault();
            var key = shared?.Element(ns + "keyMaterial")?.Value;
            if (key is null || shared?.Element(ns + "protected")?.Value == "true") return null;
            return shared?.Element(ns + "keyType")?.Value == "networkKey" && key.Length == 64
                ? new SavedProfile(ssid, null, key, false, autoConnect, hidden, name)
                : new SavedProfile(ssid, key, null, false, autoConnect, hidden, name);
        }
        catch (Exception) { return null; }
    }

    [DllImport("wlanapi.dll")] static extern int WlanGetProfileList(IntPtr handle, ref Guid iface, IntPtr reserved, out IntPtr list);

    static Network? Query(IntPtr h, Guid guid, out string why, bool readKey)
    {
        why = "";
        if (WlanQueryInterface(h, ref guid, 7 /* current_connection */, IntPtr.Zero, out _, out var p, out _) != 0)
        {
            why = "cannot read the current connection";
            return null;
        }
        string profile, ssid, bssid;
        int auth, cipher;
        try
        {
            // WLAN_CONNECTION_ATTRIBUTES: state 4, mode 4, profile WCHAR[256] (512),
            // then WLAN_ASSOCIATION_ATTRIBUTES: DOT11_SSID (4 + 32), bss type 4, bssid 6 (+2 pad),
            // phy type 4, phy index 4, quality 4, rx 4, tx 4 (= 68), then security: enabled 4,
            // 1X 4, auth 4, cipher 4.
            // Read while Windows is still joining, everything below is zero
            // ("auth 0 is not supported", issue #1): not connected yet.
            if (Marshal.ReadInt32(p) != 1 /* wlan_interface_state_connected */)
            {
                why = "Wi-Fi is not connected yet";
                return null;
            }
            profile = Marshal.PtrToStringUni(p + 8, 256).TrimEnd('\0');
            var ssidLen = Marshal.ReadInt32(p + 520);
            var ssidBytes = new byte[Math.Clamp(ssidLen, 0, 32)];
            Marshal.Copy(p + 524, ssidBytes, 0, ssidBytes.Length);
            ssid = Encoding.UTF8.GetString(ssidBytes);
            var mac = new byte[6];
            Marshal.Copy(p + 560, mac, 0, 6);
            bssid = string.Join(":", mac.Select(b => b.ToString("x2")));
            const int sec = 520 + 68;
            auth = Marshal.ReadInt32(p + sec + 8);
            cipher = Marshal.ReadInt32(p + sec + 12);
        }
        finally { WlanFreeMemory(p); }

        int channel = 0;
        if (WlanQueryInterface(h, ref guid, 8 /* channel_number */, IntPtr.Zero, out _, out var c, out _) == 0)
        {
            channel = Marshal.ReadInt32(c);
            WlanFreeMemory(c);
        }

        // DOT11_AUTH_ALGORITHM: 1 open, 6 RSNA (802.1X), 7 RSNA-PSK, 8 WPA3-Enterprise 192-bit, 9 WPA3-SAE, 10 OWE.
        // DOT11_CIPHER_ALGORITHM: 0 none, 4 CCMP, 9 GCMP-256.
        string security = auth switch { 1 => "open", 7 => "WPA2-Personal", 6 => "WPA2-Enterprise", 8 => "WPA3-Enterprise", 9 => "WPA3", 10 => "OWE", _ => $"auth {auth}" };
        // Open, and Enhanced Open (OWE): no key; the radio finds OWE in the beacon.
        if ((auth == 1 && cipher == 0) || (auth == 10 && cipher == 4))
            return new Network(ssid, bssid, channel, security, null, null, true);
        // WPA3 (SAE): the radio uses WPA2-PSK where the network also offers it
        // (mixed, issue #12) and SAE with the same password where it does not.
        // Windows may have negotiated GCMP-256 on a network that also offers CCMP.
        if (!CanReadPersonalKey(auth, cipher))
        {
            why = $"{security} is not supported beside AirDrop (WPA2/WPA3-Personal or Enhanced Open with AES)";
            return new Network(ssid, bssid, channel, security, null, null, false, cipher == 9);
        }
        if (!readKey) return new Network(ssid, bssid, channel, security, null, null, false, cipher == 9);
        uint flags = 4; // WLAN_PROFILE_GET_PLAINTEXT_KEY
        if (WlanGetProfile(h, ref guid, profile, IntPtr.Zero, out var xmlPtr, ref flags, out _) != 0)
        {
            why = "cannot read the saved Wi-Fi profile";
            return null;
        }
        string xml;
        try { xml = Marshal.PtrToStringUni(xmlPtr) ?? ""; }
        finally { WlanFreeMemory(xmlPtr); }
        var doc = XDocument.Parse(xml);
        XNamespace ns = doc.Root?.Name.Namespace ?? "";
        var shared = doc.Descendants(ns + "sharedKey").FirstOrDefault();
        var type = shared?.Element(ns + "keyType")?.Value;
        var key = shared?.Element(ns + "keyMaterial")?.Value;
        var isProtected = shared?.Element(ns + "protected")?.Value == "true";
        if (key is null || isProtected)
        {
            why = "the saved Wi-Fi key could not be read in clear";
            return null;
        }
        return type == "networkKey" && key.Length == 64
            ? new Network(ssid, bssid, channel, security, null, key, false, cipher == 9)
            : new Network(ssid, bssid, channel, security, key, null, false, cipher == 9);
    }

    // Reading the key only permits an attempt. The radio checks the AP's
    // group and pairwise suites for CCMP-128 before joining.
    static bool CanReadPersonalKey(int auth, int cipher) => auth is 7 or 9 && cipher is 4 or 9;

    /// <summary>The client's reason code when Current() returned a network the station cannot
    /// join (neither open nor with a key), or null.</summary>
    internal static string? Unjoinable(Network n) =>
        n.Open || n.Passphrase is not null || n.PskHex is not null ? null : n.Security switch
        {
            "WPA2-Enterprise" or "WPA3-Enterprise" or "auth 3" or "auth 11" => "enterprise", // 3 WPA, 11 WPA3-Enterprise
            "WPA2-Personal" => "no-ccmp",
            "open" or "auth 2" or "auth 4" => "wep-or-wpa", // 2 shared-key WEP, 4 WPA-PSK
            _ => n.Security,
        };

    /// <summary>True when a string contains CR, LF, or NUL that would inject extra lines into sta.conf.</summary>
    public static bool HasLineBreakOrNull(string? value) =>
        !string.IsNullOrEmpty(value) && value.IndexOfAny(['\r', '\n', '\0']) >= 0;

    /// <summary>Offline self-test for station config sanitization.</summary>
    public static IEnumerable<string> SelfTest()
    {
        if (HasLineBreakOrNull("MyWiFi-5G") || HasLineBreakOrNull("pass!@# 123"))
            yield return "Wlan.HasLineBreakOrNull rejected a valid SSID/passphrase";
        foreach (var bad in new[] { "a\nbssid=00:11:22:33:44:55", "a\rb", "a\0b" })
            if (!HasLineBreakOrNull(bad))
                yield return $"Wlan.HasLineBreakOrNull accepted unsafe value: {bad}";
        var injected = new Network("Test", "00:11:22:33:44:55", 36, "wpa2-psk", "pass\ntap=evil", null, false);
        var threw = false;
        try { WriteStaConfig(injected, "{00000000-0000-0000-0000-000000000000}"); }
        catch (ArgumentException) { threw = true; }
        if (!threw) yield return "Wlan.WriteStaConfig did not reject newline injection";
        foreach (var cipher in new[] { 4, 9 })
            if (!CanReadPersonalKey(7, cipher) || !CanReadPersonalKey(9, cipher) || CanReadPersonalKey(8, cipher))
                yield return $"Wlan.CanReadPersonalKey confused PSK/SAE with enterprise for cipher {cipher}";
        var campus = new Network("Campus", "00:11:22:33:44:55", 36, "WPA2-Enterprise", null, null, false);
        if (Unjoinable(campus) != "enterprise" || Unjoinable(campus with { Security = "WPA3-Enterprise" }) != "enterprise" ||
            Unjoinable(campus with { Security = "open" }) != "wep-or-wpa")
            yield return "Wlan.Unjoinable let Concurrent mode take the card on an 802.1X or WEP network (#352)";
        if (Unjoinable(campus with { Security = "open", Open = true }) is not null ||
            Unjoinable(campus with { Security = "WPA2-Personal", Passphrase = "password" }) is not null)
            yield return "Wlan.Unjoinable refused a network the station can join";
    }

    /// <summary>Writes the radio's --sta-config file, readable by SYSTEM and Administrators only.</summary>
    public static string WriteStaConfig(Network n, string radioTapId, bool dataPlaneAccel = false, bool wifi6 = false, string? staMac = null)
    {
        if (HasLineBreakOrNull(n.Ssid) || HasLineBreakOrNull(n.Bssid) || HasLineBreakOrNull(radioTapId) ||
            HasLineBreakOrNull(staMac) || HasLineBreakOrNull(n.PskHex) || HasLineBreakOrNull(n.Passphrase))
            throw new ArgumentException("Wi-Fi station configuration contains invalid line-break or NUL characters");
        var dir = Path.Combine(ServiceConfig.Folder, "run");
        ServiceConfig.EnsureSecureDirectory();
        ServiceConfig.EnsureSecureDirectory(dir);
        var path = Path.Combine(dir, "sta.conf");
        ServiceConfig.RejectReparsePoint(path);
        var lines = new List<string> { $"ssid={n.Ssid}", $"bssid={n.Bssid}", $"channel={n.Channel}" };
        // nekodrop's own TAP adapter (installer: DHCP on), never another VPN's.
        lines.Add($"tap={radioTapId}");
        // One switch controls both parts: RX Block Ack reordering and the dedicated FIFO TAP writer.
        lines.Add(dataPlaneAccel ? "ba=1" : "ba=0");
        lines.Add(dataPlaneAccel ? "tap_writers=1" : "tap_writers=0");
        // Experimental Wi-Fi 6 (HE) toward an access point that offers it.
        lines.Add(wifi6 ? "he=1" : "he=0");
        // Air MAC address (#96): translated at the TAP boundary so factory OUI MACs work
        // without tap-windows6 rejecting non-locally-administered NetworkAddress values.
        if (!string.IsNullOrEmpty(staMac)) lines.Add($"mac={staMac}");
        if (n.WindowsGcmp256) lines.Add("windows_gcmp256=1");
        if (n.Open) lines.Add("open=1");
        else if (n.PskHex is not null) lines.Add($"psk={n.PskHex}");
        else lines.Add($"passphrase={n.Passphrase}");
        var content = Encoding.UTF8.GetBytes(string.Join(Environment.NewLine, lines) + Environment.NewLine);
        ServiceConfig.WriteSecureAtomic(path, content);
        return path;
    }

    /// <summary>
    /// Asks Windows to join the saved network it would normally choose: the
    /// preferred SSID if it is a saved auto-connect profile, otherwise the
    /// first non-hidden auto-connect profile. Used after AirDrop gives the card
    /// back, when Windows often sits disconnected until the user clicks Wi-Fi.
    /// </summary>
    public static bool ConnectDefault(Guid interfaceId, Action<string> say, string? preferredSsid = null, CancellationToken token = default)
    {
        var profiles = SavedProfiles(interfaceId);
        SavedProfile? pick = null;
        if (!string.IsNullOrEmpty(preferredSsid))
            pick = profiles.FirstOrDefault(p => p.AutoConnect && p.Ssid == preferredSsid)
                ?? profiles.FirstOrDefault(p => p.Ssid == preferredSsid);
        pick ??= profiles.FirstOrDefault(p => p.AutoConnect && !p.Hidden)
              ?? profiles.FirstOrDefault(p => p.AutoConnect)
              ?? profiles.FirstOrDefault(p => !p.Hidden)
              ?? profiles.FirstOrDefault();

        string? profileName = pick?.Name;
        if (string.IsNullOrEmpty(profileName))
        {
            // A profile whose key Windows keeps protected is not in SavedProfiles;
            // its name is still enough to ask Windows to connect to it.
            if (Open(out var listHandle))
            {
                try
                {
                    var names = ProfileNames(listHandle, interfaceId);
                    profileName = names.FirstOrDefault(n => string.Equals(n, preferredSsid, StringComparison.Ordinal))
                        ?? names.FirstOrDefault();
                }
                finally { WlanCloseHandle(listHandle, IntPtr.Zero); }
            }
        }
        var wanted = pick?.Ssid ?? profileName;
        if (string.IsNullOrEmpty(wanted) || string.IsNullOrEmpty(profileName))
        {
            say("Wi-Fi: no saved network to reconnect Windows to");
            return false;
        }

        var deadline = DateTime.UtcNow + TimeSpan.FromSeconds(30);
        var nextAsk = DateTime.MinValue;
        var attempts = 0;
        var said = false;
        var lastWhy = "";
        while (true)
        {
            if (token.IsCancellationRequested) return false;
            // Do not read the key here: a protected WPA3 profile still counts as
            // connected, but Wlan.Current(readKey: true) would report it as null.
            if (Current(out lastWhy, readKey: false, interfaceId: interfaceId) is { } current)
            {
                say($"Wi-Fi: Windows is connected to \"{current.Ssid}\"" +
                    (current.Ssid == wanted ? "" : $" (not \"{wanted}\"; leaving it)"));
                return true;
            }
            // WlanQueryInterface can fail while the interface is already
            // connected. Do not mistake that for "not connected": another
            // WlanConnect would cancel the association Windows just made.
            if (IsConnected(interfaceId))
            {
                if (Ipv4Ready(interfaceId))
                {
                    say($"Wi-Fi: Windows is connected; IPv4 is ready" +
                        (lastWhy.Length > 0 ? $" (connection details: {lastWhy})" : ""));
                    return true;
                }
                if (DateTime.UtcNow >= deadline) break;
                if (token.WaitHandle.WaitOne(1000)) return false;
                continue;
            }
            if (DateTime.UtcNow >= deadline) break;
            // WlanConnect while Windows is associating cancels that association
            // ("the user wants to establish a new connection"), so wait for it.
            if (IsConnecting(interfaceId))
            {
                if (token.WaitHandle.WaitOne(1000)) return false;
                continue;
            }
            // Two asks at most: a third WlanConnect can tear down the connection
            // Windows has just completed while this loop still cannot see it.
            if (DateTime.UtcNow >= nextAsk && attempts < 2)
            {
                if (Open(out var h))
                {
                    try
                    {
                        var parameters = new WlanConnectionParameters
                        {
                            connectionMode = 0, // wlan_connection_mode_profile
                            strProfile = profileName,
                            pDot11Ssid = IntPtr.Zero,
                            pDesiredBssidList = IntPtr.Zero,
                            dot11BssType = 1, // infrastructure
                        };
                        if (!said)
                        {
                            say($"Wi-Fi: asking Windows to reconnect to \"{wanted}\"");
                            said = true;
                        }
                        WlanConnect(h, ref interfaceId, ref parameters, IntPtr.Zero);
                    }
                    finally { WlanCloseHandle(h, IntPtr.Zero); }
                }
                attempts++;
                nextAsk = DateTime.UtcNow + TimeSpan.FromSeconds(5);
            }
            if (token.WaitHandle.WaitOne(1000)) return false;
        }
        if (IsConnected(interfaceId))
            say("Wi-Fi: Windows is connected, but IPv4/DHCP did not become ready" +
                (lastWhy.Length > 0 ? $" (last state: {lastWhy})" : ""));
        else
            say($"Wi-Fi: Windows did not reconnect to \"{wanted}\" on its own" +
                (lastWhy.Length > 0 ? $" (last state: {lastWhy})" : ""));
        return false;
    }

    static List<string> ProfileNames(IntPtr h, Guid guid)
    {
        var result = new List<string>();
        if (WlanGetProfileList(h, ref guid, IntPtr.Zero, out var list) != 0) return result;
        try
        {
            int n = Marshal.ReadInt32(list);
            for (int i = 0; i < n; i++)
                result.Add(Marshal.PtrToStringUni(list + 8 + i * 516, 256).TrimEnd('\0'));
        }
        finally { WlanFreeMemory(list); }
        return result;
    }

    const int RadioStateOpcode = 4; // wlan_intf_opcode_radio_state
    const int MaxRadioPhys = 64; // WLAN_MAX_PHY_INDEX

    internal enum Dot11RadioState { Unknown, On, Off }

    [StructLayout(LayoutKind.Sequential)]
    internal struct PhyRadioState
    {
        public uint Index;
        public Dot11RadioState Software;
        public Dot11RadioState Hardware;
    }

    internal static bool? SoftwareRadioEnabled(ReadOnlySpan<PhyRadioState> phys)
    {
        if (phys.IsEmpty || phys[0].Software is not (Dot11RadioState.On or Dot11RadioState.Off)) return null;
        var state = phys[0].Software;
        foreach (var phy in phys)
            if (phy.Software != state) return null;
        return state == Dot11RadioState.On;
    }

    internal static bool? SoftwareRadioEnabled(Guid interfaceId)
    {
        if (!Open(out var h)) return null;
        try { return SoftwareRadioEnabled(ReadRadioPhys(h, interfaceId)); }
        finally { WlanCloseHandle(h, IntPtr.Zero); }
    }

    internal static bool TryRestoreSoftwareRadio(Guid interfaceId, bool enabled)
    {
        if (!Open(out var h)) return false;
        try
        {
            var phys = ReadRadioPhys(h, interfaceId);
            if (phys.Length == 0) return false;
            if (SoftwareRadioEnabled(phys) == enabled) return true;

            var desired = enabled ? Dot11RadioState.On : Dot11RadioState.Off;
            foreach (var phy in phys)
            {
                if (phy.Software == desired) continue;
                // WlanSetInterface only writes the software state. The hardware field is ignored.
                var state = new PhyRadioState { Index = phy.Index, Software = desired };
                if (WlanSetInterface(h, ref interfaceId, RadioStateOpcode, Marshal.SizeOf<PhyRadioState>(), ref state, IntPtr.Zero) != 0)
                    return false;
            }
            return SoftwareRadioEnabled(ReadRadioPhys(h, interfaceId)) == enabled;
        }
        finally { WlanCloseHandle(h, IntPtr.Zero); }
    }

    static unsafe PhyRadioState[] ReadRadioPhys(IntPtr h, Guid interfaceId)
    {
        if (WlanQueryInterface(h, ref interfaceId, RadioStateOpcode, IntPtr.Zero, out var size, out var data, out _) != 0)
            return [];
        try
        {
            if (data == IntPtr.Zero || size < sizeof(uint)) return [];
            var count = Marshal.ReadInt32(data);
            if (count is < 1 or > MaxRadioPhys || size < sizeof(uint) + count * sizeof(PhyRadioState)) return [];
            return new ReadOnlySpan<PhyRadioState>((void*)IntPtr.Add(data, sizeof(uint)), count).ToArray();
        }
        finally { if (data != IntPtr.Zero) WlanFreeMemory(data); }
    }

    static bool Open(out IntPtr h) => WlanOpenHandle(2, IntPtr.Zero, out _, out h) == 0;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct WlanConnectionParameters
    {
        public int connectionMode;
        public string? strProfile;
        public IntPtr pDot11Ssid;
        public IntPtr pDesiredBssidList;
        public int dot11BssType;
        public int dot11AuthAlgo;
        public int dot11CipherAlgo;
    }

    [DllImport("wlanapi.dll")] static extern int WlanOpenHandle(uint version, IntPtr reserved, out uint negotiated, out IntPtr handle);
    [DllImport("wlanapi.dll")] static extern int WlanCloseHandle(IntPtr handle, IntPtr reserved);
    [DllImport("wlanapi.dll")] static extern int WlanEnumInterfaces(IntPtr handle, IntPtr reserved, out IntPtr list);
    [DllImport("wlanapi.dll", CharSet = CharSet.Unicode)] static extern int WlanConnect(IntPtr handle, ref Guid iface,
        ref WlanConnectionParameters parameters, IntPtr reserved);
    [DllImport("wlanapi.dll")] static extern int WlanQueryInterface(IntPtr handle, ref Guid iface, int opcode, IntPtr reserved,
        out int size, out IntPtr data, out int type);
    [DllImport("wlanapi.dll")] static extern int WlanSetInterface(IntPtr handle, ref Guid iface, int opcode,
        int size, ref PhyRadioState data, IntPtr reserved);
    [DllImport("wlanapi.dll", CharSet = CharSet.Unicode)] static extern int WlanGetProfile(IntPtr handle, ref Guid iface,
        string profile, IntPtr reserved, out IntPtr xml, ref uint flags, out uint access);
    [DllImport("wlanapi.dll")] static extern void WlanFreeMemory(IntPtr memory);
}
