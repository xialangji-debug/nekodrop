// SPDX-License-Identifier: GPL-2.0-only
using System.Collections.Specialized;
using System.Text.Json.Nodes;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace NekoDrop;

/// <summary>
/// Settings in four tabs (the design's pivot): general (name, folder,
/// language, accent, start with Windows, hotkey), network and receiving
/// (mode, ask first, always-accept list), card and advanced (detected or
/// chosen card, experimental switches, diagnostic report), about and updates.
/// Save keeps the window open and says so; Cancel closes it.
/// </summary>
public partial class SettingsWindow : Window
{
    static App A => App.Instance;
    string? _customFolder;
    readonly List<string> _trusted;
    List<DefaultTarget> _defaultTargets = [];
    bool _modeEdited;
    bool _dockEdited;
    string _releasesUrl = Updater.ReleasesPage;

    /// <summary>Hides the settings of optional modules left out in Setup (Modules).</summary>
    void HideMissingModules()
    {
        if (!Modules.Has(Modules.Themes)) ThemeCard.Visibility = Visibility.Collapsed;
        if (!Modules.Has(Modules.DragFloat)) { HideRow(DragFloatBox); DragFloatDockRow.Visibility = Visibility.Collapsed; }
        if (!Modules.Has(Modules.Finder)) HideRow(FinderLookBox);
        if (!Modules.Has(Modules.Mta)) { HideCard(MtaOnBox); MtaBody.Visibility = Visibility.Collapsed; }
        if (!Modules.Has(Modules.LocalSend)) HideCard(LocalSendOnBox);
        if (!Modules.Has(Modules.QuickShare)) HideCard(QuickShareOnBox);
        if (!Modules.Has(Modules.Huawei)) HideCard(HuaweiShareOnBox);
        if (!Modules.Has(Modules.Xiaomi)) { HideCard(XiaomiShareOnBox); HideCard(XiaomiAccountButton); }
        if (!Modules.Has(Modules.Relay)) HideCard(MtaRelayBox);
        // The page of other share protocols goes when none of them is installed.
        if (!new[] { Modules.Mta, Modules.LocalSend, Modules.QuickShare, Modules.Huawei, Modules.Xiaomi, Modules.Relay }.Any(Modules.Has))
            TabMta.Visibility = Visibility.Collapsed;
    }

    /// <summary>Collapses the card (a Border directly on a settings page) holding the element.</summary>
    static void HideCard(FrameworkElement e)
    {
        for (DependencyObject? cur = e; cur is not null; cur = LogicalTreeHelper.GetParent(cur))
            if (cur is Border b && LogicalTreeHelper.GetParent(b) is StackPanel { Name: { } n } && n.StartsWith("Page", StringComparison.Ordinal))
            { b.Visibility = Visibility.Collapsed; return; }
    }

    /// <summary>Collapses the row holding a toggle and the rule line above it.</summary>
    static void HideRow(FrameworkElement toggle)
    {
        if (LogicalTreeHelper.GetParent(toggle) is not FrameworkElement row || LogicalTreeHelper.GetParent(row) is not Panel list) return;
        row.Visibility = Visibility.Collapsed;
        int i = list.Children.IndexOf(row);
        if (i > 0 && list.Children[i - 1] is Border rule && rule.Child is null) rule.Visibility = Visibility.Collapsed;
    }

    public SettingsWindow(string tab = "general")
    {
        InitializeComponent();
        Native.Chrome(this);
        HideMissingModules();
        var s = A.Settings;
        NameBox.Text = s.DeviceName;
        _customFolder = s.CustomSaveFolder;
        FolderText.Text = s.SaveFolder;
        (s.AutoAcceptMode switch
        {
            "everyone" => AutoAcceptEveryone,
            "contacts" => AutoAcceptContacts,
            _ => AutoAcceptOff,
        }).IsChecked = true;
        (s.MediaFormat == "original" ? MediaOriginal : MediaCompatible).IsChecked = true;
        AutoConvertHeicBox.IsChecked = s.AutoConvertHeic;
        AutoCopyTextBox.IsChecked = s.AutoCopyReceivedText;
        SortReceivedFilesBox.IsChecked = s.SortReceivedFiles;
        PreserveTimestampsBox.IsChecked = s.PreserveTimestamps;
        StartupBox.IsChecked = s.StartWithWindows;
        HotkeyBox.IsChecked = s.Hotkey;
        ShowSpeedBox.IsChecked = s.ShowTransferSpeed;
        DragFloatBox.IsChecked = s.DragFloatWindow;
        FinderLookBox.IsChecked = s.FinderLook;
        if (new System.Security.Principal.WindowsPrincipal(System.Security.Principal.WindowsIdentity.GetCurrent())
                .IsInRole(System.Security.Principal.WindowsBuiltInRole.Administrator))
            AdminHint.Visibility = Visibility.Visible;
        if (s.DragFloatDock != "custom")
        {
            (s.DragFloatDock switch
            {
                "left" => DockLeft,
                "top" => DockTop,
                "bottom" => DockBottom,
                _ => DockRight,
            }).IsChecked = true;
        }
        _dockEdited = false;
        DragFloat_Changed(DragFloatBox, new RoutedEventArgs());
        AppleIdOnBox.IsChecked = s.AppleIdOn;
        AppleIdOn_Changed(AppleIdOnBox, new RoutedEventArgs());
        AppleIdClientInfoBox.Text = s.AppleIdClientInfo;
        AppleIdUserAgentBox.Text = s.AppleIdUserAgent;
        AppleIdHeadersDefault.Text = L.F("aid.headersDefault", AppleIdSession.DefaultUserAgent, AppleIdSession.SuggestedClientInfo);
        MtaOnBox.IsChecked = s.MtaOn;
        if (MtaEngine.NameTooShort(Environment.MachineName))
        {
            MtaShortName.Text = L.F("mta.shortName", Environment.MachineName);
            MtaShortName.Visibility = Visibility.Visible;
        }
        LocalSendOnBox.IsChecked = s.LocalSendOn;
        QuickShareOnBox.IsChecked = s.QuickShareOn;
        HuaweiShareOnBox.IsChecked = s.HuaweiShareOn;
        XiaomiShareOnBox.IsChecked = s.XiaomiShareOn;
        (s.XiaomiMode == "everyone" ? XiaomiModeEveryone : XiaomiModeAccount).IsChecked = true;
        ShowXiaomiLyraStatus();
        MtaRelayBox.IsChecked = s.RelayOn;
        MtaRelayKeepLocalBox.IsChecked = s.MtaRelayKeepLocal;
        _relayRules = Relay.Load(s.RelayRules);
        FillRelayChoices();
        ShowRelayRules();
        _defaultTargets = DefaultDevices.Load(s.DefaultDevices);
        FillDefaultChoices();
        ShowDefaultDevices();
        MtaOn_Changed(MtaOnBox, new RoutedEventArgs());
        ShowReceive();
        ShowIdentity();
        _hotkeyKeys = Hotkey.TryParse(s.HotkeyKeys, out _, out _) ? s.HotkeyKeys : Hotkey.Default;
        ShowHotkey();
        foreach (ComboBoxItem item in LanguageBox.Items)
            SortLanguageBox.Items.Add(new ComboBoxItem { Tag = item.Tag,
                Content = item.Tag as string == "auto" ? L.T("set.followApp") : item.Content });
        SortLanguageBox.SelectedItem = SortLanguageBox.Items.OfType<ComboBoxItem>()
            .FirstOrDefault(item => item.Tag as string == s.SortFolderLanguage) ?? SortLanguageBox.Items[0];
        LanguageBox.SelectedItem = LanguageBox.Items.OfType<ComboBoxItem>()
            .FirstOrDefault(item => string.Equals(item.Tag as string, s.Language, StringComparison.Ordinal)) ?? LanguageBox.Items[0];
        BuildAccents(s.Accent);
        (s.HubIcon switch { "desktop" => HubDesktop, "laptop" => HubLaptop, _ => HubAuto }).IsChecked = true;
        (TrayGlyph.Chosen(s.TrayIcon) ? TrayMono : TrayColour).IsChecked = true;
        _trusted = [.. s.AlwaysAccept];
        ShowTrusted();
        var mode = A.QuickModes.Requested ?? (string?)A.Service.Last?["mode"] ?? "concurrent";
        ModeConcurrent.IsChecked = mode == "concurrent";
        ModeOnDemand.IsChecked = mode == "ondemand";
        ModeOff.IsChecked = mode == "off";
        foreach (var option in new[] { ModeConcurrent, ModeOnDemand, ModeOff })
        {
            option.Checked += ModeEdited;
            option.Click += ModeEdited;
        }
        FastUnlockBox.IsChecked = (bool?)A.Service.Last?["fastUnlock"] ?? false;
        CoexPlanBox.IsChecked = (bool?)A.Service.Last?["coexPlan"] ?? false;
        HighThroughputBox.IsChecked = (bool?)A.Service.Last?["highThroughput"] ?? false;
        DataPlaneAccelBox.IsChecked = (bool?)A.Service.Last?["dataPlaneAccel"] ?? false;
        StationWifi6Box.IsChecked = (bool?)A.Service.Last?["stationWifi6"] ?? false;
        var pinnedChannel = (int?)A.Service.Last?["pinChannel"] ?? 0;
        foreach (ComboBoxItem item in PinChannelBox.Items)
            if (item.Tag is string tag && tag == pinnedChannel.ToString()) { PinChannelBox.SelectedItem = item; break; }
        var supported = A.Service.Last?["supportedOptions"] as JsonArray;
        var anyUnsupported = false;
        foreach (var (box, name) in new[] { (FastUnlockBox, "fastUnlock"), (CoexPlanBox, "coexPlan"), (HighThroughputBox, "highThroughput"),
                                            (DataPlaneAccelBox, "dataPlaneAccel"), (StationWifi6Box, "stationWifi6") })
        {
            // An older service does not say: every option stays usable.
            if (supported is null || supported.Any(n => (string?)n == name)) continue;
            anyUnsupported = true;
            box.IsEnabled = false;
            ((UIElement)box.Parent).Opacity = 0.5;
        }
        OptionsUnsupportedNote.Visibility = anyUnsupported ? Visibility.Visible : Visibility.Collapsed;
        KeepMacBox.IsChecked = (bool?)A.Service.Last?["keepWindowsMac"] ?? true;
        QuickReleaseBox.IsChecked = (bool?)A.Service.Last?["quickReleaseOnDemand"] ?? false;
        var idleSec = (int?)A.Service.Last?["idleSeconds"] ?? 90;
        (idleSec <= 15 ? Idle15 : idleSec <= 30 ? Idle30 : idleSec <= 60 ? Idle60 : Idle90).IsChecked = true;
        CheckUpdatesBox.IsChecked = s.CheckUpdates;
        PreviewUpdatesBox.IsChecked = s.PreviewUpdates;
        UpdateSourceBox.Items.Clear();
        UpdateSourceBox.Items.Add(new ComboBoxItem { Tag = "auto", Content = L.T("set.updateSource.auto") });
        UpdateSourceBox.Items.Add(new ComboBoxItem { Tag = "github", Content = L.T("set.updateSource.github") });
        for (var i = 0; i < Updater.Mirrors.Length; i++)
            UpdateSourceBox.Items.Add(new ComboBoxItem { Tag = Updater.Mirrors[i], Content = L.F("set.updateSource.mirror", i + 1) });
        UpdateSourceBox.SelectedItem = UpdateSourceBox.Items.OfType<ComboBoxItem>()
            .FirstOrDefault(item => string.Equals(item.Tag as string, s.UpdateSource, StringComparison.Ordinal))
            ?? UpdateSourceBox.Items[0];
        DeleteInstallerBox.IsChecked = s.DeleteInstallerAfterInstall;
        (s.UpdateLaunch == "background" ? UpdateTray : UpdateWindow).IsChecked = true;
        VersionText.Text = "nekodrop " + Updater.CurrentText;
        Title = L.T("set.title") + " · nekodrop " + Updater.Current;
        ShowCard(A.Service.Last);
        A.Service.Reply += OnCardsReply;
        A.Model.Devices.CollectionChanged += OnDevicesListChanged;
        A.DefaultTargetsChanged += OnExternalDefaultTargetsChanged;
        Closed += (_, _) =>
        {
            A.Service.Reply -= OnCardsReply;
            A.Model.Devices.CollectionChanged -= OnDevicesListChanged;
            A.DefaultTargetsChanged -= OnExternalDefaultTargetsChanged;
        };
        A.Service.RequestCards();
        (tab switch { "network" => TabNetwork, "appleid" => TabAppleId, "mta" => TabMta, "plugins" => TabPlugins, "store" => TabStore, "hardware" => TabHardware, "updates" => TabUpdates, _ => TabGeneral }).IsChecked = true;
        SyncTitleBarChrome();
    }

    void MacMin_Click(object sender, RoutedEventArgs e) => WindowState = WindowState.Minimized;
    void MacZoom_Click(object sender, RoutedEventArgs e) =>
        WindowState = WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;

    void SyncTitleBarChrome()
    {
        var mac = Theme.Current.TitleBarStyle == "macos";
        MacLights.Visibility = mac ? Visibility.Visible : Visibility.Collapsed;
        WinCloseButton.Visibility = mac ? Visibility.Collapsed : Visibility.Visible;
        TitleCluster.HorizontalAlignment = mac ? HorizontalAlignment.Center : HorizontalAlignment.Left;
    }

    void ModeEdited(object sender, RoutedEventArgs e) => _modeEdited = true;
    void DockEdited(object sender, RoutedEventArgs e) => _dockEdited = true;

    void DragFloat_Changed(object sender, RoutedEventArgs e)
    {
        if (DragFloatDockRow is null) return;
        var on = DragFloatBox.IsChecked == true;
        DragFloatDockRow.IsEnabled = on;
        DragFloatDockRow.Opacity = on ? 1.0 : 0.45;
    }

    void Tab_Checked(object sender, RoutedEventArgs e)
    {
        if (PageGeneral is null) return; // still loading
        PageGeneral.Visibility = TabGeneral.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        PageNetwork.Visibility = TabNetwork.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        PageAppleId.Visibility = TabAppleId.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        PageMta.Visibility = TabMta.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        if (TabMta.IsChecked == true) BuildPluginProtocolCards();
        PagePlugins.Visibility = TabPlugins.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        if (TabPlugins.IsChecked == true) BuildStore();
        PageStore.Visibility = TabStore.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        if (TabStore.IsChecked == true) BuildOnline();
        PageHardware.Visibility = TabHardware.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        PageUpdates.Visibility = TabUpdates.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
    }

    // ------------------------------------------------------------- themes

    /// <summary>
    /// All themes from the unified Theme catalog: built-in accents, built-in
    /// framed themes, and user-installed custom .nekotheme packs.
    /// </summary>
    void BuildAccents(string chosen)
    {
        Theme.ReloadCustomThemes();
        AccentPanel.Children.Clear();
        var themes = Theme.AllThemes;
        var resolvedId = themes.FirstOrDefault(t => string.Equals(t.Id, chosen, StringComparison.OrdinalIgnoreCase))?.Id ?? "";

        foreach (var t in themes)
        {
            RadioButton rb;
            if (t.Id == "")
            {
                rb = new RadioButton
                {
                    Style = (Style)FindResource("Segment"),
                    Content = L.T("set.accent.system"),
                    Tag = "",
                    GroupName = "accent",
                    IsChecked = resolvedId == "",
                    Margin = new Thickness(0, 2, 8, 2),
                    VerticalAlignment = VerticalAlignment.Center,
                };
                rb.SetValue(FrameworkElement.NameProperty, "AccentSystem");
            }
            else
            {
                var tip = t.DisplayName();
                var desc = t.DisplayDescription();
                if (desc != "") tip += " · " + desc;
                if (!t.IsBuiltIn && t.Author != "") tip += $" ({t.Author})";
                rb = new RadioButton
                {
                    Style = (Style)FindResource("Swatch"),
                    Tag = t.Id,
                    GroupName = "accent",
                    Background = Theme.Swatch(t),
                    ToolTip = tip,
                    IsChecked = string.Equals(t.Id, resolvedId, StringComparison.OrdinalIgnoreCase),
                    Margin = t.Id == Theme.Colourful ? new Thickness(0, 2, 10, 2) : new Thickness(0, 2, 6, 2),
                };
                if (!t.IsBuiltIn)
                {
                    var captured = t;
                    var ctx = new ContextMenu();
                    if (TryFindResource("WinContextMenu") is Style ms) ctx.Style = ms;
                    var rm = new MenuItem { Header = L.T("set.themeRemove") };
                    if (TryFindResource("WinMenuItem") is Style mis) rm.Style = mis;
                    rm.Click += (_, _) => RemoveCustomTheme(captured);
                    ctx.Items.Add(rm);
                    rb.ContextMenu = ctx;
                }
            }
            rb.Checked += (_, _) => UpdateThemeRemoveButton();
            AccentPanel.Children.Add(rb);
        }
        UpdateThemeRemoveButton();
    }

    string ChosenAccent() =>
        AccentPanel.Children.OfType<RadioButton>().FirstOrDefault(r => r.IsChecked == true)?.Tag as string ?? "";

    void UpdateThemeRemoveButton()
    {
        if (ThemeRemoveButton is null) return;
        var selected = Theme.Find(ChosenAccent());
        ThemeRemoveButton.Visibility = selected is { IsBuiltIn: false } ? Visibility.Visible : Visibility.Collapsed;
    }

    void SetThemeDropHighlight(bool hot)
    {
        if (ThemeCard is null) return;
        if (hot) ThemeCard.SetResourceReference(Border.BorderBrushProperty, "Accent");
        else ThemeCard.ClearValue(Border.BorderBrushProperty);
    }

    static string? SingleDroppedThemePath(IDataObject data) =>
        data.GetDataPresent(DataFormats.FileDrop) &&
        data.GetData(DataFormats.FileDrop) is string[] { Length: 1 } paths &&
        Theme.IsThemeFile(paths[0]) ? paths[0] : null;

    void Window_PreviewDragOver(object sender, DragEventArgs e)
    {
        if (SingleDroppedThemePath(e.Data) is null) return;
        e.Effects = DragDropEffects.Copy;
        e.Handled = true;
        SetThemeDropHighlight(true);
    }

    void Window_PreviewDragLeave(object sender, DragEventArgs e) => SetThemeDropHighlight(false);

    void Window_PreviewDrop(object sender, DragEventArgs e)
    {
        SetThemeDropHighlight(false);
        if (SingleDroppedThemePath(e.Data) is not { } path) return;
        e.Handled = true;
        InstallThemeNow(path);
    }

    void ImportTheme_Click(object sender, RoutedEventArgs e)
    {
        var dlg = new Microsoft.Win32.OpenFileDialog
        {
            Title = L.T("set.themeImport"),
            Filter = "nekodrop theme (*.nekotheme;*.nekotheme.json)|*.nekotheme;*.nekotheme.json",
        };
        if (Native.ShowDialog(this, dlg, dlg.Title) == true)
            InstallThemeNow(dlg.FileName);
    }

    void InstallThemeNow(string path)
    {
        var (ok, msg) = A.TryInstallThemeFile(this, path, confirm: false);
        ThemeDropHint.Text = msg;
        ThemeDropHint.SetResourceReference(TextBlock.ForegroundProperty, ok ? "Success" : "Error");
        if (ok)
        {
            BuildAccents(A.Settings.Accent);
            SavedText.Text = "✓ " + msg;
        }
    }

    void RemoveTheme_Click(object sender, RoutedEventArgs e)
    {
        if (Theme.Find(ChosenAccent()) is { IsBuiltIn: false } custom)
            RemoveCustomTheme(custom);
    }

    void RemoveCustomTheme(ThemeDefinition custom)
    {
        var name = custom.DisplayName();
        if (!ConfirmWindow.Show(this, L.T("set.themeRemove"), L.F("set.themeRemoveAsk", name), L.T("set.themeRemove")))
            return;
        if (!Theme.UninstallCustom(custom.Id)) return;
        if (string.Equals(A.Settings.Accent, custom.Id, StringComparison.OrdinalIgnoreCase))
        {
            A.Settings.Accent = "";
            A.Settings.Save();
            A.ApplyTheme();
        }
        BuildAccents(A.Settings.Accent);
        ThemeDropHint.Text = L.F("set.themeRemoved", name);
        ThemeDropHint.SetResourceReference(TextBlock.ForegroundProperty, "Text2");
    }

    void OpenThemesFolder_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            var dir = Theme.CustomThemesDirectory;
            System.IO.Directory.CreateDirectory(dir);
            System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("explorer.exe", $"\"{dir}\"") { UseShellExecute = true });
        }
        catch (Exception) { }
    }

    // ----------------------------------------------------- always accept

    /// <summary>
    /// The list could only shrink: nothing added to it (#45). Offers the
    /// senders that asked lately, by the same name and model the check uses.
    /// </summary>
    void TrustedAdd_Click(object sender, RoutedEventArgs e)
    {
        var menu = new ContextMenu { PlacementTarget = TrustedAdd, Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom };
        if (TryFindResource("WinContextMenu") is Style menuStyle) menu.Style = menuStyle;
        var itemStyle = TryFindResource("WinMenuItem") as Style;
        foreach (var key in A.Settings.RecentSenders.Where(k => !_trusted.Contains(k)))
        {
            var item = new MenuItem { Header = key.Replace("|", " · ") };
            if (itemStyle is not null) item.Style = itemStyle;
            item.Click += (_, _) => { _trusted.Add(key); ShowTrusted(); };
            menu.Items.Add(item);
        }
        if (menu.Items.Count == 0)
        {
            var empty = new MenuItem { Header = L.T("set.trustedAddNone"), IsEnabled = false };
            if (itemStyle is not null) empty.Style = itemStyle;
            menu.Items.Add(empty);
        }
        menu.IsOpen = true;
    }

    void ShowTrusted()
    {
        TrustedTitle.Text = L.F("set.trustedCount", _trusted.Count);
        TrustedEmpty.Visibility = _trusted.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        TrustedList.Children.Clear();
        foreach (var t in _trusted)
        {
            var row = new DockPanel { Margin = new Thickness(0, 4, 0, 0) };
            var remove = new Button { Style = (Style)FindResource("WinButton"), Content = L.T("set.remove"), Padding = new Thickness(10, 4, 10, 4) };
            remove.Click += (_, _) => { _trusted.Remove(t); ShowTrusted(); };
            DockPanel.SetDock(remove, Dock.Right);
            row.Children.Add(remove);
            row.Children.Add(new TextBlock { Text = t.Replace("|", " · "), FontSize = 13, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis });
            TrustedList.Children.Add(row);
        }
    }

    // ------------------------------------------------------------ the card

    /// <summary>A row of the card or model list.</summary>
    sealed record Item(string Key, string Label, string Vendor = "");

    void ShowCard(JsonObject? state)
    {
        var card = (string?)state?["card"] ?? "";
        var manual = (string?)state?["manualCard"] ?? "";
        var found = card != "";
        CardStatus.Text = found ? (manual != "" ? L.F("set.card.manual", card) : card) : L.T("set.card.none");
        CardBadgeText.Text = found ? L.T("set.card.detectedBadge") : L.T("set.card.unrecognized");
        CardBadge.SetResourceReference(Border.BackgroundProperty, found ? "SuccessBg" : "WarnBg");
        CardBadgeText.SetResourceReference(TextBlock.ForegroundProperty, found ? "Success" : "Warn");
        // The manual choice is for a card nekodrop does not know; shown when none was found or one was chosen by hand.
        CardManual.Visibility = !found || manual != "" ? Visibility.Visible : Visibility.Collapsed;
    }

    /// <summary>The service's card list and models (the "cards" event); a manual choice's answer ("card-manual").</summary>
    void OnCardsReply(JsonObject o) => Dispatcher.BeginInvoke(() =>
    {
        var ev = (string?)o["event"];
        if (ev == "card-manual")
        {
            var error = (string?)o["error"] ?? "";
            CardError.Text = error == "" ? L.T("set.card.applied") : L.T("set.card.mismatch");
            return;
        }
        if (ev != "cards") return;
        var manualHw = (string?)A.Service.Last?["manualCard"] ?? "";
        var manualModel = (string?)A.Service.Last?["manualModel"] ?? "";
        CardBox.Items.Clear();
        foreach (var c in o["candidates"]?.AsArray() ?? [])
        {
            var hw = (string?)c?["hw"] ?? "";
            var name = (string?)c?["name"] ?? "";
            var tag = (bool?)c?["recognized"] == true ? L.T("set.card.recognized") : L.T("set.card.unrecognized");
            CardBox.Items.Add(new Item(hw, $"{(name == "" ? hw : name)} ({hw.Replace("PCI\\", "")}) · {tag}"));
        }
        ModelBox.Items.Clear();
        foreach (var m in o["models"]?.AsArray() ?? [])
            ModelBox.Items.Add(new Item((string?)m?["key"] ?? "", (string?)m?["name"] ?? "", (string?)m?["vendor"] ?? ""));
        CardBox.SelectedItem = CardBox.Items.Cast<Item>().FirstOrDefault(i => i.Key == manualHw) ??
                               CardBox.Items.Cast<Item>().FirstOrDefault();
        ModelBox.SelectedItem = ModelBox.Items.Cast<Item>().FirstOrDefault(i => i.Key == manualModel);
        if (CardBox.Items.Count == 0) CardError.Text = L.T("set.card.nolist");
    });

    void CardApply_Click(object sender, RoutedEventArgs e)
    {
        if (CardBox.SelectedItem is not Item card || ModelBox.SelectedItem is not Item model)
        {
            CardError.Text = L.T("set.card.pick");
            return;
        }
        CardError.Text = "";
        A.Service.SetManualCard(card.Key, model.Key);
    }

    void CardAuto_Click(object sender, RoutedEventArgs e)
    {
        CardError.Text = "";
        A.Service.SetManualCard("", "");
    }

    void Report_Click(object sender, RoutedEventArgs e) => App.RunReport();

    // ------------------------------------------------------------- updates

    void Status(string text, bool releases = false, double? progress = null)
    {
        UpdateBox.Visibility = Visibility.Visible;
        UpdateStatus.Text = text;
        OpenReleasesButton.Visibility = releases ? Visibility.Visible : Visibility.Collapsed;
        UpdateBox.SetResourceReference(Border.BackgroundProperty, releases ? "WarnBg" : "AccentSubtle");
        UpdateStatus.SetResourceReference(TextBlock.ForegroundProperty, releases ? "Warn" : "Text");
        UpdateBarBox.Visibility = progress is null ? Visibility.Collapsed : Visibility.Visible;
        UpdateBar.Progress = progress ?? 0;
    }

    static string FormatSpeed(long bytesPerSecond)
    {
        if (bytesPerSecond >= 1024 * 1024)
            return $"{bytesPerSecond / (1024.0 * 1024.0):0.0} MB/s";
        return $"{bytesPerSecond / 1024.0:0.0} KB/s";
    }

    async void CheckNow_Click(object sender, RoutedEventArgs e)
    {
        CheckNowButton.IsEnabled = false;
        Status(L.T("update.checking"));
        try
        {
            A.Settings.PreviewUpdates = PreviewUpdatesBox.IsChecked == true;
            A.Settings.DeleteInstallerAfterInstall = DeleteInstallerBox.IsChecked == true;
            A.Settings.UpdateLaunch = UpdateTray.IsChecked == true ? "background" : "window";
            var res = await A.CheckForUpdateDetailed(true);
            switch (res.Status)
            {
                case Updater.CheckStatus.UpToDate:
                    Status(L.T("update.none"));
                    return;
                case Updater.CheckStatus.RateLimited:
                    _releasesUrl = res.PageUrl ?? Updater.ReleasesPage;
                    Status(res.NewerTag is not null ? L.F("update.rateLimitedFound", res.NewerTag) : L.T("update.rateLimited"), releases: true);
                    return;
                case Updater.CheckStatus.Failed:
                    _releasesUrl = res.PageUrl ?? Updater.ReleasesPage;
                    Status(res.NewerTag is not null
                        ? L.F("update.checkFailedFound", res.NewerTag)
                        : L.T("update.checkFailed") + (string.IsNullOrEmpty(res.Detail) ? "" : ": " + res.Detail),
                        releases: true);
                    return;
            }
            var found = res.Release;
            if (found is null) { Status(L.T("update.none")); return; }
            var text = L.F("update.found", found.Version.ToString());
            Status(text, progress: 0);
            var progress = new Progress<Updater.DownloadProgress>(p =>
                Status($"{text} {p.Percent}% · {FormatSpeed(p.BytesPerSecond)}", progress: p.Percent / 100.0));
            var why = await A.InstallUpdate(progress);
            if (why != "")
            {
                _releasesUrl = string.IsNullOrWhiteSpace(found.Page) ? Updater.ReleasesPage : found.Page;
                Status(L.T("update.failed") + ": " + why, releases: true);
            }
        }
        finally { CheckNowButton.IsEnabled = true; }
    }

    void OpenReleases_Click(object sender, RoutedEventArgs e)
    {
        try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(_releasesUrl) { UseShellExecute = true }); }
        catch (Exception) { }
    }

    // ---------------------------------------------------------------- save

    void Browse_Click(object sender, RoutedEventArgs e)
    {
        var dlg = new Microsoft.Win32.OpenFolderDialog { Title = L.T("pick.folder"), InitialDirectory = _customFolder ?? ReceiveFolders.Default };
        if (Native.ShowDialog(this, dlg, dlg.Title) != true) return;
        _customFolder = dlg.FolderName;
        FolderText.Text = _customFolder;
    }

    async void Save_Click(object sender, RoutedEventArgs e)
    {
        var s = A.Settings;
        var name = NameBox.Text.Trim();
        s.SetDeviceName(name, Environment.MachineName);
        s.CustomSaveFolder = _customFolder;
        s.AutoAcceptMode = AutoAcceptEveryone.IsChecked == true ? "everyone" : AutoAcceptContacts.IsChecked == true ? "contacts" : "off";
        s.Ask = s.AutoAcceptMode != "everyone";
        var mediaFormat = MediaOriginal.IsChecked == true ? "original" : "compatible";
        var mediaChanged = mediaFormat != s.MediaFormat;
        s.MediaFormat = mediaFormat;
        s.AutoConvertHeic = AutoConvertHeicBox.IsChecked == true;
        s.AutoCopyReceivedText = AutoCopyTextBox.IsChecked == true;
        s.SortFolderLanguage = (SortLanguageBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "auto";
        s.SortReceivedFiles = SortReceivedFilesBox.IsChecked == true;
        s.PreserveTimestamps = PreserveTimestampsBox.IsChecked == true;
        s.StartWithWindows = StartupBox.IsChecked == true;
        var appleIdOn = AppleIdOnBox.IsChecked == true;
        var receive = appleIdOn && ReceiveContacts.IsChecked == true && AppleIdentity.Present ? "contacts" : "everyone";
        var receiveChanged = receive != s.Receive || appleIdOn != s.AppleIdOn;
        s.AppleIdOn = appleIdOn;
        s.Receive = receive;
        s.AppleIdClientInfo = AppleIdSession.CleanHeader(AppleIdClientInfoBox.Text) ?? "";
        s.AppleIdUserAgent = AppleIdSession.CleanHeader(AppleIdUserAgentBox.Text) ?? "";
        s.MtaOn = MtaOnBox.IsChecked == true;
        s.LocalSendOn = LocalSendOnBox.IsChecked == true;
        s.QuickShareOn = QuickShareOnBox.IsChecked == true;
        s.HuaweiShareOn = HuaweiShareOnBox.IsChecked == true;
        s.XiaomiShareOn = XiaomiShareOnBox.IsChecked == true;
        s.XiaomiMode = XiaomiModeEveryone.IsChecked == true ? "everyone" : "account";
        s.RelayOn = MtaRelayBox.IsChecked == true;
        s.RelayRules = Relay.Save(_relayRules);
        s.MtaRelayKeepLocal = MtaRelayKeepLocalBox.IsChecked == true;
        var hotkeyChanged = (HotkeyBox.IsChecked == true) != s.Hotkey || _hotkeyKeys != s.HotkeyKeys;
        s.Hotkey = HotkeyBox.IsChecked == true;
        s.HotkeyKeys = _hotkeyKeys;
        s.ShowTransferSpeed = ShowSpeedBox.IsChecked == true;
        var finderChanged = (FinderLookBox.IsChecked == true) != s.FinderLook;
        s.FinderLook = FinderLookBox.IsChecked == true;
        var dragFloatChanged = (DragFloatBox.IsChecked == true) != s.DragFloatWindow;
        s.DragFloatWindow = DragFloatBox.IsChecked == true;
        var dragDockChanged = false;
        if (_dockEdited)
        {
            var dragDock = DockLeft.IsChecked == true ? "left"
                : DockTop.IsChecked == true ? "top"
                : DockBottom.IsChecked == true ? "bottom"
                : "right";
            dragDockChanged = !string.Equals(dragDock, s.DragFloatDock, StringComparison.Ordinal)
                || s.DragFloatX >= 0 || s.DragFloatY >= 0 || s.DragFloatAnchor >= 0;
            if (dragDockChanged)
            {
                s.DragFloatDock = dragDock;
                s.DragFloatAnchor = -1;
                s.DragFloatX = -1;
                s.DragFloatY = -1;
            }
            _dockEdited = false;
        }
        s.CheckUpdates = CheckUpdatesBox.IsChecked == true;
        s.PreviewUpdates = PreviewUpdatesBox.IsChecked == true;
        s.UpdateSource = (UpdateSourceBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "auto";
        s.DeleteInstallerAfterInstall = DeleteInstallerBox.IsChecked == true;
        s.UpdateLaunch = UpdateTray.IsChecked == true ? "background" : "window";
        var language = (LanguageBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "auto";
        var languageChanged = language != s.Language;
        s.Language = language;
        s.DefaultDevices = DefaultDevices.Save(_defaultTargets);
        s.AlwaysAccept = [.. _trusted];
        var hubIcon = HubDesktop.IsChecked == true ? "desktop" : HubLaptop.IsChecked == true ? "laptop" : "auto";
        var hubChanged = hubIcon != s.HubIcon;
        s.HubIcon = hubIcon;
        // "auto" stays until the choice differs from what it gives on this Windows.
        var trayMono = TrayMono.IsChecked == true;
        var trayChanged = trayMono != TrayGlyph.Chosen(s.TrayIcon);
        if (trayChanged) s.TrayIcon = trayMono ? "mono" : "colour";
        var accent = ChosenAccent();
        var accentChanged = accent != s.Accent;
        s.Accent = accent;
        var saved = await s.SaveAsync();
        if (trayChanged) A.RefreshTrayIcon();
        try { Shell.Register(s.StartWithWindows); } catch (Exception) { }
        // The radar's centre icon is drawn when the window opens: redraw it now (#205).
        if (hubChanged)
            foreach (var main in System.Windows.Application.Current.Windows.OfType<MainWindow>()) main.RefreshThemeVisuals();
        A.Engine.Apply(s);
        A.ApplyMta();
        if (_modeEdited)
        {
            _modeEdited = false;
            var mode = ModeConcurrent.IsChecked == true ? "concurrent" : ModeOnDemand.IsChecked == true ? "ondemand" : "off";
            if (mode != (A.QuickModes.Requested ?? (string?)A.Service.Last?["mode"])) A.QuickModes.Select(mode);
        }
        var fastUnlock = FastUnlockBox.IsChecked == true;
        if (fastUnlock != ((bool?)A.Service.Last?["fastUnlock"] ?? false)) A.Service.SetFastUnlock(fastUnlock);
        var coexPlan = CoexPlanBox.IsChecked == true;
        if (coexPlan != ((bool?)A.Service.Last?["coexPlan"] ?? false)) A.Service.SetCoexPlan(coexPlan);
        var pinChannel = PinChannelBox.SelectedItem is ComboBoxItem { Tag: string pinTag } && int.TryParse(pinTag, out var pinValue)
            ? pinValue : 0;
        if (pinChannel != ((int?)A.Service.Last?["pinChannel"] ?? 0)) A.Service.SetPinChannel(pinChannel);
        var highThroughput = HighThroughputBox.IsChecked == true;
        if (highThroughput != ((bool?)A.Service.Last?["highThroughput"] ?? false)) A.Service.SetHighThroughput(highThroughput);
        var dataPlaneAccel = DataPlaneAccelBox.IsChecked == true;
        if (dataPlaneAccel != ((bool?)A.Service.Last?["dataPlaneAccel"] ?? false)) A.Service.SetDataPlaneAccel(dataPlaneAccel);
        var keepMac = KeepMacBox.IsChecked == true;
        if (keepMac != ((bool?)A.Service.Last?["keepWindowsMac"] ?? true)) A.Service.SetKeepWindowsMac(keepMac);
        var quickRelease = QuickReleaseBox.IsChecked == true;
        if (quickRelease != ((bool?)A.Service.Last?["quickReleaseOnDemand"] ?? false)) A.Service.SetQuickReleaseOnDemand(quickRelease);
        var idleSec = Idle15.IsChecked == true ? 15 : Idle30.IsChecked == true ? 30 : Idle60.IsChecked == true ? 60 : 90;
        if (idleSec != ((int?)A.Service.Last?["idleSeconds"] ?? 90)) A.Service.SetIdleSeconds(idleSec);
        var stationWifi6 = StationWifi6Box.IsChecked == true;
        if (stationWifi6 != ((bool?)A.Service.Last?["stationWifi6"] ?? false)) A.Service.SetStationWifi6(stationWifi6);
        A.Window?.FolderChanged();
        var hotkeyTaken = hotkeyChanged && !A.ApplyHotkey();
        A.ReloadDefaultTargets();
        if (finderChanged) A.ApplyFinderLook();
        if (dragFloatChanged) A.ApplyDragFloat();
        else if (dragDockChanged) A.RepositionDragFloat();
        if (receiveChanged || mediaChanged) A.RestartEngine();
        A.Window?.ShowMark();
        if (accentChanged) A.ApplyTheme();
        if (languageChanged) { A.ApplyLanguage(); Close(); return; }
        SavedText.Text = !saved ? "✕ " + L.T("store.failed")
            : hotkeyTaken ? L.F("set.hotkeyTaken", Hotkey.Show(_hotkeyKeys)) : "✓ " + L.T("set.saved");
        await Task.Delay(2000);
        SavedText.Text = "";
    }

    void Cancel_Click(object sender, RoutedEventArgs e) => Close();

    // ------------------------------------------------ Apple ID, Contacts Only

    /// <summary>Who can send, as saved (also when the AirDrop mark changed it while this window is open).</summary>
    public void ShowReceive()
    {
        (A.Settings.Receive == "contacts" && AppleIdentity.Present ? ReceiveContacts : ReceiveEveryone).IsChecked = true;
    }

    /// <summary>The page below the experimental switch works only while it is on.</summary>
    void AppleIdOn_Changed(object sender, RoutedEventArgs e)
    {
        if (AppleIdBody is null) return; // still loading
        AppleIdBody.IsEnabled = AppleIdOnBox.IsChecked == true;
        AppleIdBody.Opacity = AppleIdBody.IsEnabled ? 1 : 0.5;
    }

    /// <summary>What identity there is, and which buttons make sense with it.</summary>
    internal void ShowIdentity()
    {
        var present = AppleIdentity.Present;
        var source = AppleIdentity.Source;
        ReceiveContacts.IsEnabled = present;
        if (!present) ReceiveEveryone.IsChecked = true;
        SignInButton.IsEnabled = AppleIdSession.CanSignIn;
        SignInButton.ToolTip = AppleIdSession.CanSignIn ? null : L.T("aid.noTool");
        ExportAppleIdLogButton.Visibility = AppleIdSession.HasLog ? Visibility.Visible : Visibility.Collapsed;
        SignOutButton.Visibility = present || AppleIdSession.HasLocalState ? Visibility.Visible : Visibility.Collapsed;
        /* Importing contacts works whatever the identity came from (ImportContacts only
         * turns the vcf into hashes), so hiding the button for an Apple ID identity only
         * took the entry away: an Apple ID login has no contact list otherwise. */
        ContactsButton.Visibility = present ? Visibility.Visible : Visibility.Collapsed;
        if (!present) { IdentityText.Text = L.T(source == "appleid" ? "aid.pending" : "aid.none"); return; }
        var until = AppleIdentity.CertificateUntil is { } d ? d.ToString("yyyy-MM-dd") : "?";
        var who = source == "appleid" ? L.F("aid.signedIn", AppleIdentity.Account) : L.T("aid.fromMac");
        IdentityText.Text = who + " · " + L.F("aid.until", until) + " · " + L.F("aid.contactCount", AppleIdentity.ContactCount);
    }

    void IdentityChanged()
    {
        ShowIdentity();
        A.RestartEngine();
    }

    void SignIn_Click(object sender, RoutedEventArgs e)
    {
        var w = new AppleIdWindow { Owner = this };
        if (w.ShowDialog() != true)
        {
            ShowIdentity();
            return;
        }
        if (w.Pending)
        {
            ShowIdentity();
            SavedText.Text = "";
            if (AppleIdentity.Present) IdentityText.Text = L.T("aid.pending") + "\n" + IdentityText.Text;
            A.RetryPendingAppleId();
            return;
        }
        IdentityChanged();
        SavedText.Text = "✓ " + L.T("aid.done");
    }

    void ExportAppleIdLog_Click(object sender, RoutedEventArgs e)
    {
        if (!AppleIdSession.HasLog) { MessageBox.Show(this, L.T("aid.noLog"), "nekodrop", MessageBoxButton.OK, MessageBoxImage.Information); return; }
        var stamp = DateTime.Now.ToString("yyyyMMdd-HHmm");
        var dlg = new Microsoft.Win32.SaveFileDialog
        {
            Title = L.T("aid.exportLog"),
            Filter = "Log (*.txt)|*.txt",
            FileName = $"nekodrop-appleid-log-{stamp}.txt",
            InitialDirectory = Environment.GetFolderPath(Environment.SpecialFolder.Desktop),
        };
        if (Native.ShowDialog(this, dlg, dlg.Title) != true) return;
        try
        {
            AppleIdSession.ExportLog(dlg.FileName);
            SavedText.Text = "✓ " + L.F("aid.logExported", System.IO.Path.GetFileName(dlg.FileName));
            try { System.Diagnostics.Process.Start("explorer.exe", $"/select,\"{dlg.FileName}\""); } catch (Exception) { }
        }
        catch (Exception x) { MessageBox.Show(this, x.Message, "nekodrop", MessageBoxButton.OK, MessageBoxImage.Warning); }
    }

    void ImportMac_Click(object sender, RoutedEventArgs e)
    {
        var window = new MacImportWindow { Owner = this };
        if (window.ShowDialog() != true) return;
        IdentityChanged();
        SavedText.Text = "✓ " + L.T("aid.imported");
    }

    void ImportContacts_Click(object sender, RoutedEventArgs e)
    {
        var vcf = MacImportWindow.PickContacts(this);
        if (vcf is null) return;
        try
        {
            var people = ContactsVcf.Import(vcf);
            IdentityChanged();
            SavedText.Text = "✓ " + L.F("aid.contactsImported", people);
        }
        catch (Exception x) when (x is System.IO.IOException or UnauthorizedAccessException)
        {
            MessageBox.Show(this, L.T("aid.contactsImportFailed"), "nekodrop", MessageBoxButton.OK, MessageBoxImage.Warning);
        }
    }

    void SignOut_Click(object sender, RoutedEventArgs e)
    {
        if (MessageBox.Show(this, L.T("aid.signOutAsk"), "nekodrop", MessageBoxButton.OKCancel, MessageBoxImage.Question) != MessageBoxResult.OK) return;
        try { AppleIdSession.SignOut(); } catch (Exception x) { MessageBox.Show(this, x.Message, "nekodrop"); return; }
        if (A.Settings.Receive == "contacts") { A.Settings.Receive = "everyone"; A.Settings.Save(); }
        IdentityChanged();
    }

    // ---------------------------------------- OPPO Share (MTA v2) & Relay

    void MtaOn_Changed(object sender, RoutedEventArgs e)
    {
        if (MtaBody is null) return;
        MtaBody.Visibility = MtaOnBox.IsChecked == true && Modules.Has(Modules.Mta) ? Visibility.Visible : Visibility.Collapsed;
        MtaRelay_Changed(MtaRelayBox, e);
    }

    void MtaRelay_Changed(object sender, RoutedEventArgs e)
    {
        if (RelayBody is null) return;
        RelayBody.IsEnabled = MtaRelayBox.IsChecked == true;
        RelayBody.Opacity = RelayBody.IsEnabled ? 1 : 0.5;
        ShowRelayRules();
    }

    async void XiaomiPairing_Click(object sender, RoutedEventArgs e)
    {
        XiaomiShareOnBox.IsChecked = true;
        var name = NameBox.Text.Trim();
        var remote = A.Protocols.Get(XiaomiShareEngine.Protocol) as RustProtocol;
        try
        {
            if (remote is null || !await remote.PreviewPairingAsync(new Settings { CustomSaveFolder = _customFolder }.SaveFolder))
                throw new System.IO.IOException("Rust Xiaomi receiver unavailable");
            A.Xiaomi.UseName(name.Length > 0 ? name : Environment.MachineName);
            A.Model.XiaomiOn = true;
            for (int i = 0; i < 100 && A.Xiaomi.Pairing is null; i++) await Task.Delay(50);
            if (A.Xiaomi.Pairing is null) throw new System.IO.IOException("Xiaomi listener not ready");
            new XiaomiShareWindow(A.Xiaomi) { Owner = this }.ShowDialog();
        }
        catch (System.IO.IOException ex)
        {
            App.EngineLog($"xiaomi: pairing unavailable: {ex.Message}");
            XiaomiShareOnBox.IsChecked = A.Settings.XiaomiShareOn;
            WarningWindow.Show(this, L.T("mx.pairTitle"), L.T("mx.err.noLan"), L.T("mx.err.noLanBody"));
        }
        finally
        {
            remote?.EndPairingPreview();
            A.ApplyMta();
        }
    }

    void XiaomiMode_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded) return;
        ShowXiaomiLyraStatus();
    }

    void ShowXiaomiLyraStatus()
    {
        var available = XiaomiLyraAccountManager.TryLoad() is not null;
        var everyone = XiaomiModeEveryone.IsChecked == true;
        XiaomiModeDescription.Text = L.T(everyone ? "mx.mode.everyoneHint" : "mx.onHint");
        XiaomiSystemSendHint.Text = everyone ? "" : L.T(available ? "mx.lyra.ready" : "mx.lyra.loginHint");
        XiaomiSystemSendHint.SetResourceReference(TextBlock.ForegroundProperty,
            everyone || available ? "Text2" : "Warn");
        XiaomiAccountStatus.Text = L.T(available ? "acct.xiaomiIn" : "acct.xiaomiOut");
    }

    void XiaomiAccount_Click(object sender, RoutedEventArgs e)
    {
        var login = new XiaomiLyraLoginWindow { Owner = this };
        login.ShowDialog();
        SyncXiaomiFromSettings();
        if (PagePlugins.Visibility == Visibility.Visible) BuildStore();
    }

    internal void SyncXiaomiFromSettings()
    {
        // Successful account login enables Xiaomi Share in Settings. This
        // window may have been opened before that happened, so refresh the
        // checkbox and account status before a later Save writes stale data.
        // Keep the mode radio as the user left it: an unsaved selection must
        // not be overwritten by a login that does not change the mode.
        XiaomiShareOnBox.IsChecked = A.Settings.XiaomiShareOn;
        ShowXiaomiLyraStatus();
    }

    async void XiaomiLyraSend_Click(object sender, RoutedEventArgs e)
    {
        var dlg = new Microsoft.Win32.OpenFileDialog
        {
            Title = L.T("mx.lyra.send"),
            Multiselect = true,
            CheckFileExists = true,
        };
        if (Native.ShowDialog(this, dlg, dlg.Title) != true) return;

        // The worker changes mode only after Save; match the saved setting
        // rather than a radio selection that has not been applied yet.
        if (A.Settings.XiaomiMode != "everyone")
        {
            var account = XiaomiLyraAccountManager.TryLoad();
            if (account is null)
            {
                var login = new XiaomiLyraLoginWindow { Owner = this };
                if (login.ShowDialog() != true || login.Account is null) return;
            }
        }

        XiaomiSystemSendButton.IsEnabled = false;
        Device? phone = null;
        try
        {
            XiaomiSystemSendHint.Text = L.T("mx.lyra.discovering");
            XiaomiSystemSendHint.SetResourceReference(TextBlock.ForegroundProperty, "Text2");
            for (int i = 0; i < 40 && phone is null; i++)
            {
                phone = A.Model.Devices.FirstOrDefault(d => !d.Stale && XiaomiLyraShareEngine.IsPeer(d.Id));
                if (phone is null) await Task.Delay(100);
            }
            if (phone is null)
            {
                XiaomiSystemSendHint.Text = L.T("mx.lyra.notFound");
                XiaomiSystemSendHint.SetResourceReference(TextBlock.ForegroundProperty, "Warn");
                return;
            }

            XiaomiSystemSendHint.Text = L.F("mx.lyra.connecting", phone.Name);
            // Use the same daemon, transfer history and progress UI as drag-and-drop.
            if (!A.SendFilesTo([phone], dlg.FileNames))
                XiaomiSystemSendHint.Text = L.T("mx.lyra.notFound");
            ShowXiaomiLyraStatus();
        }
        catch (Exception error)
        {
            if (phone is not null) A.RecordOutgoing(dlg.FileNames, phone.Name, "failed", error.Message);
            XiaomiSystemSendHint.Text = L.F("mx.lyra.failed", error.Message);
            XiaomiSystemSendHint.SetResourceReference(TextBlock.ForegroundProperty, "Error");
            App.EngineLog("xiaomi lyra send: " + error.GetType().Name + ": " + error.Message);
        }
        finally
        {
            XiaomiSystemSendButton.IsEnabled = true;
        }
    }

    sealed class DefaultChoice(DefaultTarget target)
    {
        public DefaultTarget Target { get; } = target;
        public override string ToString() => Target.Label;
    }

    void OnDevicesListChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        FillRelayChoices();
        FillDefaultChoices();
    }

    void OnExternalDefaultTargetsChanged()
    {
        _defaultTargets = DefaultDevices.Load(A.Settings.DefaultDevices);
        FillDefaultChoices();
        ShowDefaultDevices();
    }

    Settings PreviewDefaultSettings() => new()
    {
        MtaOn = MtaOnBox.IsChecked == true,
        LocalSendOn = LocalSendOnBox.IsChecked == true,
        QuickShareOn = QuickShareOnBox.IsChecked == true,
        HuaweiShareOn = HuaweiShareOnBox.IsChecked == true,
        XiaomiShareOn = XiaomiShareOnBox.IsChecked == true,
        XiaomiMode = XiaomiModeEveryone.IsChecked == true ? "everyone" : "account",
        Discoverable = A.Settings.Discoverable,
    };

    void FillDefaultChoices()
    {
        if (DefaultAddBox is null || DefaultAddBtn is null) return;
        var keep = (DefaultAddBox.SelectedItem as DefaultChoice)?.Target;
        var candidates = new List<DefaultChoice>();
        foreach (var d in A.Model.Devices.Where(d => !d.ForAsk).ToList())
        {
            var t = DefaultTarget.FromDevice(d);
            if (t.Key.Length == 0 || _defaultTargets.Any(x => x.Same(t)) || candidates.Any(c => c.Target.Same(t)))
                continue;
            candidates.Add(new DefaultChoice(t));
        }
        DefaultAddBox.ItemsSource = candidates;
        if (candidates.Count > 0)
        {
            DefaultAddBox.IsEnabled = true;
            DefaultAddBtn.IsEnabled = true;
            DefaultAddBox.SelectedItem = keep is null ? candidates[0] : (candidates.FirstOrDefault(c => c.Target.Same(keep)) ?? candidates[0]);
        }
        else
        {
            DefaultAddBox.ItemsSource = new[] { L.T("def.noNearby") };
            DefaultAddBox.SelectedIndex = 0;
            DefaultAddBox.IsEnabled = false;
            DefaultAddBtn.IsEnabled = false;
        }
    }

    void ShowDefaultDevices()
    {
        if (DefaultDevicesPanel is null || DefaultClearBtn is null) return;
        DefaultDevicesPanel.Children.Clear();
        DefaultClearBtn.Visibility = _defaultTargets.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        var preview = PreviewDefaultSettings();
        foreach (var target in _defaultTargets.ToList())
        {
            var card = new Border
            {
                Style = (Style)FindResource("WinCard"),
                Padding = new Thickness(10, 8, 8, 8),
                Margin = new Thickness(0, 0, 0, 6),
            };
            var row = new DockPanel();
            var remove = new Button
            {
                Content = L.T("def.remove"),
                Style = (Style)FindResource("QuietButton"),
                Padding = new Thickness(8, 3, 8, 3),
                FontSize = 11,
                VerticalAlignment = VerticalAlignment.Center,
            };
            remove.Click += (_, _) =>
            {
                DefaultDevices.Remove(_defaultTargets, target);
                FillDefaultChoices();
                ShowDefaultDevices();
            };
            DockPanel.SetDock(remove, Dock.Right);
            row.Children.Add(remove);

            var star = new TextBlock
            {
                Text = "\uE735",
                FontFamily = (FontFamily)FindResource("IconFont"),
                FontSize = 12,
                Foreground = (Brush)FindResource("Accent"),
                VerticalAlignment = VerticalAlignment.Center,
                Margin = new Thickness(0, 0, 8, 0),
            };
            DockPanel.SetDock(star, Dock.Left);
            row.Children.Add(star);

            var info = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            info.Children.Add(new TextBlock
            {
                Text = target.Label,
                FontSize = 12.5,
                FontWeight = FontWeights.Medium,
                TextTrimming = TextTrimming.CharacterEllipsis,
            });
            var blocked = DefaultDevices.ProtocolBlockedReason(target, preview);
            if (blocked.Length > 0)
            {
                info.Children.Add(new TextBlock
                {
                    Text = blocked,
                    Style = (Style)FindResource("Dim11"),
                    Foreground = (Brush)FindResource("Warn"),
                    TextWrapping = TextWrapping.Wrap,
                    Margin = new Thickness(0, 2, 0, 0),
                });
            }
            row.Children.Add(info);
            card.Child = row;
            DefaultDevicesPanel.Children.Add(card);
        }
        if (_defaultTargets.Count == 0)
        {
            DefaultDevicesPanel.Children.Add(new TextBlock
            {
                Text = L.T("def.empty"),
                Style = (Style)FindResource("Dim11"),
                TextWrapping = TextWrapping.Wrap,
            });
        }
    }

    void DefaultAdd_Click(object sender, RoutedEventArgs e)
    {
        if (DefaultAddBox.SelectedItem is not DefaultChoice choice) return;
        DefaultDevices.Add(_defaultTargets, choice.Target);
        FillDefaultChoices();
        ShowDefaultDevices();
    }

    void DefaultClear_Click(object sender, RoutedEventArgs e)
    {
        _defaultTargets.Clear();
        FillDefaultChoices();
        ShowDefaultDevices();
    }

    /* A protocol switch changed: rules may start or stop working. */
    void RelayInputs_Changed(object sender, RoutedEventArgs e)
    {
        ShowRelayRules();
        ShowDefaultDevices();
    }

    List<RelayRule> _relayRules = [];

    /// <summary>A device in the "from" / "to" pickers.</summary>
    sealed class RelayChoice(RelayEnd end)
    {
        public RelayEnd End { get; } = end;
        public override string ToString() => End.Label;
    }

    /// <summary>The settings a rule is checked against: the switches as they are on this page now.</summary>
    Settings PreviewSettings() => new()
    {
        MtaOn = MtaOnBox.IsChecked == true,
        LocalSendOn = LocalSendOnBox.IsChecked == true,
        XiaomiShareOn = XiaomiShareOnBox.IsChecked == true,
        XiaomiMode = XiaomiModeEveryone.IsChecked == true ? "everyone" : "account",
        Discoverable = A.Settings.Discoverable,
    };

    /// <summary>The pickers list the devices in the rules and every relay-capable device now on the radar.</summary>
    void FillRelayChoices()
    {
        var ends = new List<RelayEnd>();
        void Add(RelayEnd e)
        {
            if (!ends.Any(x => x.Same(e))) ends.Add(e);
        }
        foreach (var r in _relayRules) { Add(r.From); Add(r.To); }
        foreach (var d in A.Model.Devices.Where(d => !d.ForAsk && RelayEnd.Supports(d.Protocol)).ToList()) Add(RelayEnd.FromDevice(d));
        foreach (var box in new[] { RelayFromBox, RelayToBox })
        {
            var keep = (box.SelectedItem as RelayChoice)?.End;
            var items = ends.Select(e => new RelayChoice(e)).ToList();
            box.ItemsSource = items;
            box.SelectedItem = keep is null ? null : items.FirstOrDefault(i => i.End.Same(keep));
        }
    }

    void ShowRelayRules()
    {
        if (RelayRuleList is null) return;
        var settings = PreviewSettings();
        RelayRuleList.Children.Clear();
        foreach (var rule in _relayRules.ToList())
        {
            var row = new DockPanel { Margin = new Thickness(0, 0, 0, 6) };
            var remove = new Button { Content = "✕", Style = (Style)FindResource("QuietButton"), ToolTip = L.T("relay.remove"), Padding = new Thickness(8, 2, 8, 2) };
            remove.Click += (_, _) => { _relayRules.Remove(rule); RelayStatus.Text = ""; ShowRelayRules(); };
            DockPanel.SetDock(remove, Dock.Right);
            row.Children.Add(remove);
            var text = new StackPanel();
            text.Children.Add(new TextBlock { Text = $"{rule.From.Label}  →  {rule.To.Label}", FontSize = 13, TextTrimming = TextTrimming.CharacterEllipsis });
            var why = Relay.Blocker(rule, settings);
            if (why.Length > 0)
                text.Children.Add(new TextBlock { Text = "⚠ " + why, Style = (Style)FindResource("Sub12"), Foreground = (Brush)FindResource("Warn") });
            row.Children.Add(text);
            RelayRuleList.Children.Add(row);
        }
        if (_relayRules.Count == 0)
            RelayRuleList.Children.Add(new TextBlock { Text = L.T("relay.noRules"), Style = (Style)FindResource("Sub12") });
        RenderRelayFlow();
    }

    void RelayFlow_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        if (e.WidthChanged) RenderRelayFlow();
    }

    /// <summary>Refreshes theme-dependent dynamic visuals (titlebar chrome, swatches, relay flow canvas, card badge) after live theme switch.</summary>
    public void RefreshThemeVisuals()
    {
        SyncTitleBarChrome();
        BuildAccents(ChosenAccent());
        RenderRelayFlow();
        ShowCard(A.Service.Last);
    }

    /// <summary>
    /// The rules as a picture: each source on the left, this PC in the middle,
    /// each destination on the right, with an arrow for every rule; a rule
    /// that cannot work now is drawn dashed and grey.
    /// </summary>
    void RenderRelayFlow()
    {
        if (RelayFlow is null) return;
        var canvas = RelayFlow;
        canvas.Children.Clear();
        var width = canvas.ActualWidth;
        if (width < 200) return;
        var framed = Theme.Current.FramedCards;
        var accent = (Brush)FindResource("Accent");
        var dim = (Brush)FindResource("TextSecondary");
        var border = (Brush)FindResource(framed ? "Frame" : "Border");
        var card = (Brush)FindResource(framed ? "DialogSurface" : "Card");
        var line = (Thickness)FindResource("SkinLine");
        var settings = PreviewSettings();
        /* One colour per destination: its box and every arrow into it, so a rule can be followed through the PC. */
        Brush[] palette =
        [
            (Brush)FindResource("RelayColor1"),
            (Brush)FindResource("RelayColor2"),
            (Brush)FindResource("RelayColor3"),
            (Brush)FindResource("RelayColor4"),
        ];

        var sources = new List<RelayEnd>();
        var targets = new List<RelayEnd>();
        foreach (var r in _relayRules)
        {
            if (!sources.Any(x => x.Same(r.From))) sources.Add(r.From);
            if (!targets.Any(x => x.Same(r.To))) targets.Add(r.To);
        }
        const double boxH = 36, gap = 10, top = 18, pcW = 92;
        var rows = Math.Max(1, Math.Max(sources.Count, targets.Count));
        var height = top + rows * boxH + (rows - 1) * gap + 22;
        canvas.Height = height;
        var colW = Math.Min(170, (width - pcW - 2 * 36) / 2);
        var pcX = (width - pcW) / 2;
        var midY = top + (rows * boxH + (rows - 1) * gap) / 2;

        void Label(string text, double x, double y, double w, Brush brush, double size = 11, TextAlignment align = TextAlignment.Center)
        {
            var t = new TextBlock { Text = text, Width = w, TextAlignment = align, FontSize = size, Foreground = brush, TextTrimming = TextTrimming.CharacterEllipsis };
            Canvas.SetLeft(t, x);
            Canvas.SetTop(t, y);
            canvas.Children.Add(t);
        }
        if (_relayRules.Count == 0)
        {
            /* Nothing to draw yet: just the two lines, not an empty PC box under the text. */
            canvas.Height = 48;
            Label(L.T("relay.noRulesFlow"), 0, 6, width, dim, 13);
            Label(L.T("relay.others"), 0, 28, width, dim);
            return;
        }
        Label(L.T("relay.colFrom"), 0, 0, colW, dim);
        Label(L.T("relay.colPc"), pcX, 0, pcW, dim);
        Label(L.T("relay.colTo"), width - colW, 0, colW, dim);

        double RowY(int i, int count)
        {
            var block = count * boxH + (count - 1) * gap;
            return midY - block / 2 + i * (boxH + gap);
        }
        void Box(RelayEnd e, double x, double y, Brush? edge = null)
        {
            var b = new Border
            {
                Width = colW, Height = boxH, CornerRadius = new CornerRadius(7),
                BorderThickness = edge is null ? line : new Thickness(Math.Max(1.5, line.Left)),
                BorderBrush = edge ?? border, Background = card, Padding = new Thickness(8, 2, 8, 2),
            };
            var sp = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            sp.Children.Add(new TextBlock { Text = e.Name, FontSize = 12, FontWeight = framed ? FontWeights.SemiBold : FontWeights.Normal, TextTrimming = TextTrimming.CharacterEllipsis });
            sp.Children.Add(new TextBlock { Text = RelayEnd.ProtocolLabel(e.Protocol), FontSize = 10, Foreground = dim });
            b.Child = sp;
            Canvas.SetLeft(b, x);
            Canvas.SetTop(b, y);
            canvas.Children.Add(b);
        }
        void Arrow(Point a, Point b, bool working, Brush color)
        {
            var brush = working ? color : dim;
            var fig = new PathFigure { StartPoint = a };
            var dx = (b.X - a.X) / 2;
            fig.Segments.Add(new BezierSegment(new Point(a.X + dx, a.Y), new Point(b.X - dx, b.Y), new Point(b.X - 6, b.Y), true));
            var path = new System.Windows.Shapes.Path { Data = new PathGeometry([fig]), Stroke = brush, StrokeThickness = working ? 2 : 1.5 };
            if (!working) path.StrokeDashArray = [3, 3];
            canvas.Children.Add(path);
            var head = new System.Windows.Shapes.Polygon
            {
                Points = [new Point(b.X, b.Y), new Point(b.X - 7, b.Y - 4), new Point(b.X - 7, b.Y + 4)],
                Fill = brush,
            };
            canvas.Children.Add(head);
        }

        for (int i = 0; i < sources.Count; i++) Box(sources[i], 0, RowY(i, sources.Count));
        for (int i = 0; i < targets.Count; i++) Box(targets[i], width - colW, RowY(i, targets.Count), palette[i % palette.Length]);
        var pc = new Border
        {
            Width = pcW, Height = 44, CornerRadius = new CornerRadius(8),
            BorderThickness = framed ? (Thickness)FindResource("SkinCardBorder") : new Thickness(1),
            BorderBrush = (Brush)FindResource(framed ? "Frame" : "BorderStrong"), Background = card,
            Child = new TextBlock { Text = "nekodrop", FontSize = 12, FontWeight = framed ? FontWeights.SemiBold : FontWeights.Normal, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center },
        };
        Canvas.SetLeft(pc, pcX);
        Canvas.SetTop(pc, midY - 22);
        canvas.Children.Add(pc);

        foreach (var r in _relayRules)
        {
            var working = Relay.Blocker(r, settings) == "";
            var si = sources.FindIndex(x => x.Same(r.From));
            var ti = targets.FindIndex(x => x.Same(r.To));
            var sy = RowY(si, sources.Count) + boxH / 2;
            var ty = RowY(ti, targets.Count) + boxH / 2;
            var color = palette[ti % palette.Length];
            Arrow(new Point(colW, sy), new Point(pcX, midY + (sy - midY) * 0.25), working, color);
            Arrow(new Point(pcX + pcW, midY + (ty - midY) * 0.25), new Point(width - colW, ty), working, color);
        }
        Label(L.T("relay.others"), 0, height - 16, width, dim);
    }

    RelayRule? PickedRule()
    {
        var from = (RelayFromBox.SelectedItem as RelayChoice)?.End;
        var to = (RelayToBox.SelectedItem as RelayChoice)?.End;
        if (from is null || to is null) { RelayStatus.Text = L.T("relay.pickBoth"); return null; }
        return new RelayRule(from, to);
    }

    void AddRelayRule(RelayRule rule)
    {
        var replaced = Relay.Add(_relayRules, rule);
        RelayStatus.Text = replaced switch
        {
            null => L.T("relay.samePair"),
            true => L.F("relay.replaced", rule.From.Name, rule.To.Name),
            false => "",
        };
    }

    void RelayAdd_Click(object sender, RoutedEventArgs e)
    {
        if (PickedRule() is not { } rule) return;
        AddRelayRule(rule);
        ShowRelayRules();
    }

    void RelayAddBoth_Click(object sender, RoutedEventArgs e)
    {
        if (PickedRule() is not { } rule) return;
        if (rule.From.Same(rule.To)) { RelayStatus.Text = L.T("relay.samePair"); return; }
        var replacedA = Relay.Add(_relayRules, rule);
        var replacedB = Relay.Add(_relayRules, new RelayRule(rule.To, rule.From));
        RelayStatus.Text = replacedA == true || replacedB == true ? L.T("relay.replacedSome") : "";
        ShowRelayRules();
    }

    async void RelayScan_Click(object sender, RoutedEventArgs e)
    {
        RelayScanButton.IsEnabled = false;
        RelayStatus.Text = L.T("relay.scanning");
        A.LookOn(RelayEnd.AirDrop);
        if (MtaOnBox.IsChecked == true) A.LookOn(RelayEnd.Mta);
        if (LocalSendOnBox.IsChecked == true) A.LookOn(RelayEnd.LocalSend);
        await Task.Delay(8000);
        A.StopLookingLater();
        FillRelayChoices();
        RelayScanButton.IsEnabled = true;
        RelayStatus.Text = "";
    }

    async void MtaDiag_Click(object sender, RoutedEventArgs e)
    {
        MtaDiagButton.IsEnabled = false;
        MtaDiagStatus.Text = L.T("mta.diagScanning");
        try
        {
            var report = await MtaEngine.ScanDiagnosticsAsync(8);
            var stamp = DateTime.Now.ToString("yyyyMMdd-HHmm");
            var dlg = new Microsoft.Win32.SaveFileDialog
            {
                Title = L.T("mta.diagButton"),
                Filter = "Diagnostic Report (*.txt)|*.txt",
                FileName = $"nekodrop-mta-ble-diag-{stamp}.txt",
                InitialDirectory = Environment.GetFolderPath(Environment.SpecialFolder.Desktop),
            };
            if (Native.ShowDialog(this, dlg, dlg.Title) != true)
            {
                MtaDiagStatus.Text = "";
                return;
            }
            System.IO.File.WriteAllText(dlg.FileName, report, System.Text.Encoding.UTF8);
            MtaDiagStatus.Text = "✓ " + L.F("mta.diagSaved", System.IO.Path.GetFileName(dlg.FileName));
            SavedText.Text = MtaDiagStatus.Text;
            try { System.Diagnostics.Process.Start("explorer.exe", $"/select,\"{dlg.FileName}\""); } catch (Exception) { }
        }
        catch (Exception x)
        {
            MtaDiagStatus.Text = x.Message;
            MessageBox.Show(this, x.Message, "nekodrop", MessageBoxButton.OK, MessageBoxImage.Warning);
        }
        finally
        {
            MtaDiagButton.IsEnabled = true;
        }
    }

    // ------------------------------------------------- recording the shortcut

    string _hotkeyKeys = Hotkey.Default;
    bool _recording;

    void ShowHotkey() => HotkeyText.Text = _recording ? L.T("set.hotkeyPress") : Hotkey.Show(_hotkeyKeys);

    void HotkeyRecorder_Click(object sender, RoutedEventArgs e)
    {
        _recording = !_recording;
        ShowHotkey();
    }

    void HotkeyRecorder_KeyDown(object sender, System.Windows.Input.KeyEventArgs e)
    {
        if (!_recording) return;
        e.Handled = true;
        var key = e.Key == System.Windows.Input.Key.System ? e.SystemKey : e.Key;
        if (key == System.Windows.Input.Key.Escape) { _recording = false; ShowHotkey(); return; }
        // Keyboard.Modifiers leaves out Win; ask for it directly.
        var mods = System.Windows.Input.Keyboard.Modifiers;
        if (System.Windows.Input.Keyboard.IsKeyDown(System.Windows.Input.Key.LWin) || System.Windows.Input.Keyboard.IsKeyDown(System.Windows.Input.Key.RWin))
            mods |= System.Windows.Input.ModifierKeys.Windows;
        if (Hotkey.FromKeys(mods, key) is not { } combo) return; // only modifiers so far, or no modifier
        _hotkeyKeys = combo;
        _recording = false;
        ShowHotkey();
    }

    void HotkeyRecorder_LostFocus(object sender, System.Windows.Input.KeyboardFocusChangedEventArgs e)
    {
        if (!_recording) return;
        _recording = false;
        ShowHotkey();
    }

    void HotkeyReset_Click(object sender, RoutedEventArgs e)
    {
        _recording = false;
        _hotkeyKeys = Hotkey.Default;
        ShowHotkey();
    }
}
