// SPDX-License-Identifier: GPL-2.0-only
use super::*;
use crate::{
    known_networks::dpapi,
    process_runner::{self as runner, DaemonChild},
    station_dns::StationDns,
    storage, tap_mac, tap_net, wlan, wlan_backup, wlan_ipv4, wlan_wake,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
};
/// High enough that Wintun's default automatic metric (5) cannot hijack IPv4/IPv6
/// multicast routes and break Bonjour/mDNSResponder; AirDrop binds awdl0 explicitly.
const AWDL_METRIC: u32 = 9999;

fn awdl_metric_args(family: &str, name: &str) -> [String; 6] {
    [
        "interface".into(),
        family.into(),
        "set".into(),
        "interface".into(),
        name.into(),
        format!("metric={AWDL_METRIC}"),
    ]
}

fn set_awdl_metric(name: &str) -> std::result::Result<(), String> {
    let netsh = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join(r"System32\netsh.exe");
    let mut errors = Vec::new();
    for family in ["ipv4", "ipv6"] {
        let mut cmd = std::process::Command::new(&netsh);
        cmd.args(awdl_metric_args(family, name));
        if let Err(e) = storage::run(cmd, 10) {
            errors.push(format!("{family}: {e}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}
#[derive(Default)]
struct Children {
    radio: Option<DaemonChild>,
    awdl: Option<DaemonChild>,
}
pub struct WindowsHardwareBackend {
    plugins: Vec<AdapterProfile>,
    data: PathBuf,
    root: PathBuf,
    dns: StationDns,
    children: Mutex<Children>,
    sender: mpsc::SyncSender<Output>,
    receiver: Mutex<mpsc::Receiver<Output>>,
    scanning: Arc<AtomicBool>,
    awdl_gen: Arc<AtomicU64>,
    initialized: AtomicBool,
}
fn block<T>(f: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Handle::current().block_on(f)
}
impl WindowsHardwareBackend {
    pub fn new(data: PathBuf, plugins: Vec<AdapterProfile>) -> Self {
        let (sender, receiver) = mpsc::sync_channel(4096);
        Self {
            plugins,
            data,
            root: std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .to_owned(),
            dns: Default::default(),
            children: Default::default(),
            sender,
            receiver: Mutex::new(receiver),
            scanning: Default::default(),
            awdl_gen: Default::default(),
            initialized: AtomicBool::new(false),
        }
    }
    fn spawn(
        &self,
        exe: &Path,
        args: Vec<String>,
        generation: u64,
        radio: bool,
    ) -> Result<DaemonChild> {
        let tx = self.sender.clone();
        let scan = self.scanning.clone();
        DaemonChild::spawn(exe, args, move |line| {
            if radio {
                let text = crate::control_parser::normalize_radio_line(&line);
                if text.starts_with('{') {
                    if let Ok(v) = serde_json::from_str::<Value>(text) {
                        if v["event"] == "scan" && v["state"].is_string() {
                            scan.store(v["state"] == "started", Ordering::Release)
                        }
                    }
                }
                if text.starts_with("event: scan-") {
                    scan.store(text.starts_with("event: scan-started"), Ordering::Release)
                }
            }
            let _ = tx.try_send(Output {
                generation,
                radio,
                line,
            });
        })
        .map_err(|e| format!("{}: {e}", exe.display()))
    }
    fn bind(&self, c: &CardInfo, inf: &Path, proxy: bool) -> Result<()> {
        if card::pending_bind(&c.hardware_id).is_some() {
            return Err("driver bind pending".into());
        }
        let path = inf.to_str().ok_or("invalid INF")?;
        card::bind(&c.hardware_id, path, None).map_err(|e| e.to_string())?;
        for _ in 0..if proxy { 300 } else { 50 } {
            let observed = self.find(Some(&c.instance_id));
            if if proxy {
                observed.is_some_and(|o| o.started && card::taken_by_our_proxy(&o))
            } else {
                card::vendor_driver_started(observed.as_ref(), &c.instance_id, path)
            } {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100))
        }
        Err("driver did not start".into())
    }
    fn cleanup(&self) {
        let dir = self.data.join("run");
        if storage::check(&dir).is_ok() {
            let _ = fs::remove_file(dir.join("sta.conf"));
        }
    }
}
// A router may rate-limit ICMP while traffic keeps flowing through the
// station TAP. Require both Windows' per-interface Internet hint and a
// reachable IPv4 neighbour on this exact interface. Neither the host-wide
// Internet status nor a stale ARP entry is sufficient. No extra packets.
fn station_path_online(a: &Adapter, gateway: std::net::Ipv4Addr) -> bool {
    use windows_sys::Win32::{
        NetworkManagement::IpHelper::{
            ConvertInterfaceGuidToLuid, ConvertInterfaceLuidToIndex, GetIpNetEntry2,
            GetNetworkConnectivityHintForInterface, MIB_IPNET_ROW2,
        },
        Networking::WinSock::{AF_INET, NL_NETWORK_CONNECTIVITY_HINT},
    };

    if a.index == 0 || a.id.is_nil() || a.pair().map(|(_, dst)| dst) != Some(gateway) {
        return false;
    }
    let guid = windows_sys::core::GUID::from_u128(a.id.as_u128());
    // SAFETY: these SDK records have zero-valid fields. Both queries write
    // only to live stack records. Read the IPv4 union arm only for AF_INET.
    unsafe {
        let mut row: MIB_IPNET_ROW2 = std::mem::zeroed();
        let mut hint: NL_NETWORK_CONNECTIVITY_HINT = std::mem::zeroed();
        let mut index = 0;
        if ConvertInterfaceGuidToLuid(&guid, &mut row.InterfaceLuid) != 0
            || ConvertInterfaceLuidToIndex(&row.InterfaceLuid, &mut index) != 0
            || index != a.index
        {
            return false;
        }
        row.Address.Ipv4.sin_family = AF_INET;
        row.Address.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(gateway.octets());
        GetNetworkConnectivityHintForInterface(index, &mut hint) == 0
            && GetIpNetEntry2(&mut row) == 0
            && row.InterfaceIndex == index
            && station_path_matches(hint.ConnectivityLevel, row.State)
    }
}

fn station_path_matches(internet: i32, neighbour: i32) -> bool {
    use windows_sys::Win32::Networking::WinSock::{
        NetworkConnectivityLevelHintInternetAccess, NlnsReachable,
    };
    internet == NetworkConnectivityLevelHintInternetAccess && neighbour == NlnsReachable
}

impl HardwareBackend for WindowsHardwareBackend {
    fn bind_pending(&self, c: &CardInfo) -> bool {
        card::pending_bind(&c.hardware_id).is_some()
    }
    fn background(&self, job: Box<dyn FnOnce() + Send>) -> Option<std::thread::JoinHandle<()>> {
        Some(std::thread::spawn(job))
    }
    fn repair_awdl_ipv6(&self) -> crate::awdl_ipv6::Ipv6 {
        crate::awdl_ipv6::repair()
    }
    fn still_off_bus(&self, c: &CardInfo) -> bool {
        if c.profile.chip != crate::card_catalog::ChipKind::Mt792x {
            return true;
        }
        let mut cmd = std::process::Command::new(
            self.root
                .join("radio")
                .join(radio_backends::chip_exe_name(c.profile.chip)),
        );
        cmd.arg("--probe");
        storage::run(cmd, 8).map_or(true, |s| s.contains("the card stopped answering on PCIe"))
    }
    fn initialize(&self) -> Result<()> {
        storage::secure_dir(&self.data).map_err(|e| e.to_string())?;
        self.initialized.store(true, Ordering::Release);
        self.cleanup();
        Ok(())
    }
    fn known(&self) -> KnownNetworks {
        KnownNetworks::load(&self.data, dpapi)
    }
    fn persist(&self, c: &ServiceConfig) {
        if !self.initialized.load(Ordering::Acquire) {
            return;
        }
        // Keep the Windows service's PascalCase property names, including the OnDemand acronym.
        fn upper(v: &mut Value) {
            if let Some(o) = v.as_object_mut() {
                for (mut k, v) in std::mem::take(o) {
                    if k == "quickReleaseOndemand" {
                        k = "quickReleaseOnDemand".into()
                    }
                    if let Some(ch) = k.get_mut(..1) {
                        ch.make_ascii_uppercase()
                    }
                    o.insert(k, v);
                }
            }
        }
        let mut v = json!(c);
        if let Some(m) = v["unsupportedNetworks"].as_object_mut() {
            for item in m.values_mut() {
                upper(item)
            }
        }
        upper(&mut v);
        v["Mode"] = json!(format!("{:?}", c.mode));
        if let Err(e) = storage::atomic(
            &self.data.join("service.json"),
            &serde_json::to_vec_pretty(&v).unwrap(),
        ) {
            tracing::warn!("save settings: {e}")
        }
    }
    fn find(&self, id: Option<&str>) -> Option<CardInfo> {
        card::find_with_plugins(id, &self.plugins)
    }
    fn candidates(&self) -> Vec<CardCandidate> {
        card::candidates()
    }
    fn manual(&self, hw: &str, model: &str) {
        card::set_manual_selection(hw, model)
    }
    fn native(&self, c: &CardInfo) -> Native {
        let id = c.network_interface_id;
        let (current, current_denied) = id.map_or((None, false), |i| {
            for _ in 0..12 {
                if !wlan::is_connecting(Some(i)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250))
            }
            wlan::current_with_access(true, Some(i))
        });
        Native {
            current,
            current_denied,
            // Only the live Windows link is supported by the RTL station.
            saved: if c.profile.requires_fixed_station() {
                Vec::new()
            } else {
                id.map(wlan::saved_profiles).unwrap_or_default()
            },
            mac: id.and_then(tap_mac::windows_wifi_mac),
            radio: id.and_then(wlan::software_radio_enabled),
        }
    }
    fn current_link(&self, c: &CardInfo) -> Option<WlanNetwork> {
        wlan::current(false, Some(c.network_interface_id?))
    }
    fn native_ipv4_ready(&self, id: Uuid) -> bool {
        wlan::ipv4_ready(id)
    }
    fn wired(&self) -> bool {
        wlan::wired_up()
    }
    fn backup(&self, c: &CardInfo) -> Result<()> {
        if let Some(id) = c.network_interface_id {
            if wlan::interfaces().iter().any(|i| i.0 == id) {
                wlan_backup::restore(&self.data, id, &c.instance_id, None, &|| false)
                    .map_err(|e| e.to_string())?;
                wlan_backup::save(&self.data, id, &c.instance_id).map_err(|e| e.to_string())?;
                wlan_ipv4::save(&self.data, id).map_err(|e| e.to_string())?;
            }
        }
        wlan_wake::save(&self.data, &c.instance_id, &wlan_wake::Cim);
        Ok(())
    }
    fn bind_proxy(&self, c: &CardInfo) -> Result<()> {
        let name = &c.profile.proxy_inf_name;
        if name.is_empty() {
            return Ok(());
        }
        if Path::new(name).file_name() != Some(std::ffi::OsStr::new(name)) {
            return Err("invalid proxy INF".into());
        }
        self.bind(c, &self.root.join("driver").join(name), true)
    }
    fn bind_vendor(&self, c: &CardInfo, inf: &str) -> Result<()> {
        let root =
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("missing SystemRoot")?).join("INF");
        let mut p = PathBuf::from(inf);
        if !p.is_file() {
            p = card::find_vendor_inf_in_store(&c.profile).into()
        }
        if !p.parent().is_some_and(|d| {
            d.to_string_lossy()
                .eq_ignore_ascii_case(&root.to_string_lossy())
        }) || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("inf"))
            || storage::check(&p).is_err()
        {
            return Err("no safe Windows vendor INF".into());
        }
        let raw = fs::read(&p).map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&raw)
            .replace('\0', "")
            .to_ascii_lowercase();
        if text.contains(&c.profile.proxy_inf_stem().to_ascii_lowercase()) {
            return Err("refusing proxy as vendor INF".into());
        }
        self.bind(c, &p, false)
    }
    fn vendor_running(&self, c: &CardInfo) -> bool {
        for _ in 0..50 {
            if self
                .find(Some(&c.instance_id))
                .is_some_and(|o| {
                    o.instance_id.eq_ignore_ascii_case(&c.instance_id)
                        && o.started && o.problem == 0 && !card::bound_to_our_proxy(&o)
                })
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100))
        }
        false
    }
    fn restart(&self, c: &CardInfo) -> bool {
        card::pending_bind(&c.hardware_id).is_none()
            && card::restart(&c.instance_id).unwrap_or(false)
    }
    fn restore(
        &self,
        c: &CardInfo,
        p: &str,
        r: Option<bool>,
        reconnect: bool,
        cancel: &dyn Fn() -> bool,
    ) -> bool {
        let cfg = ServiceConfig::load(&self.data.join("service.json"));
        let mac = if cfg.hardware_mac_card.eq_ignore_ascii_case(&c.instance_id) {
            cfg.hardware_mac.as_str()
        } else {
            ""
        };
        wlan_backup::restore_and_connect(&self.data, &c.instance_id, p, mac, r, reconnect, cancel)
    }
    fn sync_wake(&self, c: &CardInfo, cancel: &dyn Fn() -> bool) {
        wlan_wake::sync(&self.data, &c.instance_id, &wlan_wake::Cim, cancel)
    }
    fn tap(&self) -> Option<Adapter> {
        tap_net::station_tap_find(None)
    }
    fn station(
        &self,
        t: &Adapter,
        n: &WlanNetwork,
        c: &ServiceConfig,
        instance: &str,
    ) -> Result<String> {
        let m = tap_mac::station_mac(
            &tap_mac::StationMacConfig {
                keep_windows_mac: c.keep_windows_mac,
                windows_mac: c.windows_mac.clone(),
                windows_mac_card: c.windows_mac_card.clone(),
                hardware_mac: c.hardware_mac.clone(),
                hardware_mac_card: c.hardware_mac_card.clone(),
            },
            Some(instance),
        )
        .unwrap_or_default();
        let p = wlan::write_sta_config(
            &self.data,
            n,
            &t.radio_id,
            c.data_plane_accel,
            c.station_wifi6,
            &m,
        )
        .map_err(|e| e.to_string())?;
        wlan_ipv4::apply_to_station(&self.data, t.id);
        Ok(p.to_string_lossy().into_owned())
    }
    fn release(&self, id: Uuid) -> Result<()> {
        tap_net::release_tap_net(id)
    }
    fn has_gateway(&self, id: Uuid) -> bool {
        tap_net::station_tap_has_ipv4_gateway(id)
    }
    fn ping(&self, id: Uuid) -> Gateway {
        let Some((src, dst)) = tap_net::station_tap_find(Some(id)).and_then(|a| a.pair()) else {
            return Gateway::Missing;
        };
        if crate::icmp::ping(src, dst, 1000) {
            Gateway::Alive(dst)
        } else {
            Gateway::Silent(dst)
        }
    }
    fn station_online(&self, id: Uuid, gateway: std::net::Ipv4Addr) -> bool {
        tap_net::station_tap_find(Some(id)).is_some_and(|a| station_path_online(&a, gateway))
    }
    fn dns(&self, id: Uuid, joined: Instant) {
        if let Some(a) = tap_net::station_tap_find(Some(id)) {
            if let Some((src, _)) = a.pair() {
                self.dns.check(&self.data, id, a.name, src, joined)
            }
        }
    }
    fn radio(&self, l: RadioLaunch, g: u64) -> Result<()> {
        let exe = l
            .exe_path
            .map(PathBuf::from)
            .unwrap_or_else(|| self.root.join("radio").join(l.exe_name));
        self.scanning.store(false, Ordering::Release);
        self.children.lock().unwrap_or_else(|e| e.into_inner()).radio = Some(self.spawn(&exe, l.args, g, true)?);
        Ok(())
    }
    fn ensure_firmware(&self, c: &CardInfo) -> Result<()> {
        use crate::card_catalog::ChipKind;
        if matches!(
            c.profile.chip,
            ChipKind::Rtl8852 | ChipKind::Rtl8821 | ChipKind::Rtl8852Usb | ChipKind::Plugin
        ) {
            return Ok(());
        }
        let dev_spec = if let Some(fam) = c.profile.radio_family.as_deref().filter(|s| !s.is_empty()) {
            fam.to_string()
        } else {
            format!("{}:{}", c.profile.vendor_id, c.profile.device_id)
        };
        let fw_dir = self.root.join("radio").join("firmware");
        let engine = self.root.join("nekodrop-engine.exe");
        let cli = self.root.join("nekodrop-cli.exe");
        let (program, prefix): (PathBuf, &[&str]) = if engine.is_file() {
            (engine, &["cli", "fetch-firmware"])
        } else if cli.is_file() {
            (cli, &["fetch-firmware"])
        } else {
            return Ok(());
        };
        let mut cmd = std::process::Command::new(&program);
        cmd.args(prefix)
            .args(["--device", &dev_spec, "--dest"])
            .arg(&fw_dir);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let out = cmd
            .output()
            .map_err(|e| format!("failed to launch firmware fetcher {}: {e}", program.display()))?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("firmware download for {dev_spec} exited with {}", out.status)
            } else {
                err
            })
        }
    }
    fn supports_he80_rx(&self) -> bool {
        runner::probe_awdld_he80_rx(&self.root.join("awdl/awdld.exe"))
    }
    fn awdl(&self, ch: i32, phy: AwdlPhy, single: bool, stable: bool, no_rotation: bool, g: u64) -> Result<()> {
        let exe = self.root.join("awdl/awdld.exe");
        let mut args = vec!["-c".into(), ch.to_string()];
        if phy == AwdlPhy::FixedHe80Rx
            || (phy == AwdlPhy::HighThroughput && runner::probe_awdld_high_throughput(&exe))
        {
            args.extend(phy.flags().iter().map(|v| (*v).to_owned()));
        }
        if single {
            args.extend(["-s".into(), "1".into()])
        }
        if stable && runner::probe_awdld_fixed_address(&exe) {
            args.extend(["-a".into(), runner::stable_awdl_mac().into()])
        }
        if no_rotation && runner::probe_awdld_no_rotation(&exe) {
            args.push("-R".into());
        }
        self.children.lock().unwrap_or_else(|e| e.into_inner()).awdl = Some(self.spawn(&exe, args, g, false)?);
        let token = self.awdl_gen.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        let awdl_gen = self.awdl_gen.clone();
        let tx = self.sender.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            std::thread::sleep(Duration::from_millis(300));
            let mut attempts = 0u32;
            while awdl_gen.load(Ordering::Acquire) == token {
                if let Some(name) = tap_net::awdl_adapter_name() {
                    attempts += 1;
                    let final_attempt = attempts >= 5 || started.elapsed() >= Duration::from_secs(30);
                    match set_awdl_metric(&name) {
                        Ok(()) => return,
                        Err(why) if final_attempt => {
                            if awdl_gen.load(Ordering::Acquire) == token {
                                let _ = tx.try_send(Output {
                                    generation: g,
                                    radio: false,
                                    line: format!("could not set {name} metric={AWDL_METRIC}: {why}"),
                                });
                            }
                            return;
                        }
                        Err(_) => {}
                    }
                } else if started.elapsed() >= Duration::from_secs(30) {
                    if awdl_gen.load(Ordering::Acquire) == token {
                        let _ = tx.try_send(Output {
                            generation: g,
                            radio: false,
                            line: "could not find awdl0 adapter to set metric".into(),
                        });
                    }
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
        Ok(())
    }
    fn stop(&self, t: ChipTraits, only: bool) -> bool {
        self.awdl_gen.fetch_add(1, Ordering::AcqRel);
        let mut children = self.children.lock().unwrap_or_else(|e| e.into_inner());
        let awdl = children.awdl.take();
        let radio = if only { None } else { children.radio.take() };
        drop(children);
        if radio.is_some() && t.finish_scan_before_stop {
            let start = Instant::now();
            while self.scanning.load(Ordering::Acquire) && start.elapsed().as_secs() < 15 {
                std::thread::sleep(Duration::from_millis(100))
            }
        }
        use radio_backends::RadioStop::*;
        let radio_stop = match t.stop {
            QuitCheckExit => runner::RadioStop::QuitCheckExit,
            Quit => runner::RadioStop::Quit,
            ExitsOnPipeClose => runner::RadioStop::ExitsOnPipeClose,
            Kill => runner::RadioStop::Kill,
        };
        let ok = block(runner::kill_daemons(
            radio.as_ref(),
            awdl.as_ref(),
            runner::KillDaemonsOptions {
                radio_stop,
                finish_scan_before_stop: t.finish_scan_before_stop,
                timeout_override: None,
            },
        ));
        if !only {
            self.cleanup()
        }
        ok
    }
    fn command(&self, line: &str) {
        if let Some(r) = &self.children.lock().unwrap_or_else(|e| e.into_inner()).radio {
            let _ = block(async {
                tokio::time::timeout(Duration::from_secs(2), r.send_stdin_line(line)).await
            });
        }
    }
    fn alive(&self, radio: bool) -> bool {
        let c = self.children.lock().unwrap_or_else(|e| e.into_inner());
        let child = if radio { &c.radio } else { &c.awdl };
        child
            .as_ref()
            .is_some_and(|p| matches!(block(p.try_exit_status()), Ok(None)))
    }
    fn output(&self) -> Vec<Output> {
        self.receiver
            .lock()
            .unwrap()
            .try_iter()
            .take(4096)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_station_needs_both_internet_and_a_reachable_gateway() {
        use windows_sys::Win32::Networking::WinSock::*;
        let yes = NetworkConnectivityLevelHintInternetAccess;
        assert!(station_path_matches(yes, NlnsReachable));
        for state in [
            NlnsUnreachable, NlnsIncomplete, NlnsProbe, NlnsDelay, NlnsStale, NlnsPermanent,
        ] {
            assert!(!station_path_matches(yes, state));
        }
        for level in [
            NetworkConnectivityLevelHintNone, NetworkConnectivityLevelHintUnknown,
            NetworkConnectivityLevelHintLocalAccess, NetworkConnectivityLevelHintHidden,
            NetworkConnectivityLevelHintConstrainedInternetAccess,
        ] {
            assert!(!station_path_matches(level, NlnsReachable));
        }
        let gateway = std::net::Ipv4Addr::new(192, 0, 2, 1);
        let mut tap = Adapter {
            up: true,
            id: Uuid::from_u128(10),
            index: 42,
            addresses: vec![(std::net::Ipv4Addr::new(192, 0, 2, 2), 24)],
            gateways: vec![gateway],
            ..Default::default()
        };
        assert!(!station_path_online(&tap, std::net::Ipv4Addr::new(192, 0, 2, 3)));
        tap.up = false;
        assert!(!station_path_online(&tap, gateway));
        tap.up = true;
        tap.index = 0;
        assert!(!station_path_online(&tap, gateway));
    }

    #[test]
    fn awdl_metric_args_format_ipv4_and_ipv6() {
        assert_eq!(
            awdl_metric_args("ipv4", "awdl0"),
            ["interface", "ipv4", "set", "interface", "awdl0", "metric=9999"]
        );
        assert_eq!(
            awdl_metric_args("ipv6", "awdl0"),
            ["interface", "ipv6", "set", "interface", "awdl0", "metric=9999"]
        );
    }
}
