// SPDX-License-Identifier: GPL-2.0-only
using System.Security.Cryptography;
using System.Text;

namespace NekoDrop.Service;

/// <summary>
/// Offline self-tests for NPP-Radio v1 manifests, zero-trust ECDSA signature verification,
/// PCIe/USB hardware matching, plugin launch planning, and structured JSON-Lines event parsing.
/// </summary>
internal static class RadioPluginSelfTest
{
    public static List<string> Run()
    {
        var fail = new List<string>();
        void Check(bool ok, string what) { if (!ok) fail.Add("radio plugin: " + what); }

        // 1. Hardware ID parsing (PCIe + USB).
        Check(RadioHardwareId.TryParseUsbId(@"USB\VID_0E8D&PID_7961\000000000", out var uv, out var up) &&
              uv == "0E8D" && up == "7961", "USB VID/PID parsing");
        Check(RadioHardwareId.TryParseUsbId(@"usb\vid_0bda&pid_8812&mi_00\6&1", out uv, out up) &&
              uv == "0BDA" && up == "8812", "USB lower-case VID/PID parsing");
        Check(!RadioHardwareId.TryParseUsbId(@"USB\VID_0BDA&PID_88121", out _, out _), "5-digit USB PID rejected");
        Check(!RadioHardwareId.TryParseUsbId(@"PCI\VEN_8086&DEV_43F0", out _, out _), "PCI ID rejected by USB parser");

        // 2. Manifest validation (valid & invalid cases).
        const string validJson = """
            {
              "api": 1,
              "id": "community-mt7921u",
              "name": "MediaTek MT7921AU USB Radio",
              "version": "1.0.0",
              "author": "community",
              "exe": "bin/radio-mt7921u.exe",
              "stop": "quit",
              "grammar": "npp-v1",
              "capabilities": {
                "concurrentWifi": false,
                "highThroughput": true,
                "structuredEvents": true
              },
              "adapters": [
                {
                  "bus": "usb",
                  "vendorId": "0E8D",
                  "deviceId": "7961",
                  "vendorName": "MediaTek",
                  "familyName": "MT7921AU (USB)",
                  "vendorProviderPatterns": ["MediaTek"],
                  "chipArgs": ["--usb"]
                },
                {
                  "bus": "pcie",
                  "vendorId": "17CB",
                  "deviceId": "1103",
                  "vendorName": "Qualcomm",
                  "familyName": "WCN6855",
                  "minBarBytes": "0x200000",
                  "subsystemPattern": "SUBSYS_110317CB"
                }
              ]
            }
            """;
        var parsed = RadioPluginManifest.Parse(validJson);
        Check(parsed.Id == "community-mt7921u" && parsed.Adapters.Count == 2 &&
              parsed.Adapters[0].Bus == RadioBusKind.Usb && parsed.Adapters[1].MinBarBytes == 0x200000,
              "valid radio.json parsed cleanly");
        Check(parsed.TryMatchHardware(@"USB\VID_0E8D&PID_7961\1234", out var m0) && m0?.FamilyName == "MT7921AU (USB)",
              "USB adapter matched");
        Check(parsed.TryMatchHardware(@"PCI\VEN_17CB&DEV_1103&SUBSYS_110317CB\4&1", out var m1) && m1?.FamilyName == "WCN6855",
              "PCIe adapter with subsystem matched");
        Check(!parsed.TryMatchHardware(@"PCI\VEN_17CB&DEV_1103&SUBSYS_999917CB\4&1", out _),
              "PCIe adapter subsystem filter rejects mismatch");

        // Reject malformed manifests (bad API, path traversal, non-exe, bad VID).
        foreach (var (label, bad) in new[]
        {
            ("wrong api", validJson.Replace("\"api\": 1", "\"api\": 99")),
            ("path traversal", validJson.Replace("bin/radio-mt7921u.exe", "../evil.exe")),
            ("rooted exe", validJson.Replace("bin/radio-mt7921u.exe", "C:\\\\Windows\\\\notepad.exe")),
            ("non-exe", validJson.Replace("bin/radio-mt7921u.exe", "bin/radio.ps1")),
            ("bad id", validJson.Replace("community-mt7921u", "../bad")),
            ("bad hex vid", validJson.Replace("0E8D", "0E8G")),
        })
        {
            bool threw = false;
            try { RadioPluginManifest.Parse(bad); }
            catch (FormatException) { threw = true; }
            Check(threw, $"invalid manifest rejected ({label})");
        }

        // 3. Zero-trust signature gate & SHA-256 pinning on disk in a temp dir.
        var tempRoot = Path.Combine(Path.GetTempPath(), "nekodrop-radio-plugin-test-" + Guid.NewGuid().ToString("N"));
        try
        {
            var pluginDir = Path.Combine(tempRoot, "mt7921u");
            Directory.CreateDirectory(Path.Combine(pluginDir, "bin"));
            var exePath = Path.Combine(pluginDir, "bin", "radio-mt7921u.exe");
            var exeBytes = Encoding.UTF8.GetBytes("stub-radio-binary-v1");
            File.WriteAllBytes(exePath, exeBytes);
            var exeHash = Convert.ToHexString(SHA256.HashData(exeBytes)).ToLowerInvariant();

            var manifestWithHash = validJson.Replace("\"exe\": \"bin/radio-mt7921u.exe\",",
                $"\"exe\": \"bin/radio-mt7921u.exe\", \"exeSha256\": \"{exeHash}\",");
            var manifestBytes = Encoding.UTF8.GetBytes(manifestWithHash);
            File.WriteAllBytes(Path.Combine(pluginDir, "radio.json"), manifestBytes);

            // Unsigned rejected by default.
            var rejectedUnsigned = RadioPluginHost.LoadFromDirectory(tempRoot, allowUnsignedLocal: false);
            Check(rejectedUnsigned.Count == 0, "unsigned plugin rejected when allowUnsignedLocal is false");

            // Unsigned accepted only in explicit local dev mode.
            var devLoaded = RadioPluginHost.LoadFromDirectory(tempRoot, allowUnsignedLocal: true);
            Check(devLoaded.Count == 1 && !devLoaded[0].SignatureVerified && devLoaded[0].Profiles.Count == 2,
                  "unsigned plugin accepted in dev mode");

            // Test CardCatalog lookup & launch planning with loaded plugin.
            try
            {
                RadioPluginHost.SetLoadedForTest(devLoaded);
                var usbProfile = CardCatalog.MatchActive(@"USB\VID_0E8D&PID_7961\0001");
                Check(usbProfile is { Bus: CardCatalog.UsbBus, FamilyName: "MT7921AU (USB)" },
                      "CardCatalog.MatchActive resolves plugin USB adapter");
                if (usbProfile is not null)
                {
                    var launch = CardCatalog.BuildRadioLaunch(usbProfile, 149, "US", null, true, false, highThroughput: true);
                    Check(launch.ExePath == Path.GetFullPath(exePath) &&
                          launch.Args.SequenceEqual(["149", "--width", "80", "--usb", "--country", "US", "--he80", "--json-events"]),
                          "NPP-Radio v1 launch planning for plugin adapter");
                }
            }
            finally
            {
                RadioPluginHost.SetLoadedForTest([]);
            }

            // Signed with ephemeral ECDSA P-256 keypair: accepted with allowUnsignedLocal=false.
            using var ecdsa = ECDsa.Create(ECCurve.NamedCurves.nistP256);
            var pubB64 = Convert.ToBase64String(ecdsa.ExportSubjectPublicKeyInfo());
            var sig = Convert.ToBase64String(ecdsa.SignData(manifestBytes, HashAlgorithmName.SHA256, DSASignatureFormat.Rfc3279DerSequence));
            File.WriteAllText(Path.Combine(pluginDir, "radio.json.sig"), sig);

            var signedLoaded = RadioPluginHost.LoadFromDirectory(tempRoot, allowUnsignedLocal: false, trustedPublicKeys: [pubB64]);
            Check(signedLoaded.Count == 1 && signedLoaded[0].SignatureVerified,
                  "valid ECDSA-signed plugin accepted");

            // Tampered exe binary fails SHA-256 pin check even with valid manifest signature.
            File.WriteAllBytes(exePath, Encoding.UTF8.GetBytes("tampered-binary"));
            var tamperedExe = RadioPluginHost.LoadFromDirectory(tempRoot, allowUnsignedLocal: false, trustedPublicKeys: [pubB64]);
            Check(tamperedExe.Count == 0, "tampered executable rejected by exeSha256 pin");

            // Restore exe, tamper manifest -> signature fails even when allowUnsignedLocal=true!
            File.WriteAllBytes(exePath, exeBytes);
            File.WriteAllText(Path.Combine(pluginDir, "radio.json"), manifestWithHash + " ");
            var badSig = RadioPluginHost.LoadFromDirectory(tempRoot, allowUnsignedLocal: true, trustedPublicKeys: [pubB64]);
            Check(badSig.Count == 0, "invalid signature rejected even in dev mode");
        }
        finally
        {
            try { Directory.Delete(tempRoot, recursive: true); } catch (Exception) { }
        }

        // 4. NPP-Radio v1 JSON-Lines parser + legacy text fallback.
        {
            var r1 = RadioControlParser.ParseLine("""10:00:01.000 radio: {"npp":1,"event":"ready","channel":149,"mac":"aa:bb:cc:dd:ee:ff"}""");
            Check(r1.OfType<RadioReadyEvent>().SingleOrDefault() is { Channel: 149, FactoryMac: "AABBCCDDEEFF" } &&
                  r1.OfType<RadioFactoryMacEvent>().SingleOrDefault() is { Mac: "AABBCCDDEEFF" },
                  "JSON ready + factory mac event");

            var r2 = RadioControlParser.ParseLine("""{"event":"stats","rx":42,"awdl":15,"to_us":7,"tx_submitted":100,"tx_done":95,"tx_failed":2}""");
            Check(r2.SingleOrDefault() is RadioStatsEvent { RxFrames: 42, RxAwdl: 15, RxToUs: 7, TxSubmitted: 100, TxDone: 95, TxFailed: 2 },
                  "JSON stats event");

            var r3 = RadioControlParser.ParseLine("""{"event":"peer","channel":149,"country":"JP","sequence":[44,149]}""");
            Check(r3.SingleOrDefault() is RadioPeerEvent { Channel: 149, Country: "JP", Sequence: [44, 149] },
                  "JSON peer event");

            var r4 = RadioControlParser.ParseLine("""{"event":"bss","bssid":"00:11:22:33:44:55","channel":36,"dbm":-52,"security":"wpa2","ssid":"HomeWiFi"}""");
            Check(r4.SingleOrDefault() is RadioBssEvent { Bssid: "00:11:22:33:44:55", Channel: 36, Dbm: -52, Security: "wpa2", Ssid: "HomeWiFi" },
                  "JSON bss event");

            var r5 = RadioControlParser.ParseLine("""{"event":"fault","kind":"off_bus","detail":"pcie read 0xffffffff"}""");
            Check(r5.SingleOrDefault() is RadioFaultEvent { Kind: "off_bus", Detail: "pcie read 0xffffffff" },
                  "JSON fault event");

            var r6 = RadioControlParser.ParseLine("10:00:05.100 radio: client connected (shm=1)");
            Check(r6.SingleOrDefault() is RadioClientEvent { Attached: true, Shm: true },
                  "legacy client connected (shm=1)");

            var r7 = RadioControlParser.ParseLine("10:00:05.200 radio: rx: 50 frames, 12 awdl, 4 addressed to us");
            Check(r7.SingleOrDefault() is RadioStatsEvent { RxFrames: 50, RxAwdl: 12, RxToUs: 4 },
                  "legacy lower-case awdl rx stats");
        }

        // 5. Validate built-in radio.json manifests when running inside the source checkout.
        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        while (dir is not null && !File.Exists(Path.Combine(dir.FullName, "NekoDrop.sln")))
            dir = dir.Parent;
        if (dir is not null)
        {
            foreach (var rel in new[] { "iwxradio", "iwmradio", "mtradio", "mtkradio", "rtw89radio" })
            {
                var path = Path.Combine(dir.FullName, rel, "radio.json");
                Check(File.Exists(path), $"{rel}/radio.json exists");
                if (File.Exists(path))
                {
                    var m = RadioPluginManifest.Parse(File.ReadAllText(path));
                    Check(m.Adapters.Count > 0, $"{rel}/radio.json lists adapters");
                }
            }
        }

        return fail;
    }
}
