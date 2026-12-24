// SPDX-License-Identifier: GPL-2.0-only
namespace NekoDrop.Service;

/// <summary>
/// MediaTek: one grammar for both daemons (nekodrop-radio-mt.exe for MT7902 /
/// MT7925 / MT7927, nekodrop-radio-mtk.exe for MT7922 / MT7921): channel, width, chip
/// flags, --country, --sta-config (Concurrent: the host-side 5 GHz station
/// shares the card's one channel with AWDL), --he80.
/// </summary>
public sealed class MediaTekBackend : IVendorBackend
{
    public RadioVendor Vendor => RadioVendor.MediaTek;
    public string VendorId => "14C3";
    public IReadOnlyList<string> PciVendorIds { get; } = ["14C3", "0B48"];
    public IReadOnlyList<IChipModule> Chips { get; } = [new Mt7902Chip(), new Mt7925Chip(), new Mt792xChip(), new Mt7927Chip()];

    public IReadOnlyList<string> BuildArgs(IChipModule chip, RadioStart s)
    {
        var args = new List<string> { s.Channel.ToString(), "--width", s.Width.ToString() };
        args.AddRange(chip.ChipArgs(s));
        if (s.FirmwareCountry is { } c) args.AddRange(["--country", c]);
        if (s.StaConf is not null) args.AddRange(["--sta-config", s.StaConf]);
        if (chip.TakesHe80(s)) args.Add("--he80");
        return args;
    }

    /// <summary>Every MediaTek radio: awdld's high-throughput side; the station writes its TAP frames
    /// on the threads sta.conf asks for.</summary>
    internal static RadioOptions Options(AdapterProfile profile) =>
        RadioOptions.HighThroughput | (profile.Capabilities.SupportsConcurrentWifi ? RadioOptions.DataPlaneAccel : RadioOptions.None);
}

/// <summary>MT7902 (mtradio/): the awdld side of high throughput only.</summary>
public sealed class Mt7902Chip : IChipModule
{
    public ChipKind Kind => ChipKind.Mt7902;
    public RadioVendor Vendor => RadioVendor.MediaTek;
    public string ExeName => "nekodrop-radio-mt.exe";
    public ChipTraits Traits { get; } = new() { Stop = RadioStop.Quit, SlowScan = true, SingleStream = true };
    public RadioOptions Supported(AdapterProfile profile) => MediaTekBackend.Options(profile);
}

/// <summary>
/// MT7925 / RZ717 (mtradio/ --mt7925, docs/MT7925.md): 5 GHz only at 80 MHz on
/// a social channel, --he80 with the setting, and the card's own run-time behaviour.
/// </summary>
public sealed class Mt7925Chip : IChipModule
{
    public ChipKind Kind => ChipKind.Mt7925;
    public RadioVendor Vendor => RadioVendor.MediaTek;
    public string ExeName => "nekodrop-radio-mt.exe";
    public ChipTraits Traits { get; } = new()
    {
        Stop = RadioStop.Quit, SlowScan = true, PanelHints = true, RestoreDriverOnFailedStart = true, PassiveChannelFallback = false,
        ReportsFirmwareMac = true, LiveStationModeSwitch = true,
    };
    public RadioOptions Supported(AdapterProfile profile) => MediaTekBackend.Options(profile);

    static readonly HashSet<string> Unii3Regions = new(StringComparer.OrdinalIgnoreCase)
    {
        "TW", "CN", "HK", "MO", "US", "CA", "MX", "BR", "AR", "CL", "CO", "PE",
        "KR", "SG", "MY", "TH", "VN", "PH", "ID", "IN", "AU", "NZ",
    };

    static int Default5GhzSocialChannel(string? country)
    {
        var cc = country is { Length: 2 } c && c != "ZZ" && c != "00"
            ? c
            : System.Globalization.RegionInfo.CurrentRegion.TwoLetterISORegionName;
        return Unii3Regions.Contains(cc) ? 149 : 44;
    }

    internal static int SocialChannelFor(int channel, string? country) =>
        channel is 44 or 149 ? channel : Default5GhzSocialChannel(country);

    public int ChannelFor(int channel, string? country) => SocialChannelFor(channel, country);

    public RadioStart Adapt(RadioStart s) => s with { Channel = ChannelFor(s.Channel, s.Country), Width = 80 };
    public IEnumerable<string> ChipArgs(RadioStart s) => ["--mt7925"];
    public bool TakesHe80(RadioStart s) => s.HighThroughput;
    public bool AwdlHe80FollowsRadio => true;
}

/// <summary>
/// MT7927 / RZ738 (mtradio/ --mt7927): the MT7925 path with the MT7927's rings,
/// reset and band index (Linux mt76 mt7925). 5 GHz at 80 MHz on a social channel
/// like the MT7925; on demand only until a station is verified on the card.
/// </summary>
public sealed class Mt7927Chip : IChipModule
{
    public ChipKind Kind => ChipKind.Mt7927;
    public RadioVendor Vendor => RadioVendor.MediaTek;
    public string ExeName => "nekodrop-radio-mt.exe";
    public ChipTraits Traits { get; } = new()
    {
        Stop = RadioStop.Quit, SlowScan = true, PanelHints = true, RestoreDriverOnFailedStart = true, PassiveChannelFallback = false, ReportsFirmwareMac = true,
    };
    public RadioOptions Supported(AdapterProfile profile) => MediaTekBackend.Options(profile);
    public int ChannelFor(int channel, string? country) => Mt7925Chip.SocialChannelFor(channel, country);
    public RadioStart Adapt(RadioStart s) => s with { Channel = ChannelFor(s.Channel, s.Country), Width = 80 };
    public IEnumerable<string> ChipArgs(RadioStart s) => ["--mt7927"];
    public bool TakesHe80(RadioStart s) => s.HighThroughput;
    public bool AwdlHe80FollowsRadio => true;
}

/// <summary>MT7922 / MT7921 (mtkradio/): --he80 with the setting; full scans are slow.</summary>
public sealed class Mt792xChip : IChipModule
{
    public ChipKind Kind => ChipKind.Mt792x;
    public RadioVendor Vendor => RadioVendor.MediaTek;
    public string ExeName => "nekodrop-radio-mtk.exe";
    // Orderly WFDMA and firmware power-down before the card goes back (#54, #72).
    public ChipTraits Traits { get; } = new() { Stop = RadioStop.QuitCheckExit, SlowScan = true, FinishScanBeforeStop = true };
    public RadioOptions Supported(AdapterProfile profile) => MediaTekBackend.Options(profile);
    public bool TakesHe80(RadioStart s) => s.HighThroughput;
}
