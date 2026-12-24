// SPDX-License-Identifier: GPL-2.0-only
use super::*;
use crate::card_catalog::ChipKind;
#[derive(Default)]
struct Sim {
    ops: Vec<String>,
    lines: Vec<Output>,
    generation: u64,
    radio: bool,
    awdl: bool,
    proxy: bool,
    /// The next radio stop is unclean.
    dirty: bool,
    /// Device restarts until the Windows driver starts.
    code10: u32,
    // SetupAPI can succeed while the vendor driver reports Code 10.
    bind_succeeds_but_stopped: bool,
    busy: bool,
    current: Option<WlanNetwork>,
    access_denied: bool,
    silent: bool,
    tap_online: bool,
    no_gateway: bool,
    restore_fail: bool,
    fail_proxy: bool,
    no_tap: bool,
    tap_busy: bool,
    wrong_tap: bool,
    fail_firmware: bool,
    fail_radio: bool,
    fail_he80: bool,
    no_he80: bool,
    fail_backup: bool,
    #[cfg(test)]
    after_backup: Option<fn(&mut Sim)>,
    tap_id: Option<Uuid>,
    interface_id: Option<Uuid>,
    driver_problem: u32,
    no_auto_saved: bool,
    last_launch: Option<RadioLaunch>,
}
pub struct MockHardwareBackend {
    profile: AdapterProfile,
    sim: Mutex<Sim>,
}
impl MockHardwareBackend {
    pub fn new(chip: ChipKind) -> Self {
        Self::with_profile(
            builtin_profiles()
                .into_iter()
                .find(|p| p.chip == chip)
                .unwrap(),
        )
    }
    pub fn with_profile(profile: AdapterProfile) -> Self {
        Self {
            profile,
            sim: Default::default(),
        }
    }
    fn state(&self) -> std::sync::MutexGuard<'_, Sim> {
        self.sim.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn record(&self, name: &str) {
        self.state().ops.push(name.into())
    }
    pub fn line(&self, line: &str) {
        let mut m = self.state();
        let generation = m.generation;
        m.lines.push(Output {
            generation,
            radio: true,
            line: line.into(),
        })
    }
    fn ordered(&self, ops: &[&str]) {
        let m = self.state();
        let mut all = m.ops.iter();
        for op in ops {
            assert!(all.any(|x| x == op), "missing {op} in {:?}", m.ops)
        }
    }
}
impl HardwareBackend for MockHardwareBackend {
    fn bind_pending(&self, _: &CardInfo) -> bool {
        false
    }
    fn background(&self, job: Box<dyn FnOnce() + Send>) -> Option<std::thread::JoinHandle<()>> {
        job();
        None
    }
    fn repair_awdl_ipv6(&self) -> crate::awdl_ipv6::Ipv6 {
        self.record("repair-ipv6");
        crate::awdl_ipv6::Ipv6::Repaired
    }
    fn still_off_bus(&self, _: &CardInfo) -> bool {
        self.record("probe-off-bus");
        true
    }
    fn initialize(&self) -> Result<()> {
        self.record("initialize");
        Ok(())
    }
    fn known(&self) -> KnownNetworks {
        self.record("load");
        KnownNetworks::memory()
    }
    fn persist(&self, _: &ServiceConfig) {
        self.record("save")
    }
    fn find(&self, _: Option<&str>) -> Option<CardInfo> {
        self.record("find");
        let m = self.state();
        let proxy = m.proxy;
        let failed = !proxy && m.code10 > 0;
        Some(CardInfo {
            instance_id: "PCI\\mock".into(),
            hardware_id: self.profile.hardware_id(),
            profile: self.profile.clone(),
            service: if proxy {
                self.profile.proxy_service.clone()
            } else {
                "vendor".into()
            },
            inf_path: if proxy { "proxy.inf" } else { "vendor.inf" }.into(),
            provider: "vendor".into(),
            network_interface_id: Some(m.interface_id.unwrap_or_else(Uuid::nil)),
            problem: if failed { 10 } else { m.driver_problem },
            started: !failed,
        })
    }
    fn candidates(&self) -> Vec<CardCandidate> {
        self.record("candidates");
        vec![CardCandidate {
            hardware_id: self.profile.hardware_id(),
            name: "mock".into(),
            recognized: true,
        }]
    }
    fn manual(&self, _: &str, _: &str) {
        self.record("manual")
    }
    fn native(&self, c: &CardInfo) -> Native {
        self.record("current");
        if !c.profile.requires_fixed_station() {
            self.record("profiles");
        }
        self.record("radio-state");
        self.record("windows-mac");
        let m = self.state();
        Native {
            current_denied: m.access_denied,
            current: m.current.clone(),
            saved: vec![SavedProfile {
                ssid: "Home".into(),
                auto_connect: !m.no_auto_saved,
                passphrase: Some("password".into()),
                ..Default::default()
            }],
            mac: Some("123456789abc".into()),
            radio: Some(true),
        }
    }
    fn current_link(&self, _: &CardInfo) -> Option<WlanNetwork> {
        self.record("link-only");
        let m = self.state();
        if m.access_denied {
            return None;
        }
        let mut link = m.current.clone()?;
        link.passphrase = None;
        link.psk_hex = None;
        Some(link)
    }
    fn native_ipv4_ready(&self, id: Uuid) -> bool {
        self.record("native-ipv4");
        let m = self.state();
        m.interface_id == Some(id) && !m.no_gateway
    }
    fn wired(&self) -> bool {
        self.record("wired");
        false
    }
    fn backup(&self, _: &CardInfo) -> Result<()> {
        self.record("backup");
        if self.state().fail_backup {
            return Err("backup failed".into());
        }
        self.record("save-ipv4");
        self.record("save-wake");
        #[cfg(test)]
        {
            let mut m = self.state();
            if let Some(change) = m.after_backup.take() {
                change(&mut m);
            }
        }
        Ok(())
    }
    fn ensure_firmware(&self, _: &CardInfo) -> Result<()> {
        if self.state().fail_firmware {
            return Err("firmware unavailable".into());
        }
        Ok(())
    }
    fn bind_proxy(&self, _: &CardInfo) -> Result<()> {
        self.record("proxy");
        let mut m = self.state();
        if m.fail_proxy {
            return Err("proxy failed".into());
        }
        m.proxy = true;
        Ok(())
    }
    fn bind_vendor(&self, _: &CardInfo, _: &str) -> Result<()> {
        self.record("vendor");
        let mut m = self.state();
        if std::mem::take(&mut m.busy) {
            return Err("driver bind pending".into());
        }
        m.proxy = false;
        if m.code10 > 0 && !m.bind_succeeds_but_stopped {
            return Err("driver did not start".into());
        }
        Ok(())
    }
    fn restart(&self, _: &CardInfo) -> bool {
        self.record("restart");
        let mut m = self.state();
        m.code10 = m.code10.saturating_sub(1);
        true
    }
    fn vendor_running(&self, _: &CardInfo) -> bool {
        self.state().code10 == 0
    }
    fn restore(
        &self,
        _: &CardInfo,
        preferred: &str,
        r: Option<bool>,
        connect: bool,
        _: &dyn Fn() -> bool,
    ) -> bool {
        self.record("restore-ipv4");
        if r.is_some() {
            self.record("restore-radio")
        }
        self.record("restore-wlan");
        if connect {
            self.state().ops.push(format!("prefer {preferred}"));
            self.record("connect-default")
        }
        !std::mem::take(&mut self.state().restore_fail)
    }
    fn sync_wake(&self, _: &CardInfo, _: &dyn Fn() -> bool) {
        self.record("sync-wake")
    }
    fn tap(&self) -> Option<Adapter> {
        self.record("tap");
        let m = self.state();
        if m.no_tap {
            return None;
        }
        let id = m.tap_id.unwrap_or_else(|| Uuid::from_u128(10));
        Some(Adapter {
            id,
            up: m.tap_busy,
            radio_id: if m.wrong_tap { Uuid::from_u128(11) } else { id }.to_string(),
            ..Default::default()
        })
    }
    fn station(&self, _: &Adapter, n: &WlanNetwork, _: &ServiceConfig, _: &str) -> Result<String> {
        self.record(&format!("station:{}", n.bssid));
        self.record("apply-ipv4");
        Ok("sta.conf".into())
    }
    fn release(&self, _: Uuid) -> Result<()> {
        self.record("release");
        Ok(())
    }
    fn has_gateway(&self, _: Uuid) -> bool {
        self.record("gateway");
        !self.state().no_gateway
    }
    fn ping(&self, _: Uuid) -> Gateway {
        self.record("ping");
        let ip = std::net::Ipv4Addr::new(192, 168, 1, 1);
        let m = self.state();
        if m.no_gateway {
            Gateway::Missing
        } else if m.silent {
            Gateway::Silent(ip)
        } else {
            Gateway::Alive(ip)
        }
    }
    fn station_online(&self, id: Uuid, gateway: std::net::Ipv4Addr) -> bool {
        self.record("station-online");
        let m = self.state();
        m.tap_online && !m.no_gateway && !m.wrong_tap
            && m.tap_id.unwrap_or_else(|| Uuid::from_u128(10)) == id
            && gateway == std::net::Ipv4Addr::new(192, 168, 1, 1)
    }
    fn dns(&self, _: Uuid, _: Instant) {
        self.record("dns")
    }
    fn radio(&self, launch: RadioLaunch, g: u64) -> Result<()> {
        self.record("radio");
        let mut m = self.state();
        m.last_launch = Some(launch);
        if m.fail_radio {
            return Err("radio failed to start".into());
        }
        m.radio = true;
        m.generation = g;
        Ok(())
    }
    fn supports_he80_rx(&self) -> bool { !self.state().no_he80 }
    fn awdl(&self, _: i32, phy: AwdlPhy, _: bool, _: bool, no_rotation: bool, _: u64) -> Result<()> {
        if phy == AwdlPhy::FixedHe80Rx {
            self.record("awdld -H");
            if self.state().fail_he80 {
                return Err("unsupported HE80".into());
            }
        }
        if no_rotation {
            self.record("awdld -R");
        }
        self.record("awdld");
        self.state().awdl = true;
        Ok(())
    }
    fn stop(&self, _: ChipTraits, only: bool) -> bool {
        let mut m = self.state();
        let mut clean = true;
        if only {
            m.ops.push("stop-awdl".into())
        } else if m.radio || m.awdl {
            m.ops.push("kill".into());
            clean = !(m.radio && std::mem::take(&mut m.dirty));
            m.radio = false
        }
        m.awdl = false;
        clean
    }
    fn command(&self, line: &str) {
        self.record(line)
    }
    fn alive(&self, r: bool) -> bool {
        let m = self.state();
        if r {
            m.radio
        } else {
            m.awdl
        }
    }
    fn output(&self) -> Vec<Output> {
        std::mem::take(&mut self.state().lines)
    }
}
fn setup(cfg: ServiceConfig, chip: ChipKind) -> (Supervisor, Arc<MockHardwareBackend>, Instant) {
    let h = Arc::new(MockHardwareBackend::new(chip));
    let s = Supervisor::with_backend(cfg, &RadioPluginHost::default(), h.clone());
    (s, h, Instant::now())
}
fn sec(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn intel_gateway_failure_still_uses_rejoin() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    h.state().current = Some(WlanNetwork {
        ssid: "Home".into(),
        channel: 44,
        open: true,
        ..Default::default()
    });
    s.boot();
    s.tick(t);
    h.state().awdl = true;
    {
        let mut inner = s.lock();
        inner.state = RadioState::On;
        inner.mode_changing = false;
        inner.wifi_state("connected", "", t);
    }
    s.tick(t + sec(20));
    h.state().silent = true;
    h.state().tap_online = true;
    for dt in [35, 50, 65, 80] {
        s.tick(t + sec(dt));
    }
    assert!(!h.state().ops.iter().any(|op| op == "station-online"));
    h.ordered(&["ping", "dns", "rejoin"]);
    assert!(h.state().proxy);
}

#[cfg(all(test, feature = "rtw8922-sta"))]
mod rtw8922_tests {
    use super::*;

    fn experiment(channel: i32) -> (Supervisor, Arc<MockHardwareBackend>, Instant) {
        let profile = builtin_profiles()
            .into_iter()
            .find(|p| p.requires_fixed_station())
            .unwrap();
        let h = Arc::new(MockHardwareBackend::with_profile(profile));
        h.state().interface_id = Some(Uuid::from_u128(7));
        h.state().current = Some(WlanNetwork {
            ssid: "Home".into(),
            channel,
            bssid: "02:00:00:00:00:01".into(),
            security: "WPA2-Personal".into(),
            passphrase: Some("test-only".into()),
            ..Default::default()
        });
        let cfg = ServiceConfig {
            pin_channel: channel,
            mode: NetMode::Concurrent,
            ..Default::default()
        };
        let s = Supervisor::with_backend(cfg, &RadioPluginHost::default(), h.clone());
        (s, h, Instant::now())
    }

    fn request_concurrent(s: &Supervisor, t: Instant) {
        s.boot();
        s.dispatch(1, &json!({"do":"mode","mode":"concurrent"}), t);
    }

    #[test]
    fn installation_or_restart_does_not_opt_in_even_with_a_saved_pin() {
        for pin in [0, 44, 149] {
            let (s, h, t) = experiment(44);
            s.lock().config.pin_channel = pin;
            s.boot();
            s.tick(t);
            assert_eq!(s.snapshot()["effectiveMode"], "ondemand");
            assert!(!h.state().proxy);
            assert!(!h.state().ops.iter().any(|op| op == "backup" || op == "radio"));
        }
    }

    #[test]
    fn wake_returns_to_windows_once_and_does_not_reuse_the_old_link() {
        let (s, h, t) = menu(44);
        select(&s, &h, t, 44);
        h.state().current.as_mut().unwrap().channel = 149;
        for dt in [15, 16, 120] {
            s.woke(t + sec(dt));
            s.tick(t + sec(dt));
        }
        s.dispatch(1, &json!({"do":"wake","fromBle":true}), t + sec(121));
        s.tick(t + sec(121));
        assert_eq!(s.snapshot()["effectiveMode"], "off");
        assert_eq!(s.lock().effective_pin(), 0);
        assert!(s.lock().config.station_tap_id.is_none());
        h.ordered(&["radio", "release", "vendor", "connect-default"]);
        let m = h.state();
        assert!(!m.proxy && !m.radio && !m.awdl);
        for op in ["proxy", "radio", "release", "vendor"] {
            assert_eq!(m.ops.iter().filter(|v| *v == op).count(), 1, "{op}");
        }
    }

    fn assert_stopped(s: &Supervisor, h: &MockHardwareBackend, t: Instant, attempts: usize) {
        for dt in [1, 3, 8, 35, 120, 300] {
            s.tick(t + sec(dt));
        }
        assert_eq!(s.state(), RadioState::Error);
        let inner = s.lock();
        assert!(inner.rt.hold && !inner.rt.wanted && inner.rt.card.is_none());
        assert!(inner.rt.retry_at.is_none() && inner.rt.pending.is_none());
        assert!(inner.config.station_tap_id.is_none());
        let m = h.state();
        assert!(!m.proxy && !m.radio);
        for op in [
            "proxy",
            "radio",
            "release",
            "vendor",
            "restore-ipv4",
            "connect-default",
        ] {
            assert_eq!(
                m.ops.iter().filter(|v| *v == op).count(),
                attempts,
                "{op}: {:?}",
                m.ops
            );
        }
    }

    // Start with the installed app's Off + automatic channel configuration.
    // Use the real service commands, event parser and watchdog, not state injection.
    fn menu(channel: i32) -> (Supervisor, Arc<MockHardwareBackend>, Instant) {
        let (s, h, t) = experiment(channel);
        {
            let mut inner = s.lock();
            inner.config.mode = NetMode::Off;
            inner.config.pin_channel = 0;
            inner.config.start_channel = 6;
            inner.config.peer_channel = if channel == 44 { 149 } else { 44 };
            inner.config.quick_release_ondemand = true;
            inner.config.high_throughput = true;
            inner.config.station_wifi6 = true;
            inner.config.data_plane_accel = true;
        }
        h.state().current = Some(WlanNetwork {
            ssid: "Home".into(),
            bssid: "02:00:00:00:00:01".into(),
            channel,
            security: "WPA2-Personal".into(),
            passphrase: Some("test-only".into()),
            ..Default::default()
        });
        s.boot();
        s.tick(t);
        assert!(!h.state().proxy);
        h.state().ops.clear();
        (s, h, t + sec(1))
    }

    fn select(s: &Supervisor, h: &MockHardwareBackend, t: Instant, ch: i32) {
        s.dispatch(1, &json!({"do":"mode","mode":"concurrent"}), t);
        s.tick(t);
        h.ordered(&["current", "tap", "backup", "link-only", "proxy", "radio"]);
        let launch = h.state().last_launch.clone().unwrap();
        assert_eq!(launch.args[0], ch.to_string());
        assert!(launch.args.windows(2).any(|a| a == ["--sta-config", "sta.conf"]));
        assert_eq!(launch.awdl_he80_override, Some(false));
        h.line(&format!("ready on channel {ch}"));
        h.line("event: wifi connected");
        s.tick(t + sec(1));
        h.line("client connected");
        s.tick(t + sec(2));
        let snap = s.snapshot();
        assert_eq!(snap["radio"], "on");
        assert_eq!(snap["effectiveMode"], "concurrent");
        assert_eq!(snap["wifi"], "connected");
        assert_eq!(snap["pinChannel"], if ch == 149 { 149 } else { 0 }, "must not persist the temporary pin");
        assert_eq!(snap["channel"], ch);
        assert_eq!(snap["known"], json!([]));
        assert!(snap["stationTapId"].is_string());
        let inner = s.lock();
        assert_eq!(inner.effective_pin(), ch);
        let cfg = inner.launch_config();
        assert!(!cfg.high_throughput && !cfg.station_wifi6 && !cfg.data_plane_accel);
        assert!(h.state().awdl);
    }

    fn waking() -> (Supervisor, Arc<MockHardwareBackend>, Instant) {
        let (s, h, t) = menu(44);
        select(&s, &h, t, 44);
        s.tick(t + sec(22));
        assert!(s.lock().rt.confirmed);
        assert_eq!(s.snapshot()["fixedStation"], true);
        h.state().ops.clear();
        // Simulate the worker's long-tick notification (pre-sleep timestamp).
        s.woke(t + sec(30));
        let now = t + sec(187);
        s.tick(now);
        assert_eq!(s.snapshot()["stationRestorePending"], true);
        assert_eq!(s.snapshot()["effectiveMode"], "off");
        assert!(!h.state().proxy);
        assert!(s.lock().rt.net.is_none());
        h.ordered(&["kill","release","vendor","restore-wlan","connect-default","sync-wake"]);
        (s,h,now)
    }

    #[test]
    fn resume_waits_for_native_ipv4_and_rechecks_the_link_after_interface_recreation() {
        let (s, h, t) = waking();
        let link = h.state().current.take();
        h.state().interface_id = Some(Uuid::from_u128(87));
        s.woke(t + sec(1)); // duplicate wake while Windows is reconnecting
        s.tick(t + sec(1));
        h.state().current = link;
        h.state().no_gateway = true;
        s.dispatch(1, &json!({"do":"wake","fromBle":true}), t + sec(5));
        s.tick(t + sec(5));
        assert!(!h.state().ops.iter().any(|v| v == "current" || v == "backup" || v == "proxy"));
        h.state().no_gateway = false;
        s.tick(t + sec(11));
        h.ordered(&["native-ipv4","current","backup","link-only","proxy","radio"]);
        assert_eq!(s.snapshot()["stationRestorePending"], false);
        assert_eq!(s.snapshot()["pinChannel"], 0);
        assert_eq!(s.lock().effective_pin(), 44);
        assert!(!s.lock().rt.confirmed);
        h.line("ready on channel 44");
        h.line("event: wifi connected");
        s.tick(t + sec(12));
        h.line("client connected");
        s.tick(t + sec(13));
        s.tick(t + sec(32));
        s.tick(t + sec(33));
        s.tick(t + sec(90));
        assert_eq!(s.state(), RadioState::On);
        assert!(s.lock().rt.fixed.verify_resume_by.is_none());
        assert_eq!(s.snapshot()["effectiveMode"], "concurrent");
        assert_eq!(h.state().ops.iter().filter(|v| *v == "proxy").count(), 1);
    }

    #[test]
    fn resume_never_follows_a_new_ap_or_tap_and_expires_without_ble_retry() {
        for reason in ["ssid","roam","channel","security","tap","busy","driver","denied","no-ip"] {
            let (s, h, t) = waking();
            {
                let mut m = h.state();
                match reason {
                    "ssid" => m.current.as_mut().unwrap().ssid = "Other".into(),
                    "roam" => m.current.as_mut().unwrap().bssid = "02:00:00:00:00:02".into(),
                    "channel" => m.current.as_mut().unwrap().channel = 149,
                    "security" => m.current.as_mut().unwrap().security = "WPA3".into(),
                    "tap" => m.tap_id = Some(Uuid::from_u128(77)),
                    "busy" => m.tap_busy = true,
                    "driver" => m.driver_problem = 10,
                    "denied" => m.access_denied = true,
                    _ => m.no_gateway = true,
                }
            }
            for dt in [1,15,59,60] { s.tick(t + sec(dt)); }
            assert_eq!(s.snapshot()["stationRestorePending"], false, "{reason}");
            h.state().no_gateway = false;
            s.dispatch(1, &json!({"do":"wake","fromBle":true}), t + sec(61));
            s.tick(t + sec(62));
            assert_eq!(s.snapshot()["effectiveMode"], "off");
            assert!(!h.state().ops.iter().any(|v| v == "current" || v == "proxy"), "{reason}");
        }
    }

    #[test]
    fn user_intent_cancels_a_pending_resume_even_when_the_radio_already_shows_off() {
        for cmd in [
            json!({"do":"stop"}), json!({"do":"client-quit"}),
            json!({"do":"mode","mode":"off"}), json!({"do":"mode","mode":"ondemand"}),
            json!({"do":"pin-channel","channel":149}), json!({"do":"wifi-disconnect"}),
        ] {
            let (s,h,t) = waking();
            s.dispatch(1, &cmd, t + sec(1));
            s.tick(t + sec(2));
            assert_eq!(s.snapshot()["stationRestorePending"], false, "{cmd}");
            assert!(!h.state().ops.iter().any(|v| v == "backup" || v == "proxy"), "{cmd}");
        }
    }

    #[test]
    fn resumed_launch_checks_the_live_ap_again_after_backup() {
        let (s, h, t) = waking();
        h.state().after_backup = Some(|m| m.current.as_mut().unwrap().channel = 149);
        s.tick(t + sec(1));
        s.tick(t + sec(70));
        h.ordered(&["current","backup","link-only"]);
        assert_eq!(s.state(), RadioState::Error);
        assert!(!h.state().ops.iter().any(|v| v == "proxy"));
    }

    #[test]
    fn resumed_session_needs_both_a_fresh_gateway_reply_and_an_awdl_attachment() {
        for silent in [true,false] {
            let (s, h, t) = waking();
            s.tick(t + sec(1));
            h.state().silent = silent;
            h.line("ready on channel 44");
            h.line("event: wifi connected");
            s.tick(t + sec(2));
            if silent { h.line("client connected"); }
            for dt in [3,22,40,60,61,120] { s.tick(t + sec(dt)); }
            assert_eq!(s.snapshot()["effectiveMode"], "off");
            assert!(!h.state().proxy);
            h.ordered(&["proxy","radio","release","vendor","restore-wlan"]);
            assert_eq!(h.state().ops.iter().filter(|v| *v == "proxy").count(), 1);
        }
    }

    #[test]
    fn unconfirmed_or_experimental_channel_does_not_opt_in_to_reentry() {
        for ch in [44,149] {
            let (s, h, t) = menu(ch);
            if ch == 149 { s.lock().config.pin_channel = ch; }
            select(&s, &h, t, ch);
            if ch == 149 { s.tick(t + sec(22)); }
            s.woke(t + sec(25));
            s.tick(t + sec(25));
            s.tick(t + sec(27));
            assert_eq!(s.snapshot()["stationRestorePending"], false);
            assert_eq!(s.snapshot()["effectiveMode"], "off");
            assert!(!h.state().proxy);
        }
    }

    #[test]
    fn menu_concurrent_stays_on_across_send_receive_and_idle() {
        for ch in [44, 149] {
            let (s, h, t) = menu(ch);
            if ch == 149 { s.lock().config.pin_channel = ch; }
            select(&s, &h, t, ch);
            // The v3.2 desktop client uses wake/touch on Send, touch on an
            // incoming offer, then transfer-done for either direction.
            for (dt, msg) in [
                (3, json!({"do":"panel-visible","on":true})),
                (4, json!({"do":"wake"})),
                (5, json!({"do":"touch"})),
                (6, json!({"do":"panel-visible","on":false})),
                (165, json!({"do":"touch"})),
                (240, json!({"do":"transfer-done"})),
                (300, json!({"do":"touch"})),
                (601, json!({"do":"transfer-done"})),
                (1801, json!({"do":"status"})),
            ] {
                h.line(if ch == 44 { "event: peer-channel 149" } else { "event: peer-channel 44" });
                s.dispatch(1, &msg, t + sec(dt));
                s.tick(t + sec(dt));
                assert_eq!(s.state(), RadioState::On);
                assert_eq!(s.snapshot()["channel"], ch);
                assert_eq!(s.snapshot()["wifi"], "connected");
                assert!(h.state().proxy && s.lock().rt.station);
            }
            s.dispatch(1, &json!({"do":"mode","mode":"off"}), t + sec(1802));
            s.tick(t + sec(1802));
            assert_eq!(s.lock().effective_pin(), if ch == 149 { 149 } else { 0 });
            assert_eq!(s.state(), RadioState::Off);
            h.ordered(&["radio","awdld","ping","dns","release","vendor","connect-default"]);
            let m = h.state();
            for op in ["radio", "proxy", "awdld", "release", "vendor"] {
                assert_eq!(m.ops.iter().filter(|v| *v == op).count(), 1, "{op}");
            }
            assert!(!m.radio && !m.proxy && !m.awdl);
        }
    }

    #[test]
    fn reselect_reads_windows_again_and_client_quit_returns_the_card() {
        let (s, h, t) = menu(44);
        select(&s, &h, t, 44);
        s.dispatch(1, &json!({"do":"mode","mode":"off"}), t + sec(3));
        s.tick(t + sec(3));
        h.state().current.as_mut().unwrap().bssid = "02:00:00:00:00:02".into();
        h.state().ops.clear();
        select(&s, &h, t + sec(4), 44);
        h.ordered(&["station:02:00:00:00:00:02"]);
        let reply = s.dispatch(1, &json!({"do":"client-quit"}), t + sec(7));
        assert!(reply.iter().any(|v| v["event"] == "client-quit"));
        s.tick(t + sec(8));
        assert!(!h.state().proxy);
        assert_eq!(s.lock().effective_pin(), 0);
        assert_eq!(s.state(), RadioState::Off);
    }

    #[test]
    fn menu_rejects_wrong_pin_unusable_link_and_mid_backup_drift() {
        for case in ["auto-149","2g","off-social","explicit-mismatch","no-bssid","no-link","busy","occupied","roam","not-personal"] {
            let (s, h, t) = menu(44);
            match case {
                "auto-149" => h.state().current.as_mut().unwrap().channel = 149,
                "2g" => h.state().current.as_mut().unwrap().channel = 6,
                "off-social" => h.state().current.as_mut().unwrap().channel = 36,
                "explicit-mismatch" => s.lock().config.pin_channel = 149,
                "no-bssid" => h.state().current.as_mut().unwrap().bssid.clear(),
                "no-link" => h.state().current = None,
                "busy" => h.state().tap_busy = true,
                "occupied" => h.state().after_backup = Some(|m| m.tap_busy = true),
                "roam" => h.state().after_backup = Some(|m| m.current.as_mut().unwrap().channel = 149),
                "not-personal" => h.state().current.as_mut().unwrap().security = "WPA3".into(),
                _ => unreachable!(),
            }
            s.dispatch(1, &json!({"do":"mode","mode":"concurrent"}), t);
            s.tick(t);
            assert_stopped(&s, &h, t, 0);
            assert!(!s.lock().rt.follow_windows_channel, "{case}");
        }
    }

    #[test]
    fn rtl_unsupported_does_not_silently_fall_back_to_ondemand() {
        let (s, h, t) = menu(44);
        select(&s, &h, t, 44);
        h.line("event: wifi-unsupported no-ccmp");
        s.tick(t + sec(3));
        s.dispatch(1, &json!({"do":"wake"}), t + sec(5));
        assert_stopped(&s, &h, t + sec(6), 1);
        assert_ne!(s.snapshot()["effectiveMode"], "ondemand");
    }

    #[test]
    fn rtl_ondemand_switch_restores_native_before_reading_the_ap() {
        let (s, h, t) = menu(44);
        s.dispatch(1, &json!({"do":"mode","mode":"ondemand"}), t);
        s.dispatch(1, &json!({"do":"wake"}), t);
        s.tick(t);
        h.line("ready on channel 149");
        s.tick(t + sec(1));
        assert!(h.state().proxy);
        h.state().ops.clear();
        s.dispatch(1, &json!({"do":"mode","mode":"concurrent"}), t + sec(2));
        s.tick(t + sec(2));
        s.tick(t + sec(3));
        h.ordered(&["vendor", "restore-wlan", "current", "backup", "link-only", "proxy", "radio"]);
        assert_eq!(s.lock().effective_pin(), 44);
    }

    #[test]
    fn linked_rtl_ignores_off_channel_scans_and_does_not_switch_aps() {
        let (s, h, t) = menu(44);
        select(&s, &h, t, 44);
        for action in ["wifi-scan","wifi-auto","wifi-forget","wifi-connect"] {
            let r = s.dispatch(2, &json!({"do":action,"ssid":"Other"}), t + sec(4));
            if action == "wifi-connect" {
                assert!(r.iter().any(|v| v["event"] == action && v["error"].as_str().is_some_and(|e| !e.is_empty())));
            }
            s.tick(t + sec(5));
        }
        assert!(!s.lock().scanning);
        assert_eq!(s.snapshot()["ssid"], "Home");
        assert_eq!(s.snapshot()["wifi"], "connected");
        assert!(!h.state().ops.iter().any(|o| o.starts_with("scan")));
        s.dispatch(2, &json!({"do":"wifi-disconnect"}), t + sec(6));
        s.tick(t + sec(6));
        assert!(!h.state().proxy);
        assert_eq!(s.snapshot()["mode"], "off");
    }

    #[test]
    fn preflight_leaves_the_windows_connection_alone() {
        for case in [
            "no-ap",
            "wrong-channel",
            "non-social-pin",
            "driver",
            "unsupported",
            "manual",
            "no-tap",
            "wrong-tap",
            "firmware",
            "backup",
            "user-off",
            "access-denied",
            "remembered",
        ] {
            let (s, h, t) = experiment(44);
            match case {
                "no-ap" => h.state().current = None,
                "wrong-channel" => h.state().current.as_mut().unwrap().channel = 149,
                "non-social-pin" => s.lock().config.pin_channel = 6,
                "driver" => h.state().driver_problem = 10,
                "unsupported" => h.state().current.as_mut().unwrap().passphrase = None,
                "manual" => s.lock().rt.manual = true,
                "user-off" => s.lock().rt.user_off = true,
                "access-denied" => h.state().access_denied = true,
                "remembered" => {
                    s.lock().config.unsupported_networks.insert(
                        "Home".into(),
                        crate::config::UnsupportedNetwork {
                            reason: "unsupported".into(),
                            seen_utc: utc(now_ms()),
                        },
                    );
                }
                "no-tap" => h.state().no_tap = true,
                "wrong-tap" => h.state().wrong_tap = true,
                "firmware" => h.state().fail_firmware = true,
                "backup" => h.state().fail_backup = true,
                _ => unreachable!(),
            }
            request_concurrent(&s, t);
            s.tick(t);
            assert_stopped(&s, &h, t, 0);
            let m = h.state();
            assert_eq!(
                m.ops.iter().any(|x| x == "backup"),
                case == "backup",
                "{case}"
            );
            assert!(
                !m.ops.iter().any(|x| matches!(
                    x.as_str(),
                    "restore-wlan" | "sync-wake" | "restart" | "apply-ipv4" | "save-ipv4"
                )),
                "{case}: {:?}",
                m.ops
            );
        }
    }

    #[test]
    fn native_changes_during_backup_cancel_before_proxy() {
        type Change = (&'static str, fn(&mut Sim));
        let changes: &[Change] = &[
            ("channel", |m| m.current.as_mut().unwrap().channel = 149),
            ("disconnect", |m| m.current = None),
            ("roam", |m| m.current.as_mut().unwrap().bssid = "02:00:00:00:00:02".into()),
            ("ssid", |m| m.current.as_mut().unwrap().ssid = "Other".into()),
            ("security", |m| m.current.as_mut().unwrap().security = "WPA3".into()),
            ("access-denied", |m| m.access_denied = true),
            ("code10", |m| m.driver_problem = 10),
            ("adapter-recreated", |m| m.interface_id = Some(Uuid::from_u128(77))),
            ("tap-removed", |m| m.no_tap = true),
            ("tap-id-mismatch", |m| m.wrong_tap = true),
            ("tap-replaced", |m| m.tap_id = Some(Uuid::from_u128(88))),
        ];
        for &(name, change) in changes {
            let (s, h, t) = experiment(44);
            h.state().after_backup = Some(change);
            request_concurrent(&s, t);
            s.tick(t);
            {
                let m = h.state();
                assert!(m.ops.iter().any(|op| op == "backup"), "{name}");
                assert!(!m.proxy, "{name}: {:?}", m.ops);
            }
            assert_stopped(&s, &h, t, 0);
            s.shutdown();
            let m = h.state();
            assert!(!m.ops.iter().any(|op| matches!(op.as_str(),
                "proxy" | "radio" | "restore-wlan" | "restore-ipv4" | "apply-ipv4" | "vendor"
            )), "{name}: {:?}", m.ops);
        }
    }

    #[test]
    fn unchanged_personal_ap_is_rechecked_without_reloading_profiles() {
        for channel in [44, 149] {
            let (s, h, t) = experiment(channel);
            h.state().current = Some(WlanNetwork {
                ssid: "Home".into(),
                bssid: "02:00:00:00:00:01".into(),
                channel,
                security: "WPA2-Personal".into(),
                passphrase: Some("test-only".into()),
                ..Default::default()
            });
            request_concurrent(&s, t);
            s.tick(t);
            h.ordered(&["tap", "backup", "find", "tap", "link-only", "proxy", "radio"]);
            let m = h.state();
            assert!(m.proxy && m.radio);
            assert!(!m.ops.iter().any(|op| op == "profiles"));
        }
    }

    #[test]
    fn shutdown_does_not_restore_native_or_already_returned_card() {
        for started in [false, true] {
            let (s, h, t) = experiment(44);
            h.state().no_tap = !started;
            h.state().fail_radio = started;
            request_concurrent(&s, t);
            s.tick(t);
            let attempts = usize::from(started);
            assert_stopped(&s, &h, t, attempts);
            s.shutdown();
            let m = h.state();
            for op in [
                "vendor",
                "restore-ipv4",
                "restore-wlan",
                "connect-default",
                "sync-wake",
            ] {
                assert_eq!(
                    m.ops.iter().filter(|v| *v == op).count(),
                    attempts,
                    "{op}: {:?}",
                    m.ops
                );
            }
        }
    }

    #[test]
    fn busy_vendor_driver_retries_only_the_hand_back() {
        let (s, h, t) = experiment(149);
        h.state().busy = true;
        h.state().fail_radio = true;
        request_concurrent(&s, t);
        for dt in [0, 1, 2, 3, 8, 35, 300] {
            s.tick(t + sec(dt));
        }
        assert_eq!(s.state(), RadioState::Error);
        h.ordered(&[
            "proxy",
            "radio",
            "release",
            "vendor",
            "vendor",
            "restore-ipv4",
            "connect-default",
        ]);
        let m = h.state();
        assert!(!m.proxy && !m.radio);
        for op in [
            "proxy",
            "radio",
            "release",
            "restore-ipv4",
            "connect-default",
        ] {
            assert_eq!(
                m.ops.iter().filter(|v| *v == op).count(),
                1,
                "{op}: {:?}",
                m.ops
            );
        }
    }

    #[test]
    fn failed_radio_returns_once_on_both_channels() {
        for channel in [44, 149] {
            let (s, h, t) = experiment(channel);
            h.state().fail_radio = true;
            request_concurrent(&s, t);
            s.tick(t);
            assert_stopped(&s, &h, t, 1);
            {
                let m = h.state();
                let args = &m.last_launch.as_ref().unwrap().args;
                assert_eq!(args[0], channel.to_string());
                assert!(args.windows(2).any(|w| w == ["--sta-config", "sta.conf"]));
            }
            h.ordered(&[
                "tap",
                "backup",
                "proxy",
                "apply-ipv4",
                "radio",
                "release",
                "vendor",
                "restore-ipv4",
                "restore-wlan",
                "prefer Home",
                "connect-default",
            ]);
        }
    }

    #[test]
    fn exited_radio_does_not_retake_the_card() {
        let (s, h, t) = experiment(44);
        request_concurrent(&s, t);
        s.tick(t);
        assert!(h.state().proxy);
        h.state().radio = false;
        assert_stopped(&s, &h, t, 1);
    }

    // Simulate Ready/connected events without running a radio or opening a TAP.
    fn running(connected: bool) -> (Supervisor, Arc<MockHardwareBackend>, Instant) {
        let (s, h, t) = experiment(44);
        request_concurrent(&s, t);
        s.tick(t);
        assert!(h.state().proxy);
        h.state().awdl = true;
        {
            let mut inner = s.lock();
            inner.state = RadioState::On;
            inner.mode_changing = false;
            if connected {
                inner.wifi_state("connected", "", t);
            }
        }
        s.tick(t);
        (s, h, t)
    }

    #[test]
    fn slow_start_still_gets_a_full_association_window() {
        let (s, h, t) = experiment(149);
        request_concurrent(&s, t);
        s.tick(t);
        s.tick(t + sec(32));
        {
            let mut inner = s.lock();
            inner.state = RadioState::On;
            inner.mode_changing = false;
        }
        s.tick(t + sec(33));
        s.tick(t + sec(53));
        assert!(h.state().proxy);
        s.lock().wifi_state("connected", "", t + sec(53));
        s.tick(t + sec(74));
        assert_eq!(s.state(), RadioState::On);
        h.ordered(&["ping", "dns"]);
    }

    #[test]
    fn missing_gateway_returns_after_grace_without_rejoin() {
        let (s, h, t) = running(true);
        h.state().no_gateway = true;
        for n in [20, 75, 91, 106, 121] {
            s.tick(t + sec(n));
            assert!(h.state().proxy);
        }
        s.tick(t + sec(136));
        assert_stopped(&s, &h, t + sec(136), 1);
        assert!(!h.state().ops.iter().any(|o| o == "rejoin"));
    }

    #[test]
    fn never_answered_ping_is_not_a_disconnect() {
        let (s, h, t) = running(true);
        h.state().silent = true;
        for dt in [20, 35, 50, 65, 80, 95, 110, 125, 140, 155, 300] {
            s.tick(t + sec(dt));
        }
        assert_eq!(s.state(), RadioState::On);
        assert!(h.state().proxy);
        assert_eq!(s.lock().rt.failures, 0);
        assert!(!h.state().ops.iter().any(|o| o == "rejoin"));
    }

    #[test]
    fn previously_responsive_gateway_stops_answering() {
        let (s, h, t) = running(true);
        stalled_gateway(&s, &h, t);
        assert_stopped(&s, &h, t + sec(80), 1);
    }

    fn stalled_gateway(s: &Supervisor, h: &MockHardwareBackend, t: Instant) {
        s.tick(t + sec(20));
        h.state().silent = true;
        for dt in [35, 50, 65, 80] {
            s.tick(t + sec(dt));
        }
        h.ordered(&["ping", "dns", "rejoin"]);
        assert!(s.lock().rt.fixed.gateway.waiting());
        assert!(h.state().proxy);
    }

    #[test]
    fn gateway_rejoins_the_same_ap_once_then_hands_back_on_recurrence() {
        for ch in [44, 149] {
            let (s, h, t) = menu(ch);
            if ch == 149 { s.lock().config.pin_channel = ch; }
            select(&s, &h, t, ch);
            let at = t + sec(1);
            stalled_gateway(&s, &h, at);
            for (dt, state) in [(81, "failed"), (87, "associating"), (89, "connected")] {
                h.line(&format!("event: wifi {state}"));
                s.tick(at + sec(dt));
            }
            // A reconnect event is not proof of gateway reachability.
            assert!(s.lock().rt.fixed.gateway.waiting());
            h.state().silent = false;
            s.tick(at + sec(109));
            assert!(s.lock().rt.fixed.gateway == Repair::Used);
            assert_eq!(s.snapshot()["channel"], ch);
            assert_eq!(s.snapshot()["wifi"], "connected");
            assert_eq!(s.state(), RadioState::On);
            h.state().silent = true;
            for dt in [124, 139, 154, 169] {
                s.tick(at + sec(dt));
            }
            assert_stopped(&s, &h, at + sec(169), 1);
            let m = h.state();
            assert_eq!(m.ops.iter().filter(|o| *o == "rejoin").count(), 1);
            assert_eq!(m.ops.iter().filter(|o| *o == "awdld").count(), 1);
            assert!(!m.ops.iter().any(|o| o.starts_with("scan")));
        }
    }

    #[test]
    fn rejoin_deadline_covers_lost_command_and_renewed_dhcp_grace() {
        for lost_route in [false, true] {
            let (s, h, t) = running(true);
            stalled_gateway(&s, &h, t);
            if lost_route {
                h.line("event: wifi failed");
                s.tick(t + sec(81));
                h.state().no_gateway = true;
                h.line("event: wifi connected");
                s.tick(t + sec(90));
            }
            for dt in [95, 110, 125, 129] {
                s.tick(t + sec(dt));
                assert!(h.state().proxy);
            }
            s.tick(t + sec(130));
            assert_eq!(s.snapshot()["detail"], "RTL8922AE Wi-Fi rejoin timed out");
            assert_stopped(&s, &h, t + sec(130), 1);
        }
    }

    #[test]
    fn fixed_station_cross_checks_the_same_tap_before_disrupting_a_live_link() {
        for ch in [44, 149] {
            let (s, h, t) = menu(ch);
            if ch == 149 {
                s.lock().config.pin_channel = ch;
            }
            select(&s, &h, t, ch);
            s.tick(t + sec(21));
            h.state().silent = true;
            for dt in [36, 51, 66] {
                s.tick(t + sec(dt));
            }
            assert_eq!(s.lock().rt.failures, 3);
            h.state().tap_online = true;
            for dt in [81, 96, 111, 126, 141, 156, 171] {
                s.tick(t + sec(dt));
                assert!(s.lock().rt.confirmed);
                assert_eq!(s.lock().rt.failures, 0);
                assert!(s.snapshot()["stationRejoining"].is_null());
            }
            assert!(s.lock().rt.fixed.gateway == Repair::Available);
            assert!(!h.state().ops.iter().any(|op| op == "rejoin" || op == "vendor"));
            // Once both signals disappear, a real outage can still trigger recovery.
            h.state().tap_online = false;
            for dt in [186, 201, 216, 231] {
                s.tick(t + sec(dt));
            }
            assert_eq!(s.snapshot()["stationRejoining"], true);
            assert_eq!(h.state().ops.iter().filter(|op| *op == "rejoin").count(), 1);
        }
    }

    #[test]
    fn fixed_rejoin_accepts_verified_tap_before_the_original_timeout() {
        for ch in [44, 149] {
            let (s, h, t) = menu(ch);
            if ch == 149 {
                s.lock().config.pin_channel = ch;
            }
            select(&s, &h, t, ch);
            let at = t + sec(1);
            stalled_gateway(&s, &h, at);
            assert_eq!(s.snapshot()["stationRejoining"], true);
            // Five seconds to re-associate, then five more to restore Internet.
            // The gateway does not answer ICMP at any point in this repair.
            h.line("event: wifi failed");
            s.tick(at + sec(81));
            h.line("event: wifi connected");
            s.tick(at + sec(86));
            h.state().tap_online = true;
            s.tick(at + sec(90));
            assert!(s.lock().rt.fixed.gateway.waiting());
            s.tick(at + sec(91));
            assert!(s.lock().rt.fixed.gateway == Repair::Used);
            assert!(s.lock().rt.confirmed);
            assert!(s.snapshot()["stationRejoining"].is_null());
            s.tick(at + sec(130));
            let snap = s.snapshot();
            assert_eq!(snap["radio"], "on");
            assert_eq!(snap["channel"], ch);
            assert_eq!(snap["wifi"], "connected");
            assert_eq!(snap["detail"], "");
            let m = h.state();
            assert!(m.radio && m.proxy && m.awdl);
            for op in ["radio", "awdld", "dns", "rejoin"] {
                assert_eq!(m.ops.iter().filter(|v| *v == op).count(), 1, "{op}");
            }
            assert!(!m.ops.iter().any(|op| op == "vendor" || op.starts_with("scan")));
        }
    }

    #[test]
    fn fixed_repair_probes_at_five_second_intervals_but_never_rejoins_twice() {
        let (s, h, t) = running(true);
        stalled_gateway(&s, &h, t);
        h.line("event: wifi failed");
        s.tick(t + sec(81));
        h.line("event: wifi connected");
        s.tick(t + sec(90));
        let start = h.state().ops.len();
        for dt in 91..125 {
            s.tick(t + sec(dt));
            assert!(s.lock().rt.fixed.gateway.waiting());
            assert!(h.state().proxy);
        }
        assert_eq!(h.state().ops[start..].iter().filter(|op| *op == "ping").count(), 6);
        h.state().silent = false;
        s.tick(t + sec(125));
        s.tick(t + sec(131));
        assert!(s.lock().rt.fixed.gateway == Repair::Used);
        assert_eq!(s.state(), RadioState::On);
        assert_eq!(h.state().ops.iter().filter(|op| *op == "rejoin").count(), 1);
    }

    #[test]
    fn stale_wrong_or_missing_tap_does_not_cancel_the_rejoin_deadline() {
        for case in ["lost-command", "no-route", "wrong-tap", "silent"] {
            let (s, h, t) = running(true);
            let events = Arc::new(Mutex::new(Vec::new()));
            let sink = events.clone();
            let s = s.with_log_callback(Arc::new(move |line| {
                if let Some(tag) = line.strip_prefix("rtw8922-sta: gateway-") {
                    sink.lock().unwrap().push(tag.to_string());
                }
            }));
            stalled_gateway(&s, &h, t);
            if case != "lost-command" {
                h.line("event: wifi failed");
                s.tick(t + sec(81));
                h.line("event: wifi connected");
                s.tick(t + sec(90));
            }
            h.state().tap_online = case != "silent";
            h.state().no_gateway = case == "no-route";
            if case == "wrong-tap" {
                h.state().tap_id = Some(Uuid::from_u128(11));
            }
            let start = h.state().ops.len();
            for dt in 91..130 {
                s.tick(t + sec(dt));
                assert!(h.state().proxy, "{case}: {dt}");
            }
            if matches!(case, "lost-command" | "no-route") {
                assert!(!h.state().ops[start..].iter().any(|op| op == "station-online"));
            }
            s.tick(t + sec(130));
            assert_eq!(s.snapshot()["detail"], "RTL8922AE Wi-Fi rejoin timed out");
            assert!(s.snapshot()["stationRejoining"].is_null());
            let tag = match case {
                "lost-command" => "no-join",
                "no-route" => "no-route",
                _ => "no-reply",
            };
            assert_eq!(*events.lock().unwrap(), ["rejoin", tag, "timeout"]);
            assert_stopped(&s, &h, t + sec(130), 1);
            assert_eq!(h.state().ops.iter().filter(|op| *op == "rejoin").count(), 1);
        }
    }

    #[test]
    fn failed_rejoin_and_code10_cannot_claim_a_clean_return_or_restart_via_ble() {
        for dirty in [false, true] {
            let (s, h, t) = running(true);
            stalled_gateway(&s, &h, t);
            {
                let mut m = h.state();
                m.code10 = 10;
                m.dirty = dirty;
                m.bind_succeeds_but_stopped = true;
            }
            s.tick(t + sec(130));
            assert_eq!(s.state(), RadioState::Error);
            assert!(s.lock().detail.contains("Code 10"));
            assert!(!s.lock().rt.vendor_returned);
            s.dispatch(1, &json!({"do":"wake", "fromBle":true}), t + sec(135));
            s.tick(t + sec(250));
            assert!(s.lock().rt.hold);
            let m = h.state();
            assert!(!m.ops.iter().any(|op| op == "restore-wlan"));
            for op in ["radio", "rejoin", "vendor", "proxy"] {
                assert_eq!(m.ops.iter().filter(|v| *v == op).count(), 1, "{op}");
            }
        }
    }

    #[test]
    fn alternate_evidence_never_fabricates_an_echo_response() {
        let (s, h, t) = running(true);
        h.state().silent = true;
        h.state().tap_online = true;
        s.tick(t + sec(20));
        assert!(s.lock().rt.confirmed);
        assert!(s.lock().rt.answered.is_empty());
        h.state().tap_online = false;
        for dt in [35, 50, 65, 80, 96] {
            s.tick(t + sec(dt));
        }
        assert_eq!(s.lock().rt.failures, 0);
        assert!(!s.lock().rt.confirmed);
        assert!(!h.state().ops.iter().any(|op| op == "rejoin" || op == "dns"));
    }

    #[test]
    fn a_missing_route_is_not_a_silent_ap() {
        let (s, h, t) = running(true);
        s.tick(t + sec(20));
        h.state().no_gateway = true;
        s.tick(t + sec(91));
        h.state().no_gateway = false;
        h.state().silent = true;
        for dt in [106, 121, 136] {
            s.tick(t + sec(dt));
        }
        assert_stopped(&s, &h, t + sec(136), 1);
        assert!(!h.state().ops.iter().any(|o| o == "rejoin"));
    }

    #[test]
    fn awake_with_repair_pending_returns_without_reacquiring_the_radio() {
        let (s, h, t) = running(true);
        stalled_gateway(&s, &h, t);
        for dt in [81, 88, 200] {
            s.woke(t + sec(dt));
            s.tick(t + sec(dt));
        }
        assert_eq!(s.state(), RadioState::Off);
        assert_eq!(s.snapshot()["effectiveMode"], "off");
        let m = h.state();
        assert!(!m.proxy && !m.radio && !m.awdl);
        for op in ["radio", "rejoin", "release", "vendor"] {
            assert_eq!(m.ops.iter().filter(|v| *v == op).count(), 1, "{op}");
        }
    }

    #[test]
    fn fixed_he80_requires_wide_live_radio_and_a_separate_opt_in() {
        assert!(AwdlPhy::Standard.flags().is_empty());
        assert_eq!(AwdlPhy::HighThroughput.flags(), &["-H", "-M", "1500"]);
        assert_eq!(AwdlPhy::FixedHe80Rx.flags(), &["-H"]);
        for width in [0, 20, 40, 80] {
            let (s, h, t) = menu(44);
            if width != 0 {
                let id = s.snapshot()["hardwareId"].as_str().unwrap().to_owned();
                s.lock().config.channel_widths.insert(id, width);
            }
            select(&s, &h, t, 44);
            let toggle = json!({"do":"high-throughput","on":true});
            h.line("other: radio: rtw8922-he80: rx-ready");
            s.tick(t + sec(21));
            s.dispatch(1, &toggle, t + sec(22));
            assert!(s.lock().rt.notes.iter().any(|n| n == "rtw8922-sta: he-request"));
            assert!(s.lock().rt.notes.iter().any(|n| n == "rtw8922-sta: phy-not-ready"));
            assert!(s.lock().rt.fixed.he80_request.is_none());
            s.tick(t + sec(22));
            assert_eq!(s.snapshot()["highThroughput"], false);
            h.line("radio: rtw8922-he80: rx-ready");
            s.tick(t + sec(23));
            assert_eq!(s.snapshot()["highThroughput"], false);
            s.dispatch(1, &toggle, t + sec(24));
            s.tick(t + sec(24));
            let wide = width == 0 || width == 80;
            assert_eq!(s.snapshot()["highThroughput"], wide);
            assert_eq!(h.state().ops.iter().any(|v| v == "awdld -H"), wide);
            assert_eq!(h.state().ops.iter().filter(|v| *v == "radio").count(), 1);
        }
    }

    #[test]
    fn fixed_he80_switches_only_awdld_and_never_persists() {
        for ch in [44, 149] {
            let (s, h, t) = menu(ch);
            if ch == 149 { s.lock().config.pin_channel = ch; }
            s.lock().config.high_throughput = false;
            select(&s, &h, t, ch);
            h.line("radio: rtw8922-he80: rx-ready");
            s.tick(t + sec(21));
            for (dt, on) in [(22, true), (31, false)] {
                let now = t + sec(dt);
                assert!(s.lock().fixed_he80_ready());
                s.dispatch(1, &json!({"do":"high-throughput","on":on}), now);
                let marker = if on { "rtw8922-sta: he-request" } else { "rtw8922-sta: vht-request" };
                assert!(s.lock().rt.notes.iter().any(|n| n == marker));
                assert_eq!(s.lock().rt.fixed.he80_request.map(|req| req.enable), Some(on));
                assert_eq!(s.snapshot()["he80Pending"], on);
                assert_eq!(s.snapshot()["he80Status"], "waiting");
                s.tick(now);
                assert!(!s.lock().awdl_attached);
                assert_eq!(s.snapshot()["highThroughput"], on);
                assert_eq!(s.snapshot()["he80Status"], "starting");
                assert!(s.snapshot()["he80Pending"].is_null());
                assert!(!s.lock().config.high_throughput);
                assert!(!s.lock().launch_config().station_wifi6);
                h.line("client gone");
                h.line("client connected (shm=1)");
                s.tick(now + sec(1));
                assert!(s.lock().awdl_attached);
                assert!(s.lock().rt.fixed.awdl == Repair::Available);
                assert!(s.lock().rt.fixed.attach_by.is_none());
                assert_eq!(s.snapshot()["wifi"], "connected");
                let active = if on { "advertised" } else { "ready" };
                assert_eq!(s.snapshot()["he80Status"], active);
                h.line("other: rtw8922-he80: rx-observed");
                s.tick(now + sec(2));
                assert_eq!(s.snapshot()["he80Status"], active);
                h.line("rtw8922-he80: rx-observed");
                s.tick(now + sec(3));
                assert_eq!(s.snapshot()["he80Status"], if on { "observed" } else { "ready" });
            }
            h.ordered(&["radio", "awdld", "stop-awdl", "awdld -H", "awdld", "stop-awdl", "awdld"]);
            let m = h.state();
            assert_eq!(m.ops.iter().filter(|v| *v == "radio").count(), 1);
            assert_eq!(m.ops.iter().filter(|v| *v == "awdld -H").count(), 1);
            assert!(!m.ops.iter().any(|v| matches!(v.as_str(), "kill" | "release" | "vendor")));
        }
    }

    #[test]
    fn fixed_he80_reverting_a_pending_request_does_not_restart_awdld() {
        let (s, h, t) = menu(44);
        select(&s, &h, t, 44);
        h.line("radio: rtw8922-he80: rx-ready");
        s.tick(t + sec(21));
        for value in [true, false] {
            s.dispatch(1, &json!({"do":"high-throughput","on":value}), t + sec(22));
        }
        assert!(s.lock().rt.fixed.he80_request.is_none());
        assert!(s.lock().rt.notes.iter().any(|n| n == "rtw8922-sta: phy-unchanged"));
        s.tick(t + sec(22));
        assert!(!s.lock().rt.he);
        assert_eq!(s.snapshot()["wifi"], "connected");
        assert!(!h.state().ops.iter().any(|v| v == "stop-awdl" || v == "awdld -H"));
    }

    #[test]
    fn fixed_he80_only_waits_for_previous_traffic_not_a_new_transfer() {
        for reason in ["quiet", "data", "offer", "deadline", "detached"] {
            let (s, h, t) = menu(44);
            select(&s, &h, t, 44);
            h.line("rtw8922-he80: rx-ready");
            s.tick(t + sec(21));
            s.lock().last_data = t + sec(21);
            s.dispatch(1, &json!({"do":"high-throughput","on":true}), t + sec(22));
            s.tick(t + sec(22));
            s.dispatch(1, &json!({"do":"touch"}), t + sec(23));
            assert_eq!(s.snapshot()["he80Status"], "waiting");
            assert_eq!(s.snapshot()["highThroughput"], false);
            assert!(!h.state().ops.iter().any(|op| op == "stop-awdl"));
            match reason {
                "data" => s.lock().last_data = t + sec(24),
                "offer" => { s.dispatch(1, &json!({"do":"touch","airTransfer":true}), t + sec(24)); }
                "detached" => h.line("client gone"),
                _ => {}
            }
            if reason != "deadline" { s.tick(t + sec(25)); }
            assert!(!h.state().ops.iter().any(|op| op == "stop-awdl"));
            s.tick(t + sec(if reason == "deadline" { 32 } else { 26 }));
            assert!(s.snapshot()["he80Pending"].is_null());
            assert_eq!(s.snapshot()["highThroughput"], reason == "quiet", "{reason}");
            if reason == "quiet" {
                assert_eq!(s.snapshot()["he80Status"], "starting");
                assert_eq!(h.state().ops.iter().filter(|op| *op == "awdld -H").count(), 1);
            } else {
                assert_eq!(s.snapshot()["he80Status"], "cancelled", "{reason}");
                assert!(!h.state().ops.iter().any(|op| op == "stop-awdl" || op == "awdld -H"));
            }
            assert_eq!(s.snapshot()["wifi"], "connected");
        }
    }

    #[test]
    fn fixed_he80_recovers_once_in_vht_or_leaves_the_station_untouched() {
        for failure in ["unsupported", "launch", "exit", "timeout", "busy", "cancel"] {
            let (s, h, t) = menu(44);
            select(&s, &h, t, 44);
            h.line("radio: rtw8922-he80: rx-ready");
            s.tick(t + sec(21));
            h.state().no_he80 = failure == "unsupported";
            h.state().fail_he80 = failure == "launch";
            if failure == "busy" { s.lock().last_data = t + sec(21); }
            let toggle = json!({"do":"high-throughput","on":true});
            s.dispatch(1, &toggle, t + sec(22));
            if failure == "cancel" {
                s.dispatch(1, &json!({"do":"mode","mode":"off"}), t + sec(22));
                s.tick(t + sec(22));
                assert!(!h.state().ops.iter().any(|v| v == "awdld -H"));
                assert!(!h.state().proxy);
                continue;
            }
            s.tick(t + sec(22));
            if failure == "exit" {
                h.state().awdl = false;
                s.tick(t + sec(23));
            } else if failure == "timeout" {
                s.tick(t + sec(37));
            }
            assert_eq!(s.snapshot()["highThroughput"], false, "{failure}");
            assert_eq!(s.snapshot()["wifi"], "connected");
            assert!(h.state().awdl);
            if matches!(failure, "unsupported" | "busy") {
                assert!(!h.state().ops.iter().any(|v| v == "stop-awdl"));
            } else {
                assert!(!s.lock().awdl_attached);
                h.line("client connected");
                s.tick(t + sec(if failure == "timeout" { 38 } else { 24 }));
                assert!(s.lock().awdl_attached);
                assert_eq!(h.state().ops.iter().filter(|v| *v == "awdld -H").count(), 1);
            }
            let expected = match failure {
                "busy" => "waiting",
                "unsupported" => "unavailable",
                _ => "fallback",
            };
            assert_eq!(s.snapshot()["he80Status"], expected, "{failure}");
            assert_eq!(h.state().ops.iter().filter(|v| *v == "radio").count(), 1);
        }
    }

    #[test]
    fn awdl_exit_on_working_station_restarts_only_the_child_once() {
        let (s, h, t) = menu(44);
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink = lines.clone();
        let s = s.with_log_callback(Arc::new(move |text| {
            if let Some(tag) = text.strip_prefix("rtw8922-sta: ") {
                sink.lock().unwrap().push(tag.to_owned());
            }
        }));
        select(&s, &h, t, 44);
        s.tick(t + sec(21));
        h.state().awdl = false;
        s.tick(t + sec(22));
        assert!(!s.lock().awdl_attached);
        assert!(h.state().awdl);
        h.line("client connected (shm=1)");
        s.tick(t + sec(24));
        s.tick(t + sec(80));
        assert!(s.lock().awdl_attached);
        assert!(s.lock().rt.fixed.awdl == Repair::Used);
        assert_eq!(s.snapshot()["wifi"], "connected");
        assert!(h.state().proxy);
        h.state().awdl = false;
        s.tick(t + sec(81));
        assert_stopped(&s, &h, t + sec(81), 1);
        assert_eq!(h.state().ops.iter().filter(|v| *v == "awdld").count(), 2);
        assert_eq!(lines.lock().unwrap().as_slice(), [
            "start", "awdl-restart", "awdl-recovered", "awdl-exit", "handback"
        ]);
    }

    #[test]
    fn awdl_restart_requires_a_fresh_attachment_before_deadline() {
        for late_event in [false, true] {
            let (s, h, t) = menu(44);
            select(&s, &h, t, 44);
            s.tick(t + sec(21));
            h.state().awdl = false;
            s.tick(t + sec(22));
            s.tick(t + sec(36));
            assert!(h.state().proxy);
            if late_event { h.line("client connected"); }
            s.tick(t + sec(37));
            assert_eq!(s.snapshot()["detail"], "RTL8922AE AWDL reconnect timed out");
            assert_stopped(&s, &h, t + sec(37), 1);
        }
    }

    #[test]
    fn awdl_exit_does_not_retry_during_wake_or_gateway_trouble() {
        for case in ["wake", "unconfirmed", "silent", "radio-exit", "stop"] {
            let (s, h, t) = menu(44);
            select(&s, &h, t, 44);
            if case != "unconfirmed" { s.tick(t + sec(21)); }
            let end = t + sec(39);
            match case {
                "wake" => s.woke(end),
                "silent" => { h.state().silent = true; s.tick(t + sec(36)); }
                "radio-exit" => h.state().radio = false,
                "stop" => { s.dispatch(1, &json!({"do":"mode","mode":"off"}), end); }
                _ => {}
            }
            h.state().awdl = false;
            s.tick(end);
            assert!(!h.state().proxy, "{case}");
            assert_eq!(h.state().ops.iter().filter(|v| *v == "awdld").count(), 1, "{case}");
        }
    }

    #[test]
    fn four_hours_of_virtual_probes_do_not_retake_the_card() {
        for ch in [44, 149] {
            let (s, h, t) = menu(ch);
            if ch == 149 { s.lock().config.pin_channel = ch; }
            select(&s, &h, t, ch);
            for i in 0..960 {
                let now = t + sec(21 + i * 15);
                // Three missed probes at a time, with a success in between.
                h.state().silent = i % 97 >= 94;
                if i % 30 == 0 {
                    s.dispatch(1, &json!({"do":"touch"}), now);
                    s.dispatch(1, &json!({"do":"transfer-done"}), now);
                }
                s.tick(now);
                assert_eq!(s.state(), RadioState::On);
                assert_eq!(s.snapshot()["channel"], ch);
            }
            let m = h.state();
            assert_eq!(m.ops.iter().filter(|op| *op == "ping").count(), 960);
            assert!(!m.ops.iter().any(|op| op == "rejoin" || op == "vendor"));
            assert!(m.radio && m.proxy && m.awdl);
        }
    }

    #[test]
    fn stalled_association_returns_instead_of_scanning() {
        let (s, h, t) = running(false);
        s.tick(t + sec(20));
        assert!(h.state().proxy);
        s.tick(t + sec(21));
        assert_stopped(&s, &h, t + sec(21), 1);
        assert!(!h.state().ops.iter().any(|o| o.starts_with("scan")));
    }

    #[test]
    fn transient_gateway_loss_does_not_accumulate_across_success() {
        let (s, h, t) = running(true);
        for cycle in [20, 80] {
            h.state().silent = false;
            s.tick(t + sec(cycle));
            assert_eq!(s.lock().rt.failures, 0);
            h.state().silent = true;
            for delay in [15, 30, 45] {
                s.tick(t + sec(cycle + delay));
            }
            assert_eq!(s.lock().rt.failures, 3);
        }
        assert!(h.state().proxy);
        assert_eq!(s.state(), RadioState::On);
    }

    #[test]
    fn stale_tap_is_released_even_when_preflight_fails() {
        let (s, h, t) = experiment(44);
        s.lock().config.station_tap_id = Some(Uuid::from_u128(10));
        h.state().current = None;
        request_concurrent(&s, t);
        s.tick(t);
        s.tick(t + sec(1));
        assert!(s.lock().config.station_tap_id.is_none());
        let m = h.state();
        assert_eq!(m.ops.iter().filter(|o| *o == "release").count(), 1);
        assert!(!m.ops.iter().any(|o| o == "proxy" || o == "radio"));
    }

    #[test]
    fn shutdown_rechecks_proxy_even_after_native_rejection() {
        let (s, h, t) = experiment(44);
        h.state().no_tap = true;
        request_concurrent(&s, t);
        s.tick(t);
        assert_stopped(&s, &h, t, 0);
        h.state().proxy = true;
        s.shutdown();
        h.ordered(&["vendor", "restore-ipv4"]);
        assert!(!h.state().proxy);
    }

    #[test]
    fn stale_proxy_still_needs_a_hand_back() {
        let (s, h, t) = experiment(149);
        h.state().proxy = true;
        request_concurrent(&s, t);
        s.tick(t);
        s.tick(t + sec(1));
        s.tick(t + sec(120));
        h.ordered(&["vendor", "restore-ipv4"]);
        let m = h.state();
        assert!(!m.proxy && !m.ops.iter().any(|o| o == "proxy" || o == "radio"));
    }
}

fn boot(s: &Supervisor, h: &MockHardwareBackend, t: Instant) {
    s.boot();
    s.tick(t);
    h.line(r#"{"v":1,"event":"ready","channel":6}"#);
    s.tick(t);
    assert_eq!(s.snapshot()["radio"], "on")
}
#[test]
fn only_concurrent_be200_and_be201_disable_awdl_rotation() {
    use crate::card_catalog::match_active;
    for (id, fixed) in [
        (r"PCI\VEN_8086&DEV_7740&SUBSYS_00E48086", true),
        (r"PCI\VEN_8086&DEV_A840&SUBSYS_00E08086", true),
        (r"PCI\VEN_8086&DEV_7740&SUBSYS_01108086", false), // AX203
        (r"PCI\VEN_8086&DEV_A840&SUBSYS_00948086", false), // AX211
        (r"PCI\VEN_8086&DEV_272B", true), // BE200
        (r"PCI\VEN_8086&DEV_E440", false), // BE211
    ] {
        for mode in [NetMode::Concurrent, NetMode::OnDemand] {
            let h = Arc::new(MockHardwareBackend::with_profile(match_active(id).unwrap()));
            h.state().current = Some(WlanNetwork {
                ssid: "Home".into(),
                channel: 36,
                passphrase: Some("password".into()),
                ..Default::default()
            });
            let cfg = ServiceConfig { mode, ..Default::default() };
            let s = Supervisor::with_backend(cfg, &RadioPluginHost::default(), h.clone());
            let t = Instant::now();
            if mode == NetMode::Concurrent {
                boot(&s, &h, t);
            } else {
                s.boot();
                s.tick(t);
                s.dispatch(1, &json!({"do":"wake"}), t);
                s.tick(t);
                h.line("ready on channel 6");
                s.tick(t + sec(1));
            }
            let m = h.state();
            assert!(m.awdl, "{id} {mode:?}");
            assert_eq!(m.ops.iter().any(|op| op == "awdld -R"),
                       fixed && mode == NetMode::Concurrent, "{id} {mode:?}");
        }
    }
}

/// awdld without IPv6 on awdl0: looked into once, and started again once mended (#504).
#[cfg_attr(test, test)]
fn awdl_ipv6_is_mended_once() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    boot(&s, &h, t);
    let missing = || {
        let mut m = h.state();
        let generation = m.generation;
        m.lines.push(Output {
            generation,
            radio: false,
            line: "WARN : no host interface, AWDL data will be dropped: cannot configure IPv6 on the adapter (error 1168)".into(),
        })
    };
    let count = |op: &str| h.state().ops.iter().filter(|o| *o == op).count();
    let started = count("awdld");
    missing();
    s.tick(t + sec(1));
    h.line("ready on channel 6");
    s.tick(t + sec(2));
    s.tick(t + sec(3));
    assert_eq!((count("repair-ipv6"), count("awdld")), (1, started + 1));
    missing();
    s.tick(t + sec(4));
    assert_eq!(count("repair-ipv6"), 1);
}
#[cfg(test)]
#[test]
fn width_persists_only_for_matching_adapter() {
    let (s,_h,t) = setup(ServiceConfig::default(), ChipKind::Rtl8821);
    s.boot(); // On-demand adapters stay off until a transfer is requested.
    let initial = s.snapshot();
    assert_eq!(initial["supportedWidths"], json!([20,40]));
    assert_eq!(initial["channelWidth"], 0);
    let mut req = json!({"do":"channel-width","width":20,"card":"different"});
    s.dispatch(17,&req,t+sec(2));
    assert_eq!(s.snapshot()["channelWidth"], 0);
    req["card"] = initial["hardwareId"].clone();
    for invalid in [json!(80), json!(-1), json!("40"), json!(4294967316u64)] {
        req["width"] = invalid;
        s.dispatch(17,&req,t+sec(3));
        assert_eq!(s.snapshot()["channelWidth"], 0);
    }
    req["width"] = json!(20);
    s.dispatch(17,&req,t+sec(4));
    assert_eq!(s.snapshot()["channelWidth"], 20);
    let cfg:ServiceConfig = serde_json::from_value(json!(s.lock().config)).unwrap();
    assert_eq!(cfg.channel_widths[initial["hardwareId"].as_str().unwrap()],20);
    req["width"] = json!(0);
    s.dispatch(17,&req,t+sec(5));
    assert!(s.lock().config.channel_widths.is_empty());
}

#[test]
fn width_reaches_on_demand_launch_and_auto_restores_default() {
    let cfg = ServiceConfig { pin_channel: 44, ..Default::default() };
    let (s, h, t) = setup(cfg, ChipKind::Rtl8821);
    s.boot();
    s.tick(t); // Finish the initial hand-back before requesting an on-demand wake.
    let card = s.snapshot()["hardwareId"].clone();
    let set = |width| s.dispatch(1, &json!({"do":"channel-width","card":card,"width":width}), t);
    let width_arg = || h.state().last_launch.as_ref().unwrap().args[2].clone();
    set(20);
    assert!(h.state().last_launch.is_none());
    s.dispatch(1, &json!({"do":"wake"}), t);
    s.tick(t);
    assert_eq!(width_arg(), "20");
    h.line("ready on channel 44");
    s.tick(t + sec(1));
    set(0);
    s.tick(t + sec(2));
    assert_eq!(width_arg(), "40");
}

#[cfg_attr(test, test)]
fn imported_radio_profile() {
    let (s,h,t)=setup(ServiceConfig::default(),ChipKind::Iwx);
    boot(&s,&h,t);
    h.line("ready on channel 6");
    s.tick(t+sec(2));
    let initial=s.snapshot();
    let on=!initial["highThroughput"].as_bool().unwrap();
    let mut req=json!({"do":"radio-profile","card":"wrong","options":{"highThroughput":on,"pinChannel":44}});
    s.dispatch(17,&req,t+sec(3));
    assert_eq!(s.snapshot()["radioSaved"],false);
    req["card"]=initial["hardwareId"].clone();
    req["options"]["pinChannel"]=json!(36);
    s.dispatch(17,&req,t+sec(3));
    assert_eq!(s.snapshot()["radioSaved"],false);
    req["options"]["pinChannel"]=json!(44);
    s.dispatch(17,&req,t+sec(3));
    assert_eq!(s.snapshot()["highThroughput"],on);
    assert_eq!(s.snapshot()["pinChannel"],44);
    s.dispatch(17,&json!({"do":"radio-profile","reset":true}),t+sec(4));
    for k in ["pinChannel","highThroughput","radioSaved"]{assert_eq!(s.snapshot()[k],initial[k]);}
}
#[cfg_attr(test, test)]
fn mcp_channel_trial() {
    let (s,h,t)=setup(ServiceConfig::default(),ChipKind::Iwx);
    boot(&s,&h,t);
    h.line("ready on channel 6");
    s.tick(t+sec(2));
    for ch in [36,149]{
        s.dispatch(17,&json!({"do":"radio-trial","key":"pinChannel","on":ch}),t+sec(3));
        assert_eq!(s.lock().effective_pin(),if ch==149{149}else{0});
    }
    assert_eq!(s.snapshot()["pinChannel"],0);
    assert_eq!(s.snapshot()["radioTrial"]["on"],149);
    assert_eq!(s.lock().launch_config().pin_channel,149);
    s.on_client_disconnect(17);
    assert_eq!(s.lock().effective_pin(),0);
}
#[cfg_attr(test, test)]
fn mcp_radio_trial() {
    for disconnect in [true, false] {
        let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
        boot(&s, &h, t);
        h.line("ready on channel 6");
        s.tick(t + sec(2));
        let baseline = s.lock().config.high_throughput;
        let req = json!({"do":"radio-trial","key":"highThroughput","on":!baseline});
        s.dispatch(17, &req, t + sec(3));
        assert_eq!(s.lock().launch_config().high_throughput, !baseline);
        assert_eq!(s.lock().config.high_throughput, baseline);
        s.on_client_disconnect(18);
        assert!(s.lock().trial.is_some());
        if disconnect { s.on_client_disconnect(17); } else { s.tick(t + sec(124)); }
        assert_eq!(s.lock().launch_config().high_throughput, baseline);
        assert!(s.lock().trial.is_none());
    }
}
#[cfg_attr(test, test)]
fn concurrent() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    assert!(s.lock().rt.down.is_some());
    boot(&s, &h, t);
    assert_eq!(s.lock().rt.down, None);
    h.line("event: bss 11:22:33:44:55:66 6 -42 wpa2-psk 486F6D65");
    h.line(r#"{"event":"bss","ssid":"Home","channel":36,"dbm":-55,"security":"wpa2-psk","bssid":"11:22:33:44:55:77"}"#);
    h.line("event: scan-done");
    s.tick(t + sec(1));
    assert_eq!(s.snapshot()["networks"].as_array().unwrap().len(), 1);
    h.line("ready on channel 6");
    h.line("event: wifi connected");
    s.tick(t + sec(2));
    assert_eq!(s.lock().rt.known.find("Home").unwrap().last_success_ms, 0);
    s.tick(t + sec(23));
    assert!(s.lock().rt.known.find("Home").unwrap().last_success_ms > 0);
    assert!(!s.snapshot().to_string().contains("password"));
    h.line("event: wifi disconnected");
    s.tick(t + sec(24));
    assert_eq!(s.lock().rt.down, Some(t + sec(24)));
    h.state().restore_fail = true;
    s.handle_command(1, &json!({"do":"stop"}));
    s.tick(t + sec(24));
    h.ordered(&[
        "backup",
        "save-ipv4",
        "save-wake",
        "proxy",
        "radio",
        "awdld",
        "scan",
        "kill",
        "station:11:22:33:44:55:77",
        "apply-ipv4",
        "radio",
        "awdld",
        "ping",
        "dns",
        "kill",
        "release",
        "vendor",
        "restore-ipv4",
        "restore-wlan",
        "restart",
        "connect-default",
        "sync-wake",
    ]);
    assert_eq!(s.snapshot()["radio"], "off");
}
#[cfg_attr(test, test)]
fn demand() {
    let (s, h, t) = setup(
        ServiceConfig {
            mode: NetMode::OnDemand,
            quick_release_ondemand: true,
            idle_seconds: 15,
            ..Default::default()
        },
        ChipKind::Iwx,
    );
    s.boot();
    s.tick(t);
    let wake = json!({"do":"wake","fromBle":true});
    s.dispatch(1, &wake, t);
    s.tick(t);
    h.line("ready on channel 6");
    s.tick(t);
    s.dispatch(1, &json!({"do":"transfer-done"}), t);
    s.tick(t + sec(4));
    assert!(h.state().radio);
    s.tick(t + sec(5));
    assert!(!h.state().radio);
    s.dispatch(1, &wake, t + sec(10));
    s.tick(t + sec(10));
    assert!(!h.state().radio);
    s.dispatch(1, &wake, t + sec(42));
    s.tick(t + sec(42));
    h.line("ready on channel 6");
    s.tick(t + sec(42));
    s.tick(t + sec(58));
    assert!(!h.state().radio);
    h.ordered(&[
        "proxy",
        "radio",
        "kill",
        "vendor",
        "restore-radio",
        "proxy",
        "radio",
        "kill",
        "vendor",
    ])
}
#[cfg_attr(test, test)]
fn modes() {
    use NetMode::*;
    assert!(should_resume_after_quit(Concurrent, false));
    assert!(should_resume_after_quit(OnDemand, true));
    assert!(!should_resume_after_quit(Off, true));
    assert!(!should_resume_after_quit(OnDemand, false));
    assert!(!wake_can_start(true, false, true, false, false));
    assert!(wake_can_start(true, true, false, true, true));
    assert!(!wake_can_start(false, false, false, true, false));
    assert!(can_skip_start(false, true, false, true, RadioState::Off));
    assert!(!can_skip_start(true, true, false, true, RadioState::Off));
    assert!(keep_user_wifi_off(Concurrent, true));
    assert!(!keep_user_wifi_off(OnDemand, true));
    assert!(!keep_user_wifi_off(Off, true));
    assert!(can_switch_awdl(Concurrent, Off, true, true, false, true));
    assert!(!can_switch_awdl(Off, OnDemand, true, true, true, false));
    assert!(!awdl_pipe_confirmed(true, true, true, 4, 4));
    assert!(awdl_pipe_confirmed(false, false, true, 4, 5));
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Mt7925);
    h.state().current = Some(WlanNetwork {
        ssid: "Home".into(),
        channel: 36,
        passphrase: Some("password".into()),
        ..Default::default()
    });
    boot(&s, &h, t);
    h.line("client connected");
    h.line("event: wifi connected");
    s.tick(t);
    assert!(s.lock().mode_selection_noop(Concurrent));
    s.handle_command(1, &json!({"do":"mode","mode":"off"}));
    s.tick(t);
    h.line("client gone");
    s.tick(t);
    assert_eq!(s.snapshot()["stationRetained"], true);
    assert!(h.state().radio);
    s.handle_command(1, &json!({"do":"mode","mode":"concurrent"}));
    s.tick(t);
    h.line("client connected");
    s.tick(t);
    assert_eq!(s.snapshot()["stationRetained"], false);
    h.state().busy = true;
    assert_eq!(
        s.handle_command(1, &json!({"do":"client-quit"})),
        [json!({"event":"client-quit"})]
    );
    s.tick(t);
    s.handle_command(2, &json!({"do":"client-open"}));
    s.tick(t + sec(2));
    s.tick(t + sec(3));
    h.ordered(&[
        "stop-awdl",
        "awdld",
        "kill",
        "vendor",
        "vendor",
        "restore-wlan",
        "proxy",
        "radio",
    ]);
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    h.state().current = Some(WlanNetwork {
        ssid: "Campus".into(),
        security: "WPA2-Enterprise".into(),
        ..Default::default()
    });
    s.boot();
    s.tick(t);
    assert_eq!(s.snapshot()["concurrentFallback"], "enterprise");
    assert_eq!(s.snapshot()["effectiveMode"], "ondemand");
    assert!(!h.state().proxy);
    // On demand, the hand-back returns to the network Windows was on (#473).
    s.tick(t);
    s.handle_command(1, &json!({"do":"wake"}));
    s.tick(t + sec(1));
    h.line("ready on channel 6");
    s.tick(t + sec(2));
    assert!(h.state().proxy);
    s.tick(t + sec(200));
    s.tick(t + sec(201));
    assert!(!h.state().proxy);
    h.ordered(&["prefer Campus", "connect-default"]);
}
/// The periodic "wifi: connected, ..." statistics must not read as a lost connection:
/// in 3.0.5-alpha they did, and the service scanned, joined again and restarted the radio
/// about every 40 s.
#[cfg_attr(test, test)]
fn wifi_statistics_keep_the_connection() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    h.state().current = Some(WlanNetwork {
        ssid: "Home".into(),
        security: "WPA2-Personal".into(),
        passphrase: Some("password".into()),
        channel: 36,
        ..Default::default()
    });
    s.boot();
    s.tick(t);
    h.line("ready on channel 6");
    h.line("event: wifi connected");
    s.tick(t + sec(1));
    assert_eq!(s.snapshot()["wifi"], "connected");
    let generation = h.state().generation;
    for n in (6..180).step_by(5) {
        h.line("wifi: connected, 1352 packets in, 1450 out; frames to the AP 1457 submitted");
        s.tick(t + sec(n));
        assert_eq!(s.snapshot()["wifi"], "connected");
    }
    let m = h.state();
    assert_eq!(m.generation, generation);
    assert!(!m.ops.iter().any(|o| o.starts_with("scan")), "{:?}", m.ops)
}
#[cfg_attr(test, test)]
fn watchdog() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    boot(&s, &h, t);
    h.line(r#"{"event":"stats","rx":0}"#);
    s.tick(t);
    h.line(r#"{"event":"stats","rx":0}"#);
    s.tick(t + sec(61));
    assert_eq!(s.snapshot()["deaf"], true);
    h.line("event: peer-sequence 3 6,44,149");
    h.line("event: peer-channel 44");
    s.tick(t + sec(62));
    h.line("ready on channel 44");
    s.tick(t + sec(63));
    s.tick(t + sec(154));
    assert_eq!(s.snapshot()["channel"], 6);
    h.line("ready on channel 44");
    for n in [155, 171, 172, 188] {
        if n == 172 {
            h.line("ready on channel 44")
        }
        h.line("tx: 50 submitted, 0 done, 0 failed");
        s.tick(t + sec(n))
    }
    assert_eq!(s.snapshot()["channel"], 6);
    h.line("ready on channel 6");
    s.tick(t + sec(189));
    h.state().radio = false;
    s.tick(t + sec(190));
    assert_eq!(s.snapshot()["radio"], "error");
    s.tick(t + sec(194));
    assert!(!h.state().radio);
    s.tick(t + sec(195));
    assert!(h.state().radio);
    h.line(r#"{"event":"fault","kind":"off_bus","detail":"off bus"}"#);
    s.tick(t + sec(196));
    assert!(s.lock().config.card_off_bus);
    assert!(!h.state().ops.contains(&"vendor".into()));
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    boot(&s, &h, t);
    h.line("firmware/DMA error: failed");
    s.tick(t + sec(1));
    assert!(s.lock().rt.hold);
    assert!(!h.state().proxy);
    s.handle_command(1, &json!({"do":"wake","retry":true}));
    s.tick(t + sec(2));
    assert!(h.state().proxy);
}
#[cfg_attr(test, test)]
fn commands() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    boot(&s, &h, t);
    let send = |cmd| s.dispatch(1, &cmd, t);
    let cards = send(json!({"do":"cards"}));
    assert!(cards[0]["models"][0]["vendor"].is_string());
    assert!(cards[0]["candidates"][0]["hw"].is_string());
    assert_eq!(
        send(json!({"do":"card-manual","hw":"bad"}))[0]["error"],
        "this model does not fit this card"
    );
    send(json!({"do":"panel-visible","on":true}));
    assert!(s.lock().visible_panels.contains(&1));
    s.on_client_disconnect(1);
    assert!(s.lock().visible_panels.is_empty());
    send(json!({"do":"wifi-disconnect"}));
    s.tick(t);
    h.line("ready on channel 6");
    s.tick(t);
    send(json!({"do":"wifi-scan","ssid":"Cafe"}));
    s.tick(t);
    h.line("event: bss 01:02:03:04:05:06 6 -55 wpa2-psk 43616665");
    h.line("event: scan-done");
    s.tick(t);
    assert_ne!(
        send(json!({"do":"wifi-connect","ssid":"Cafe","password":"a\nbad"}))[0]["error"],
        ""
    );
    assert_eq!(
        send(json!({"do":"wifi-connect","ssid":"Cafe","password":"password","hidden":true}))[0],
        json!({"event":"wifi-connect","ssid":"Cafe","error":""})
    );
    send(json!({"do":"wifi-auto","ssid":"Cafe","on":false}));
    assert_eq!(s.snapshot()["known"][0]["auto"], false);
    send(json!({"do":"wifi-forget","ssid":"Cafe"}));
    assert!(s.lock().rt.user_off);
    for opt in [
        "fast-unlock",
        "coex-plan",
        "high-throughput",
        "data-plane-accel",
        "station-wifi6",
        "quick-release-ondemand",
        "keep-windows-mac",
    ] {
        send(json!({"do":opt,"on":opt!="keep-windows-mac"}));
    }
    send(json!({"do":"pin-channel","channel":44}));
    send(json!({"do":"idle-seconds","seconds":9999}));
    let v = send(json!({"do":"status"}));
    assert_eq!(v[0]["idleSeconds"], 600);
    assert_eq!(v[0]["pinChannel"], 44);
    assert_eq!(v[0]["keepWindowsMac"], false);
    assert_eq!(v[0]["stationWifi6"], true);
    for (command,key) in [
        ("data-plane-accel","dataPlaneAccel"),
        ("station-wifi6","stationWifi6"),
        ("coex-plan","coexPlan"),
        ("fast-unlock","fastUnlock"),
        ("high-throughput","highThroughput"),
    ] {
        assert_eq!(v[0][key], true, "{command}");
        send(json!({"do":command,"on":false}));
        assert_eq!(send(json!({"do":"status"}))[0][key],false,"{command}");
    }
    for channel in [6,44,149,0] {
        send(json!({"do":"pin-channel","channel":channel}));
        assert_eq!(send(json!({"do":"status"}))[0]["pinChannel"],channel);
    }
    s.shutdown();
    assert!(!h.state().radio)
}

#[cfg_attr(test, test)]
fn rtl_fragmented_dma() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Rtl8852);
    s.boot();
    s.tick(t);
    // The RTL profile boots in OnDemand, unlike the Intel mock.
    s.dispatch(1, &json!({"do":"wake"}), t);
    s.tick(t);
    assert!(h.state().last_launch.is_some());
    h.line("devourer [I] PcieTransport: no 2 MiB block is free below 4 GiB; 0 of the 5 other blocks found");
    s.tick(t);
    assert!(s.lock().rt.retry_at.is_none());
    s.lock().rt.retries = 5;
    h.line("devourer [E] PcieTransport: could not get 6 locked 2 MiB blocks within 36 address bits with 1 of them, or as many single pages, below 4 GiB — free memory is too fragmented; try after a reboot");
    s.tick(t + sec(1));
    assert_eq!(s.snapshot()["detail"], crate::control_parser::FRAGMENTED_DMA);
    assert!(s.lock().rt.dma_until.is_some());
    assert!(!h.state().proxy);
}

#[cfg_attr(test, test)]
fn retry_and_cancel() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    boot(&s, &h, t);
    let old = h.state().generation;
    h.state().awdl = false;
    s.tick(t + sec(1));
    assert_eq!(s.snapshot()["radio"], "error");
    s.dispatch(1, &json!({"do":"wake","fromBle":true}), t + sec(2));
    s.tick(t + sec(2));
    assert_eq!(h.state().generation, old);
    s.tick(t + sec(6));
    assert!(h.state().generation > old);
    h.state().lines.push(Output {
        generation: old,
        radio: true,
        line: "ready on channel 149".into(),
    });
    s.tick(t + sec(7));
    assert_eq!(s.snapshot()["radio"], "starting");
    let mut now = t + sec(8);
    for delay in [10, 20, 30, 30] {
        h.line("bring-up failed: out of DMA memory");
        s.tick(now);
        assert_eq!(s.lock().rt.retry_at, Some(now + sec(delay)));
        now += sec(delay);
        s.tick(now);
        now += sec(1)
    }
    h.line("bring-up failed: DMA memory below 4 GiB: only 123 pages");
    s.tick(now);
    assert!(s.lock().rt.dma_until.is_some());
    assert!(!h.state().proxy);
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    h.state().fail_proxy = true;
    s.boot();
    s.tick(t);
    s.tick(t + sec(1));
    assert!(!h.state().radio);
    assert_eq!(s.snapshot()["radio"], "error");
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    s.boot();
    s.handle_command(1, &json!({"do":"mode","mode":"off"}));
    s.tick(t);
    assert!(!h.state().ops.contains(&"proxy".into()));
}
#[cfg_attr(test, test)]
fn manual_join() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Iwx);
    boot(&s, &h, t);
    let connect = json!({"do":"wifi-connect","ssid":"Office","password":"a secret","hidden":true});
    assert_eq!(s.dispatch(1, &connect, t)[0]["error"], "");
    h.line(r#"{"event":"bss","ssid_hex":"4F6666696365","channel":36,"dbm":-50,"security":"wpa3-sae","bssid":"10:00:00:00:00:01"}"#);
    h.line(r#"{"event":"scan","state":"done"}"#);
    s.tick(t);
    h.line("ready on channel 6");
    h.line("event: wifi connected");
    s.tick(t + sec(1));
    h.state().silent = true;
    s.tick(t + sec(23));
    assert_eq!(
        s.lock()
            .rt
            .known
            .find("Office")
            .unwrap()
            .last_manual_success_ms,
        0
    );
    h.state().silent = false;
    s.tick(t + sec(40));
    assert!(
        s.lock()
            .rt
            .known
            .find("Office")
            .unwrap()
            .last_manual_success_ms
            > 0
    );
    h.state().silent = true;
    for i in 1..=4 {
        s.tick(t + sec(40 + 15 * i))
    }
    h.ordered(&["ping", "dns", "rejoin"]);
    h.line("event: wifi failed");
    s.tick(t + sec(101));
    assert_eq!(s.lock().rt.failed.len(), 1);
    s.dispatch(1, &json!({"do":"wifi-disconnect"}), t + sec(102));
    s.tick(t + sec(102));
    assert!(s.snapshot()["stationTapId"].is_null());
}
#[cfg_attr(test, test)]
fn control_contract() {
    let (s, h, t) = setup(
        ServiceConfig {
            mode: NetMode::OnDemand,
            quick_release_ondemand: true,
            ..Default::default()
        },
        ChipKind::Iwx,
    );
    s.boot();
    s.tick(t);
    let send = |cmd| s.dispatch(1, &cmd, t);
    send(json!({"do":"wake"}));
    s.tick(t);
    h.line("ready on channel 6");
    s.tick(t);
    send(json!({"do":"transfer-done"}));
    send(json!({"do":"touch"}));
    s.tick(t + sec(6));
    assert!(h.state().radio);
    send(json!({"do":"idle-seconds","seconds":-1}));
    assert_eq!(s.snapshot()["idleSeconds"], 15);
    send(json!({"do":"panel-visible","visible":true}));
    s.tick(t + sec(20));
    assert!(h.state().radio);
    send(json!({"do":"panel-visible","on":false}));
    send(json!({"do":"client-quit"}));
    send(json!({"do":"wake","retry":true}));
    assert!(s.lock().config.paused_after_quit);
    send(json!({"do":"client-open"}));
    send(json!({"do":"wake"}));
    s.tick(t + sec(21));
    s.tick(t + sec(22));
    h.ordered(&["proxy", "kill", "vendor", "proxy"]);
    let reply = send(json!({"do":"card-manual","hw":r"PCI\VEN_14C3&DEV_7961","model":"mt7922"}));
    assert_eq!(reply[0], json!({"event":"card-manual","error":""}));
    assert_eq!(s.snapshot()["manualModel"], "mt7922");
    let snapshot = s.snapshot();
    assert_eq!(snapshot["channelWidth"], 0);
    assert_eq!(snapshot["supportedWidths"], json!([20, 40, 80]));
    let expected="event radio mode modeChanging stationRetained effectiveMode channel country fastUnlock coexPlan pinChannel supportedWidths channelWidth highThroughput dataPlaneAccel stationWifi6 radioSaved radioTrial supportedOptions keepWindowsMac quickReleaseOnDemand idleSeconds card hardwareId manualCard manualModel wifi stationTapId detail deaf ssid scanning wifiError concurrentFallback networks known";
    assert_eq!(
        snapshot.as_object().unwrap().len(),
        expected.split_whitespace().count()
    );
    for key in expected.split_whitespace() {
        assert!(snapshot.get(key).is_some(), "{key}")
    }
}
#[cfg_attr(test, test)]
fn sleep_and_wake() {
    let cfg = |off_bus| ServiceConfig {
        mode: if off_bus {
            NetMode::Off
        } else {
            NetMode::Concurrent
        },
        card_off_bus: off_bus,
        ..Default::default()
    };
    let launches = |h: &MockHardwareBackend| {
        let m = h.state();
        m.ops.iter().filter(|o| *o == "radio").count()
    };
    let (s, h, t) = setup(cfg(false), ChipKind::Iwx);
    boot(&s, &h, t);
    let before = launches(&h);
    s.tick(t + sec(1));
    assert_eq!(launches(&h), before);
    // Started before the sleep: once, however many times Windows reports it.
    s.woke(t + sec(10));
    s.tick(t + sec(11));
    assert_eq!(launches(&h), before + 1);
    s.woke(t + sec(12));
    s.tick(t + sec(13));
    assert_eq!(launches(&h), before + 1);

    // Off and healthy: nothing to do. Off the bus: look at the card again.
    let (s, h, t) = setup(cfg(true), ChipKind::Iwx);
    h.state().proxy = true;
    s.lock().rt.vendor_returned = true;
    s.woke(t);
    s.tick(t);
    h.ordered(&["probe-off-bus"]);
    s.lock().config.card_off_bus = false;
    let quiet = h.state().ops.len();
    s.woke(t + sec(1));
    s.tick(t + sec(1));
    assert!(!h.state().ops[quiet..].iter().any(|o| o == "kill"));
}
/// Sleep wiped the MT7922: the radio cannot reset it and the Windows driver fails
/// with Code 10 until the device is restarted (#474).
fn sleep_wipes_the_card() {
    for (code10, works) in [(0, true), (1, true), (2, true), (3, false)] {
        let (s, h, t) = setup(
            ServiceConfig {
                mode: NetMode::Concurrent,
                ..Default::default()
            },
            ChipKind::Mt792x,
        );
        boot(&s, &h, t);
        {
            let mut m = h.state();
            m.dirty = true;
            m.code10 = code10;
            m.ops.clear();
        }
        s.woke(t + sec(10));
        s.tick(t + sec(11));
        s.tick(t + sec(12));
        s.tick(t + sec(13));
        h.ordered(&["kill", "vendor", "restart"]);
        let restored = h.state().ops.iter().any(|o| o == "restore-wlan");
        assert_eq!(restored, works, "code10={code10}");
        assert_eq!(s.lock().rt.unclean, !works, "code10={code10}");
    }
}
#[cfg(test)]
#[test]
fn failed_vendor_start_never_claims_handback_or_reclaims_on_passive_wake() {
    for dirty in [false, true] {
        let (s, h, t) = setup(
            ServiceConfig { mode: NetMode::Concurrent, ..Default::default() },
            ChipKind::Mt792x,
        );
        boot(&s, &h, t);
        {
            let mut m = h.state();
            m.dirty = dirty;
            m.code10 = 10;
            m.bind_succeeds_but_stopped = true;
            m.ops.clear();
        }
        s.dispatch(1, &json!({"do": "mode", "mode": "off"}), t + sec(10));
        s.tick(t + sec(11));
        {
            let st = s.lock();
            assert_eq!(st.state, RadioState::Error);
            assert!(st.detail.contains("Code 10"));
            assert!(st.rt.hold && st.rt.retry_at.is_none());
            assert!(!st.rt.vendor_returned);
            assert!(!wake_can_start(false, st.rt.hold, false, false, false));
            assert!(wake_can_start(true, st.rt.hold, false, false, false));
        }
        s.tick(t + sec(120));
        let m = h.state();
        assert_eq!(m.ops.iter().filter(|op| *op == "restart").count(), if dirty { 1 } else { 2 });
        assert!(!m.ops.iter().any(|op| op == "restore-wlan" || op == "proxy"));
    }
}

/// MT7922/RZ616 can hit Code 10 on hand-back even when the radio stopped cleanly (#598):
/// hand_back must still restart the device so Windows Wi-Fi recovers.
#[cfg_attr(test, test)]
fn clean_handback_code10_restarts_device() {
    for (code10, works) in [(1, true), (2, true), (3, false)] {
        let (s, h, t) = setup(
            ServiceConfig {
                mode: NetMode::Concurrent,
                ..Default::default()
            },
            ChipKind::Mt792x,
        );
        boot(&s, &h, t);
        {
            let mut m = h.state();
            m.dirty = false;
            m.code10 = code10;
            m.ops.clear();
        }
        s.dispatch(1, &json!({"do": "mode", "mode": "off"}), t + sec(10));
        s.tick(t + sec(11));
        h.ordered(&["vendor", "restart"]);
        let restored = h.state().ops.iter().any(|o| o == "restore-wlan");
        assert_eq!(restored, works, "code10={code10}");
    }
}
/// AX201 SoF/HR2: 7A70 starts at 80 MHz and persists 20 MHz only if 5 GHz TX
/// actually stalls (#478), while 7AF0 still starts at 20 MHz and explicit false stays 80 MHz.
#[cfg_attr(test, test)]
fn ax201_sof_7a70_adaptive_width() {
    let width_of = |h: &MockHardwareBackend| {
        h.state()
            .last_launch
            .as_ref()
            .unwrap()
            .args
            .windows(2)
            .find(|w| w[0] == "--width")
            .unwrap()[1]
            .clone()
    };

    // a. 7A70 with None launches on channel 149 at 80 MHz
    let cfg = ServiceConfig {
        start_channel: 149,
        ..Default::default()
    };
    let h = Arc::new(MockHardwareBackend::with_profile(
        crate::card_catalog::ax201_sof_hr_7a70_profile(),
    ));
    let s = Supervisor::with_backend(cfg, &RadioPluginHost::default(), h.clone());
    let t = Instant::now();
    s.boot();
    s.tick(t);
    h.line(r#"{"v":1,"event":"ready","channel":149}"#);
    s.tick(t);
    assert_eq!(width_of(&h), "80");
    assert_eq!(s.lock().config.ax201_sof_narrow_149, None);

    // b. 5 GHz TX stall on 7A70 persists Some(true) and relaunches on 149 at 20 MHz
    h.line("tx: 50 submitted, 0 done, 0 failed");
    s.tick(t + sec(1));
    h.line("tx: 50 submitted, 0 done, 0 failed");
    s.tick(t + sec(17));
    assert_eq!(s.lock().config.ax201_sof_narrow_149, Some(true));
    assert_eq!(s.snapshot()["channel"], 149);
    assert_eq!(width_of(&h), "20");

    // c. 7AF0 with None still launches on channel 149 at 20 MHz
    let cfg_7af0 = ServiceConfig {
        start_channel: 149,
        ..Default::default()
    };
    let h_7af0 = Arc::new(MockHardwareBackend::with_profile(
        crate::card_catalog::ax201_sof_hr_profile(),
    ));
    let s_7af0 = Supervisor::with_backend(cfg_7af0, &RadioPluginHost::default(), h_7af0.clone());
    s_7af0.boot();
    s_7af0.tick(t);
    assert_eq!(width_of(&h_7af0), "20");

    // d. Explicit Some(false) on 7A70 is never overridden on stall
    let cfg_false = ServiceConfig {
        start_channel: 149,
        ax201_sof_narrow_149: Some(false),
        ..Default::default()
    };
    let h_false = Arc::new(MockHardwareBackend::with_profile(
        crate::card_catalog::ax201_sof_hr_7a70_profile(),
    ));
    let s_false = Supervisor::with_backend(cfg_false, &RadioPluginHost::default(), h_false.clone());
    s_false.boot();
    s_false.tick(t);
    h_false.line(r#"{"v":1,"event":"ready","channel":149}"#);
    s_false.tick(t);
    assert_eq!(width_of(&h_false), "80");
    h_false.line("tx: 50 submitted, 0 done, 0 failed");
    s_false.tick(t + sec(1));
    h_false.line("tx: 50 submitted, 0 done, 0 failed");
    s_false.tick(t + sec(17));
    assert_eq!(s_false.lock().config.ax201_sof_narrow_149, Some(false));
    assert_eq!(width_of(&h_false), "80");
}
#[cfg_attr(test, test)]
fn hold_radio_blocks_ondemand_wake_until_released_or_disconnected() {
    let (s, h, t) = setup(
        ServiceConfig {
            mode: NetMode::OnDemand,
            ..Default::default()
        },
        ChipKind::Iwx,
    );
    s.boot();
    s.tick(t);

    s.dispatch(7, &json!({"do":"hold-radio","on":true}), t);
    s.dispatch(7, &json!({"do":"wake"}), t);
    s.tick(t);
    assert!(!h.state().radio);

    s.dispatch(7, &json!({"do":"hold-radio","on":false}), t);
    s.dispatch(7, &json!({"do":"wake"}), t + sec(1));
    s.tick(t + sec(1));
    assert!(h.state().radio);
    h.line("ready on channel 6");
    s.tick(t + sec(1));

    // Holding while OnDemand radio is active returns the card, and disconnect clears the hold.
    s.dispatch(9, &json!({"do":"hold-radio","on":true}), t + sec(2));
    s.tick(t + sec(2));
    assert!(!h.state().radio);
    s.on_client_disconnect(9);
    s.dispatch(7, &json!({"do":"wake"}), t + sec(3));
    s.tick(t + sec(3));
    assert!(h.state().radio);
}
#[cfg_attr(test, test)]
fn mt7925_skips_auto_scans_without_auto_connect_networks() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Mt7925);
    h.state().no_auto_saved = true;
    boot(&s, &h, t);
    // Without any auto_connect saved network, MT7925 must never fire periodic 10 s
    // full-band scans that break AWDL transfers every 40 s.
    for sec_off in [25, 45, 75, 115, 165, 225] {
        s.tick(t + sec(sec_off));
    }
    assert!(
        !h.state().ops.iter().any(|o| o.starts_with("scan")),
        "unexpected background scan without auto_connect networks: {:?}",
        h.state().ops
    );
    // Explicit UI Wi-Fi scan still sends a foreground "scan".
    s.dispatch(1, &json!({"do":"wifi-scan"}), t + sec(230));
    s.tick(t + sec(230));
    assert!(
        h.state().ops.iter().any(|o| o == "scan"),
        "manual wifi-scan should send foreground scan: {:?}",
        h.state().ops
    );
}
#[cfg_attr(test, test)]
fn mt7925_background_scan_uses_scan_bg_and_backs_off_after_airdrop_yield() {
    let (s, h, t) = setup(ServiceConfig::default(), ChipKind::Mt7925);
    boot(&s, &h, t);
    // Boot queued an initial background scan because "Home" has auto_connect=true;
    // MT7925 must use "scan-bg" so the radio can yield to AirDrop.
    assert!(
        h.state().ops.iter().any(|o| o == "scan-bg"),
        "expected scan-bg on MT7925: {:?}",
        h.state().ops
    );
    h.line("event: scan-interrupted air-drop");
    s.tick(t + sec(1));
    assert_eq!(s.snapshot()["scanning"], false);
    h.state().ops.clear();

    // Immediately after an air-drop yield (and while AirDrop traffic keeps last_use
    // fresh), the watchdog must NOT spam another scan on the next ticks.
    s.tick(t + sec(2));
    s.tick(t + sec(25));
    assert!(
        !h.state().ops.iter().any(|o| o.starts_with("scan")),
        "scan re-fired too soon after scan-interrupted: {:?}",
        h.state().ops
    );

    // Keep AirDrop active across the 30 s window via unicast rx stats.
    h.line("rx: 100 frames, 10 awdl, 5 addressed to us");
    s.tick(t + sec(35));
    h.line("rx: 200 frames, 20 awdl, 50 addressed to us");
    s.tick(t + sec(40));
    assert!(
        !h.state().ops.iter().any(|o| o.starts_with("scan")),
        "background scan fired during active AirDrop transfer: {:?}",
        h.state().ops
    );

    // Once quiet for >10 s and past the 30 s delay, a backed-off "scan-bg" is allowed
    // and advances slow_scans so the next automatic scan waits 60 s instead of 30 s.
    s.tick(t + sec(55));
    assert!(
        h.state().ops.iter().any(|o| o == "scan-bg"),
        "expected scan-bg once AirDrop went idle: {:?}",
        h.state().ops
    );
    assert!(
        !h.state().ops.iter().any(|o| o == "scan"),
        "automatic MT7925 scan must never send foreground scan: {:?}",
        h.state().ops
    );
    h.line("event: scan-interrupted air-drop");
    s.tick(t + sec(56));
    h.state().ops.clear();
    // 40 s later is past 30 s but still inside the 60 s backoff window: must not scan.
    s.tick(t + sec(96));
    assert!(
        !h.state().ops.iter().any(|o| o.starts_with("scan")),
        "scan fired before 60 s slow_scan backoff expired: {:?}",
        h.state().ops
    );
    // An explicit connect right after scan-interrupted must not treat the interrupted
    // scan as fresh results; it should trigger a foreground scan.
    s.dispatch(1, &json!({"do":"wifi-connect","ssid":"Home"}), t + sec(97));
    s.tick(t + sec(97));
    assert!(
        h.state().ops.iter().any(|o| o.starts_with("scan ") || o == "scan"),
        "explicit connect after scan-interrupted should run foreground scan: {:?}",
        h.state().ops
    );
}
pub fn selftest() {
    mt7925_skips_auto_scans_without_auto_connect_networks();
    mt7925_background_scan_uses_scan_bg_and_backs_off_after_airdrop_yield();
    ax201_sof_7a70_adaptive_width();
    hold_radio_blocks_ondemand_wake_until_released_or_disconnected();
    sleep_and_wake();
    sleep_wipes_the_card();
    awdl_ipv6_is_mended_once();
    concurrent();
    demand();
    modes();
    watchdog();
    wifi_statistics_keep_the_connection();
    commands();
    manual_join();
    rtl_fragmented_dma();
    retry_and_cancel();
    control_contract()
}
