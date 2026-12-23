// SPDX-License-Identifier: GPL-2.0-only
namespace NekoDrop.Service;

/// <summary>
/// Intel: one daemon (nekodrop-radio.exe, iwxradio) for every family; the
/// family differences are the card's capabilities and --family.
/// </summary>
public sealed class IntelBackend : IVendorBackend
{
    public RadioVendor Vendor => RadioVendor.Intel;
    public string VendorId => "8086";
    public IReadOnlyList<IChipModule> Chips { get; } = [new IwxChip(), new IwmChip()];

    public IReadOnlyList<string> BuildArgs(IChipModule chip, RadioStart s)
    {
        var args = new List<string> { s.Channel.ToString(), "--width", s.Width.ToString() };
        if (chip.Kind == ChipKind.Iwm)
        {
            args.AddRange(chip.ChipArgs(s));
            return args;
        }
        if (!string.IsNullOrEmpty(s.Country)) args.AddRange(["--country", s.Country]);
        if (s.StaConf is not null) args.AddRange(["--sta-config", s.StaConf]);
        var caps = s.Profile.Capabilities;
        var supported = chip.Supported(s.Profile);
        if (caps.SupportsFastSend) args.AddRange(["--tx-window", "64"]);
        if (s.Aggregate && caps.SupportsAggregate) args.Add("--aggregate");
        if (s.FastUnlock && supported.HasFlag(RadioOptions.FastUnlock)) args.Add("--fast-unlock");
        if (s.CoexPlan && supported.HasFlag(RadioOptions.CoexPlan)) args.Add("--coex-plan");
        if (s.BtCoexBalanced) args.AddRange(["--bt-coex", "1"]);
        // BE201 needs RX A-MSDU even at VHT rates. Keep awdld HE off regardless of saved settings.
        var be201 = CardCatalog.IsBe201(s.Profile);
        if (be201 ? s.Width == 80 : s.HighThroughput && supported.HasFlag(RadioOptions.HighThroughput)) args.Add("--he80");
        if (be201 || s.Profile.DeviceId == "272B" || CardCatalog.IsBe211(s.Profile)) args.Add("--bz-block-ack");
        args.AddRange(chip.ChipArgs(s));
        return args;
    }
}

/// <summary>Intel 22000 / AX210 / Bz families (iwxradio).</summary>
public sealed class IwxChip : IChipModule
{
    public ChipKind Kind => ChipKind.Iwx;
    public RadioVendor Vendor => RadioVendor.Intel;
    public string ExeName => "nekodrop-radio.exe";
    // IwxDevice::stop() resets the firmware and DMA; a hard kill leaves the card degraded.
    public ChipTraits Traits { get; } = new() { Stop = RadioStop.QuitCheckExit, EarlyFirmwareFault = true };

    public RadioOptions Supported(AdapterProfile profile)
    {
        var caps = profile.Capabilities;
        var options = RadioOptions.None;
        if (caps.SupportsConcurrentWifi)
            options |= RadioOptions.FastUnlock | RadioOptions.CoexPlan | RadioOptions.DataPlaneAccel | RadioOptions.StationWifi6;
        if (caps.SupportsAggregate && !CardCatalog.IsBe211(profile) && !CardCatalog.IsBe200(profile))
            options |= RadioOptions.HighThroughput;
        return options;
    }

    /// <summary>AX201 SoF/HR2 (docs/AX201-SOF.md): 5 GHz at 20 MHz, without HE80 (44 stalls at 80 MHz too, #478).</summary>
    public RadioStart Adapt(RadioStart s) =>
        s.Ax201SofNarrow149 && CardCatalog.IsAx201SofHr(s.Profile) && s.Channel > 14
            ? s with { Width = 20, HighThroughput = false, AwdlHe80Off = true }
            : s;

    /// <summary>--family when the model was chosen by hand (iwxradio/src/cards.h family_device).</summary>
    public IEnumerable<string> ChipArgs(RadioStart s) =>
        s.Profile.RadioFamily is { Length: > 0 } family ? ["--family", family] : [];
}

/// <summary>Intel 9000-series (Wireless-AC 9560, 8086:A370, iwmradio/): on-demand monitor/inject, takes --country when known.</summary>
public sealed class IwmChip : IChipModule
{
    public ChipKind Kind => ChipKind.Iwm;
    public RadioVendor Vendor => RadioVendor.Intel;
    public string ExeName => "nekodrop-radio-iwm.exe";
    public ChipTraits Traits { get; } = new() { Stop = RadioStop.QuitCheckExit };
    public RadioOptions Supported(AdapterProfile profile) => RadioOptions.None;
    public IEnumerable<string> ChipArgs(RadioStart s) => s.FirmwareCountry is { } c ? ["--country", c] : [];
}
