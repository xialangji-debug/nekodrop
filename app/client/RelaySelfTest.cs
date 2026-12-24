// SPDX-License-Identifier: GPL-2.0-only
using System.IO;

namespace NekoDrop;

internal static class RelaySelfTest
{
    internal static int Run()
    {
        var folder = Directory.CreateTempSubdirectory("nekodrop-relay-");
        try
        {
            if (!ProtocolCatalog.Create().Single(spec => spec.Name == LocalSendEngine.ProtocolName).UntrustedNames)
                throw new InvalidOperationException("LocalSend display names must not opt into remembered acceptance");
            var localSend = new RelayEnd(RelayEnd.LocalSend, "ls:fixture", "LocalSend fixture");
            var airDrop = new RelayEnd(RelayEnd.AirDrop, "AirDrop fixture", "AirDrop fixture");
            var settings = new Settings { LocalSendOn = true, Discoverable = true };
            if (Relay.Blocker(new(localSend, airDrop), settings) != L.T("relay.localSendSource") ||
                Relay.Blocker(new(airDrop, localSend), settings) != "")
                throw new InvalidOperationException("LocalSend can be a relay destination but cannot authorize an incoming relay");
            if (App.ShouldAutoAcceptOffer("off", true, true, false, true, false, false, true) ||
                App.ShouldAutoAcceptOffer("contacts", true, true, false, true, false, true, true) ||
                !App.ShouldAutoAcceptOffer("everyone", true, true, false, true, false, false, false) ||
                App.ShouldAutoAcceptOffer("everyone", false, true, false, true, false, false, false) ||
                !App.ShouldAutoAcceptOffer("contacts", false, true, true, true, false, false, false) ||
                !App.ShouldAutoAcceptOffer("off", false, false, false, true, true, false, false) ||
                App.ShouldAutoAcceptOffer("off", false, true, false, true, false, false, false, true) ||
                App.ShouldAutoAcceptOffer("contacts", false, true, false, true, false, false, false, true) ||
                !App.ShouldAutoAcceptOffer("everyone", false, true, false, true, false, false, false, true) ||
                App.ShouldAutoAcceptOffer("off", false, true, false, false, false, false, false, true) ||
                App.ShouldAutoAcceptOffer("contacts", false, true, false, false, false, false, false, true) ||
                !App.ShouldAutoAcceptOffer("everyone", false, true, false, false, false, false, false, true))
                throw new InvalidOperationException("Incoming offer policy changed for LocalSend, bridges, public Xiaomi or trusted senders");

            var still = Path.Combine(folder.FullName, "photo.jpg");
            var video = Path.Combine(folder.FullName, "photo.mp4");
            File.WriteAllBytes(still, [1]);
            File.WriteAllBytes(video, [2]);
            File.WriteAllText(Path.Combine(folder.FullName, "web.url"), "[InternetShortcut]\nURL=https://example.org/");

            var notes = Path.Combine(folder.FullName, "notes.txt");
            var link = Path.Combine(folder.FullName, "link.txt");
            var shortcut = Path.Combine(folder.FullName, "link.webloc");
            const string wiki = "https://en.wikipedia.org/wiki/Function_(mathematics)";
            File.WriteAllText(notes, $"Meeting notes: {wiki} read before Friday");
            File.WriteAllText(link, $" {wiki}\r\n");
            File.WriteAllText(shortcut, """
                <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
                <plist><dict><key>Other</key><string>https://example.org/other</string>
                <key>URL</key><string>https://example.org/?a=1&amp;b=2</string></dict></plist>
                """);
            var share = Path.Combine(folder.FullName, "share.TXT");
            var multiple = Path.Combine(folder.FullName, "multiple.txt");
            File.WriteAllText(share, "【标题】 https://b23.tv/xxxx");
            File.WriteAllText(multiple, $"{wiki}\nhttps://example.org/");
            var mixed = Relay.FilesToForward(folder.FullName,
                ["notes.txt", "link.txt", "share.TXT", "multiple.txt", "link.webloc", "web.url"],
                new Dictionary<string, string>());
            if (!mixed.Files.SequenceEqual([notes, link, share, multiple]) || !mixed.Temp.SequenceEqual(mixed.Files) ||
                TransferHistory.TryReadUrlFile(share) != "" ||
                TransferHistory.TryReadUrlFile(multiple) != "" ||
                TransferHistory.TryReadUrlFile(link) != wiki ||
                TransferHistory.TryReadUrlFile(shortcut) != "https://example.org/?a=1&b=2")
                throw new InvalidOperationException("Relay must keep text attachments and preserve exact shortcut URLs");
            File.WriteAllText(shortcut, "<plist><dict><key>Other</key><string>https://example.org/</string></dict></plist>");
            if (TransferHistory.TryReadUrlFile(shortcut) != "")
                throw new InvalidOperationException("A webloc without a URL key must not be treated as a link");

            var plain = Relay.FilesToForward(folder.FullName, ["photo.jpg", "photo.mp4", "web.url", "photo.jpg"],
                new Dictionary<string, string>());
            if (!plain.Files.SequenceEqual([still, video]) || !plain.Temp.SequenceEqual([still, video]))
                throw new InvalidOperationException("Relay must keep both received media files, once each");
            Console.WriteLine("PASS relay forwards both same-stem media files");

            var occupied = Path.Combine(folder.FullName, "photo (2).jpg");
            Directory.CreateDirectory(occupied);
            var oldTemp = still + ".tmp";
            File.WriteAllText(oldTemp, "keep");
            var outputs = new string[2];
            Parallel.For(0, 2, i => outputs[i] = MediaHelper.SaveConvertedJpeg(folder.FullName, "photo",
                stream => stream.WriteByte((byte)(10 + i))));
            if (outputs[0] == outputs[1] || File.ReadAllBytes(outputs[0])[0] != 10 || File.ReadAllBytes(outputs[1])[0] != 11 ||
                File.ReadAllBytes(still)[0] != 1 || !Directory.Exists(occupied) || File.ReadAllText(oldTemp) != "keep")
                throw new InvalidOperationException("Concurrent JPEG conversions must preserve existing files and directories");
            try
            {
                MediaHelper.SaveConvertedJpeg(folder.FullName, "broken", _ => throw new IOException("encoder failed"));
                throw new InvalidOperationException("Expected encoding failure");
            }
            catch (IOException e) when (e.Message == "encoder failed") { }
            if (Directory.GetFiles(folder.FullName, "*.tmp").Length != 1 || File.Exists(Path.Combine(folder.FullName, "broken.jpg")))
                throw new InvalidOperationException("Failed JPEG conversion left a partial file");

            var heic = Path.Combine(folder.FullName, "live.heic");
            var jpg = Path.Combine(folder.FullName, "live.jpg");
            var movie = Path.Combine(folder.FullName, "live.mov");
            foreach (var path in new[] { heic, jpg, movie }) File.WriteAllBytes(path, [3]);
            var converted = Relay.FilesToForward(folder.FullName, ["live.heic", "live.mov"],
                new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase) { [heic] = jpg });
            if (!converted.Files.SequenceEqual([jpg, movie]) || !converted.Temp.SequenceEqual([jpg, movie, heic]))
                throw new InvalidOperationException("Relay must send the converted JPG and clean up the HEIC as well");
            Console.WriteLine("PASS relay forwards the converted JPG and cleans up its HEIC");

            if (!RelayEnd.Supports(RelayEnd.AirDrop) || !RelayEnd.Supports(RelayEnd.Mta) ||
                !RelayEnd.Supports(RelayEnd.LocalSend) || !RelayEnd.Supports(RelayEnd.Xiaomi) ||
                !RelayEnd.Supports(XiaomiLyraShareEngine.ProtocolName) ||
                RelayEnd.Supports(QuickShareEngine.Protocol) || RelayEnd.Supports(HuaweiShareEngine.Protocol))
                throw new InvalidOperationException("RelayEnd.Supports mismatch for relay-eligible protocols");

            var xiaomiRule = new RelayRule(new RelayEnd(RelayEnd.AirDrop, "iPhone", "iPhone"),
                                           new RelayEnd(RelayEnd.Xiaomi, "Xiaomi 15", "Xiaomi 15"));
            if (Relay.Blocker(xiaomiRule, new Settings { Discoverable = true, XiaomiShareOn = false }).Length == 0)
                throw new InvalidOperationException("Relay.Blocker missed disabled Xiaomi Share");
            if (Relay.Blocker(xiaomiRule, new Settings { Discoverable = true, XiaomiShareOn = true }).Length != 0)
                throw new InvalidOperationException("Relay.Blocker falsely blocked enabled Xiaomi Share");
            Console.WriteLine("PASS relay eligibility and Xiaomi blocker checks");
            return 0;
        }
        finally { folder.Delete(recursive: true); }
    }
}
