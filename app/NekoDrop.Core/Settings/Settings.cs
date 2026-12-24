// SPDX-License-Identifier: GPL-2.0-only
using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace NekoDrop;

/// <summary>Per-user settings, in %LocalAppData%\nekodrop\settings.json.</summary>
public sealed class Settings
{
    public string DeviceName { get; set; } = Environment.MachineName;
    /// <summary>The Windows name DeviceName was taken from; null when the user typed their own (#479).</summary>
    public string? DeviceNameFromPc { get; set; }
    [JsonIgnore]
    public string SaveFolder
    {
        get => CustomSaveFolder ?? ReceiveFolders.Default;
        set => CustomSaveFolder = value;
    }

    // An absent override follows the Windows Downloads folder on each launch.
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? CustomSaveFolder { get; set; }

    // Older versions persisted SaveFolder even when the user kept the default.
    [JsonInclude, JsonPropertyName(nameof(SaveFolder))]
    internal string? LegacySaveFolder
    {
        set
        {
            if (!string.IsNullOrWhiteSpace(value) &&
                !string.Equals(value, ReceiveFolders.LegacyDefault, StringComparison.OrdinalIgnoreCase))
                CustomSaveFolder ??= value;
        }
    }

    /// <summary>Ask before storing what someone sends (false when AutoAcceptMode == "everyone").</summary>
    public bool Ask { get; set; } = true;
    /// <summary>Auto-accept incoming transfers: "off" (ask), "contacts" (Apple ID contacts / own devices), or "everyone".</summary>
    public string AutoAcceptMode { get; set; } = "off";
    /// <summary>Media format negotiated with senders: "compatible" (JPEG/H.264) or "original" (HEIC/HEVC).</summary>
    public string MediaFormat { get; set; } = "compatible";
    /// <summary>When a .heic/.heif photo (e.g. Live Photo or original format) arrives, save a sibling .jpg copy.</summary>
    public bool AutoConvertHeic { get; set; } = true;
    /// <summary>Automatically copy received plain-text AirDrop batches to the clipboard. Off by default.</summary>
    public bool AutoCopyReceivedText { get; set; } = false;
    public string SortFolderLanguage { get; set; } = "auto";
    public bool SortReceivedFiles { get; set; }
    /// <summary>Preserve original creation, modification, and access timestamps when receiving and sending files. Off by default: received files then sort by arrival.</summary>
    public bool PreserveTimestamps { get; set; } = false;
    /// <summary>Senders accepted without asking, by the name and model they give.</summary>
    public List<string> AlwaysAccept { get; set; } = [];
    /// <summary>The last senders that asked ("name|model", newest first), offered by Settings' Add (#45).</summary>
    public List<string> RecentSenders { get; set; } = [];
    public bool StartWithWindows { get; set; } = true;
    /// <summary>Visible to everyone for 10 minutes at a time, as on an iPhone.</summary>
    public bool Discoverable { get; set; } = true;
    /// <summary>"auto" (follow Windows), "zh" or "en".</summary>
    public string Language { get; set; } = "auto";
    /// <summary>Account provider: standard appleid.exe unless the user enables the built-in Apple ID Plus helper.</summary>
    public bool AppleIdPlusOn { get; set; }
    /// <summary>The AirDrop receiver's mDNS instance name, kept so engine restarts stay one device.</summary>
    public string ServiceId { get; set; } = "";
    /// <summary>Look for a newer release now and then (never installs on its own).</summary>
    public bool CheckUpdates { get; set; } = true;
    /// <summary>Count pre-releases as updates (every nekodrop release is one for now).</summary>
    public bool PreviewUpdates { get; set; } = true;
    /// <summary>Delete the downloaded installer after a successful update, so %TEMP% does not keep every release.</summary>
    public bool DeleteInstallerAfterInstall { get; set; } = true;
    /// <summary>After a successful update: "window" (show the main panel) or "background" (tray only).</summary>
    public string UpdateLaunch { get; set; } = "window";
    /// <summary>
    /// Where the installer is fetched from: "auto" (github.com first, then each
    /// mirror in Updater.Mirrors), "github" (github.com only), or one of
    /// Updater.Mirrors (that mirror only). The SHA-256 still comes from GitHub's
    /// release metadata, so a mirror only carries bytes; it cannot change the
    /// build that gets installed.
    /// </summary>
    public string UpdateSource { get; set; } = "auto";
    /// <summary>This PC's icon on the radar: "auto" (a laptop when there is a battery), "desktop" or "laptop".</summary>
    public string HubIcon { get; set; } = "auto";
    /// <summary>
    /// The notification-area icon: "colour" (the app icon), "mono" (a one-colour
    /// cat that follows the taskbar's theme) or "auto": mono on Windows 11 (#207).
    /// </summary>
    public string TrayIcon { get; set; } = "auto";
    public const string DefaultHotkey = "Win+Shift+D";
    /// <summary>The global shortcut (Win+Shift+D unless recorded otherwise) opens the send window (with Explorer's selection) or the main window.</summary>
    public bool Hotkey { get; set; } = true;
    /// <summary>The global shortcut's keys, as the user recorded them ("Ctrl+Alt+K").</summary>
    public string HotkeyKeys { get; set; } = DefaultHotkey;
    /// <summary>Show live transfer speed (MB/s or KB/s) next to send and receive progress.</summary>
    public bool ShowTransferSpeed { get; set; } = true;
    /// <summary>Show a floating drop window at the screen edge while dragging files or web links, for sending to one or more devices.</summary>
    public bool DragFloatWindow { get; set; } = true;
    /// <summary>Default dock edge ("right", "left", "top", "bottom") or "custom" when dragged to a free position.</summary>
    public string DragFloatDock { get; set; } = "right";
    /// <summary>Saved position ratio (0..1) along a preset dock edge; negative uses that edge's default anchor.</summary>
    public double DragFloatAnchor { get; set; } = -1;
    /// <summary>Saved free X position ratio (0..1 of usable horizontal travel) when DragFloatDock == "custom"; negative uses the preset edge.</summary>
    public double DragFloatX { get; set; } = -1;
    /// <summary>Saved free Y position ratio (0..1 of usable vertical travel) when DragFloatDock == "custom"; negative uses the preset edge.</summary>
    public double DragFloatY { get; set; } = -1;
    /// <summary>Remember whether the drag floating window is pinned on top across sessions.</summary>
    public bool DragFloatPinned { get; set; }
    /// <summary>Show the Finder-style AirDrop window instead of the panel (Settings → General).</summary>
    public bool FinderLook { get; set; }
    /// <summary>The last Finder placement. A zero size means no placement has been saved.</summary>
    public double FinderLeft { get; set; } = -1;
    public double FinderTop { get; set; } = -1;
    public double FinderWidth { get; set; }
    public double FinderHeight { get; set; }
    /// <summary>Fixed default send targets (serialized DefaultTarget entries); empty disables auto-send.</summary>
    public List<string> DefaultDevices { get; set; } = [];
    /// <summary>Experimental: use the Apple ID identity (AppleId) at all. Off, the engine stays anonymous (Everyone).</summary>
    public bool AppleIdOn { get; set; }
    /// <summary>
    /// Apple ID sign-in headers set by hand: X-MMe-Client-Info and User-Agent. Empty
    /// keeps the built-in defaults (and the automatic fallback between client
    /// profiles). For when Apple refuses the defaults with HTTP 503, 401 or -22410
    /// (#166, SideStore#1793).
    /// </summary>
    public string AppleIdClientInfo { get; set; } = "";
    public string AppleIdUserAgent { get; set; } = "";
    /// <summary>Who may send to this PC: "everyone", or "contacts" (needs AppleIdOn and an identity, see AppleId).</summary>
    public string Receive { get; set; } = "everyone";
    /// <summary>Nearby devices as a "radar" or a "list".</summary>
    public string DeviceView { get; set; } = "radar";
    /// <summary>
    /// The accent colour: "" follows Windows, blue, indigo, teal or rose; or
    /// "colourful", Windows' accent with each state in its own colour.
    /// </summary>
    public string Accent { get; set; } = "";
    /// <summary>Experimental: enable OPPO Share (MTA v2 over LAN). The name predates the module's.</summary>
    public bool MtaOn { get; set; }
    /// <summary>Experimental LocalSend (protocol v2) on the local network; off by default.</summary>
    public bool LocalSendOn { get; set; }
    /// <summary>Experimental Google Quick Share on the same IPv4 LAN; off by default.</summary>
    public bool QuickShareOn { get; set; }
    /// <summary>Experimental Huawei Share on the LAN (anDrop's runtime, its own worker).</summary>
    public bool HuaweiShareOn { get; set; }
    /// <summary>Experimental Xiaomi Share: native Lyra send/receive plus the legacy QR receiver.</summary>
    public bool XiaomiShareOn { get; set; }
    /// <summary>Xiaomi Lyra trust mode: "account" (same Xiaomi account) or "everyone" (no sign-in).</summary>
    public string XiaomiMode { get; set; } = "account";
    /// <summary>
    /// Experimental relay: rules "files from device X go on to device Y"
    /// (Relay, RelayRule); everyone else's transfers are received as usual.
    /// Replaces the old "Apple to any Android" MtaRelay, which needs the rules
    /// set up once.
    /// </summary>
    public bool RelayOn { get; set; }
    public List<RelayRuleData> RelayRules { get; set; } = [];
    /// <summary>Installed third-party plugins the user turned off in the plugin store.</summary>
    public List<string> PluginsOff { get; set; } = [];
    /// <summary>
    /// Clash TUN switching beyond modules.json: "auto" (nekodrop turned it on when it saw
    /// a Clash TUN adapter), "off" (the user removed it; never turn it on again) or "".
    /// </summary>
    public string ClashLink { get; set; } = "";
    /// <summary>
    /// Only read once: 2.7.4 kept the modules' own settings here. They now live in
    /// one file per module (ModuleSettings.cs) and this is emptied on first load.
    /// </summary>
    [System.Text.Json.Serialization.JsonIgnore(Condition = System.Text.Json.Serialization.JsonIgnoreCondition.WhenWritingNull)]
    public Dictionary<string, Dictionary<string, string>>? PluginSettings { get; set; }
    /// <summary>Module sources the user added to the store ("owner/repo" on GitHub), not reviewed.</summary>
    public List<string> StoreSources { get; set; } = [];
    /// <summary>When relaying files between phones, also keep a copy in SaveFolder on this PC.</summary>
    public bool MtaRelayKeepLocal { get; set; }
    /// <summary>A version the user chose to skip.</summary>
    public string SkipVersion { get; set; } = "";

    static string Folder => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "nekodrop");
    static string FilePath => Path.Combine(Folder, "settings.json");
    static readonly JsonSerializerOptions Options = new() { WriteIndented = true };

    internal RustDesktop? Desktop { get; private set; }

    public static Settings Load() => Load(null);

    internal static Settings Load(RustDesktop? desktop)
    {
        try
        {
            if (desktop is not null || File.Exists(FilePath))
            {
                var loaded = JsonSerializer.Deserialize<Settings>(desktop?.Document.ToJsonString() ?? File.ReadAllText(FilePath), Options) ?? new();
                loaded.Desktop = desktop;
                // Migrate legacy Ask == false to AutoAcceptMode == "everyone".
                if (!loaded.Ask && loaded.AutoAcceptMode == "off") loaded.AutoAcceptMode = "everyone";
                loaded.Ask = loaded.AutoAcceptMode != "everyone";
                Modules.Apply(loaded);
                var renamed = loaded.FollowPcName(Environment.MachineName);
                if (!ReadOnly && (ModuleSettings.Migrate(loaded) | renamed)) loaded.Save();
                return loaded;
            }
        }
        catch (Exception) { }
        var fresh = new Settings { Desktop = desktop };
        fresh.FollowPcName(Environment.MachineName);
        Modules.Apply(fresh);
        return fresh;
    }

    /// <summary>
    /// A device name taken from Windows follows it when the PC is renamed, or when
    /// the settings were copied to another PC (#479). One the user typed stays.
    /// True when something changed.
    /// </summary>
    internal bool FollowPcName(string pc)
    {
        var fromPc = string.IsNullOrWhiteSpace(DeviceName) || DeviceName == pc || DeviceName == DeviceNameFromPc;
        if (!fromPc || (DeviceName == pc && DeviceNameFromPc == pc)) return false;
        DeviceName = DeviceNameFromPc = pc;
        return true;
    }

    /// <summary>What the user put in the name box; an empty box goes back to the Windows name.</summary>
    internal void SetDeviceName(string name, string pc)
    {
        DeviceName = name.Length > 0 ? name : pc;
        DeviceNameFromPc = DeviceName == pc ? pc : null;
    }

    /// <summary>Set by --snapshot and other offline renders: they change settings to draw a window and must not keep them.</summary>
    internal static bool ReadOnly { get; set; }

    static readonly object SaveLock = new();

    public void Save()
    {
        if (ReadOnly) return;
        if (Desktop is { } desktop) { _ = desktop.Save(this); return; }
        SaveLocal();
    }

    internal Task<bool> SaveAsync()
    {
        if (ReadOnly) return Task.FromResult(true);
        if (Desktop is { } desktop) return desktop.Save(this);
        try
        {
            SaveLocal();
            return Task.FromResult(true);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            return Task.FromResult(false);
        }
    }

    void SaveLocal()
    {
        var json = JsonSerializer.Serialize(this, Options);
        lock (SaveLock)
        {
            Directory.CreateDirectory(Folder);
            var tmp = FilePath + ".tmp";
            File.WriteAllText(tmp, json);
            File.Move(tmp, FilePath, true);
        }
    }
}

/// <summary>A relay rule as stored in Settings.RelayRules (two RelayEnd.Serialize strings).</summary>
public sealed class RelayRuleData
{
    public string From { get; set; } = "";
    public string To { get; set; } = "";
}
