// SPDX-License-Identifier: GPL-2.0-only
use crate::{storage::*, tap_net::*};
use std::{
    io,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    ptr::null_mut,
    time::*,
};
use uuid::Uuid;
#[derive(Clone, Default)]
pub struct WlanNetwork {
    pub ssid: String,
    pub bssid: String,
    pub channel: i32,
    pub security: String,
    pub windows_gcmp256: bool,
    pub passphrase: Option<String>,
    pub psk_hex: Option<String>,
    pub open: bool,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct SavedProfile {
    pub ssid: String,
    pub passphrase: Option<String>,
    pub psk_hex: Option<String>,
    pub open: bool,
    pub auto_connect: bool,
    pub hidden: bool,
    pub name: String,
}
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn decode(mut s: &str) -> Option<String> {
    let mut out = String::new();
    while let Some((before, rest)) = s.split_once('&') {
        out.push_str(before);
        let (entity, after) = rest.split_once(';')?;
        out.push(match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            e if e.starts_with("#x") => char::from_u32(u32::from_str_radix(&e[2..], 16).ok()?)?,
            e if e.starts_with('#') => char::from_u32(e[1..].parse().ok()?)?,
            _ => return None,
        });
        s = after
    }
    out.push_str(s);
    Some(out)
}
// Return inner spans so DPAPI updates leave extensions and namespace declarations intact.
pub fn element<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let mut stack = vec![];
    let mut found = None;
    let mut pos = 0;
    while let Some(n) = xml[pos..].find('<') {
        let i = pos + n;
        let tail = &xml[i..];
        if tail.starts_with("<!--") {
            pos = i + tail.find("-->")? + 3;
            continue;
        }
        if tail.starts_with("<?") {
            pos = i + tail.find("?>")? + 2;
            continue;
        }
        if tail.starts_with("<![CDATA[") {
            pos = i + tail.find("]]>")? + 3;
            continue;
        }
        if tail.starts_with("<!") {
            return None;
        }
        let mut quote = None;
        let end = tail.char_indices().find_map(|(j, c)| {
            if Some(c) == quote {
                quote = None
            } else if quote.is_none() {
                if matches!(c, '\'' | '"') {
                    quote = Some(c)
                } else if c == '>' {
                    return Some(j);
                }
            }
            None
        })?;
        pos = i + end + 1;
        let tag = tail[1..end].trim();
        if let Some(close) = tag.strip_prefix('/') {
            let (open, start) = stack.pop()?;
            if open != close {
                return None;
            }
            if found.is_none() && close.rsplit(':').next()?.eq_ignore_ascii_case(name) {
                found = Some(&xml[start..i])
            }
        } else if !tag.ends_with('/') {
            stack.push((tag.split_whitespace().next()?, pos))
        }
    }
    if stack.is_empty() {
        found
    } else {
        None
    }
}
pub fn value(xml: &str, key: &str) -> Option<String> {
    let s = element(xml, key)?;
    if let Some(v) = s
        .strip_prefix("<![CDATA[")
        .and_then(|v| v.strip_suffix("]]>"))
    {
        Some(v.into())
    } else {
        decode(s)
    }
}
pub fn extract_shared_key(xml: &str) -> Option<(Option<String>, Option<String>)> {
    let key = element(xml, "sharedKey")?;
    if value(key, "protected").is_some_and(|v| v.trim().eq_ignore_ascii_case("true")) {
        return None;
    }
    let k = value(key, "keyMaterial")?;
    if value(key, "keyType").as_deref() == Some("networkKey") && k.len() == 64 {
        Some((None, Some(k)))
    } else {
        Some((Some(k), None))
    }
}
pub fn parse_profile(xml: &str, name: &str) -> Option<SavedProfile> {
    let ssid = value(element(xml, "SSID")?, "name")?;
    if ssid.is_empty() {
        return None;
    }
    let mut p = SavedProfile {
        ssid,
        name: name.into(),
        auto_connect: value(xml, "connectionMode").as_deref() != Some("manual"),
        hidden: value(xml, "nonBroadcast").as_deref() == Some("true"),
        ..Default::default()
    };
    match value(xml, "authentication")?.as_str() {
        "OWE" => p.open = true,
        "open" if value(xml, "encryption")? == "none" => p.open = true,
        "WPA2PSK" | "WPAPSK" | "WPA3SAE" => {
            let (pass, psk) = extract_shared_key(xml)?;
            p.passphrase = pass;
            p.psk_hex = psk
        }
        _ => return None,
    }
    Some(p)
}
pub fn profile_xml(p: &SavedProfile, auth: &str) -> Option<String> {
    let encryption = match auth {
        "open" => "none",
        "OWE" | "WPA2PSK" | "WPA3SAE" => "AES",
        _ => return None,
    };
    let shared = if matches!(auth, "open" | "OWE") {
        String::new()
    } else {
        let (t, k) = if let Some(k) = &p.psk_hex {
            ("networkKey", k)
        } else {
            ("passPhrase", p.passphrase.as_ref()?)
        };
        format!("<sharedKey><keyType>{t}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>",escape(k))
    };
    Some(format!(
        r#"<WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1"><name>{}</name><SSIDConfig><SSID><name>{}</name></SSID><nonBroadcast>{}</nonBroadcast></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{}</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{encryption}</encryption><useOneX>false</useOneX></authEncryption>{shared}</security></MSM></WLANProfile>"#,
        escape(&p.name),
        escape(&p.ssid),
        p.hidden,
        if p.auto_connect { "auto" } else { "manual" }
    ))
}
/// Preflight only. A shared key lets the radio check the AP for CCMP-128.
pub fn unjoinable(n: &WlanNetwork) -> Option<&'static str> {
    if n.open || n.passphrase.is_some() || n.psk_hex.is_some() {
        return None;
    }
    Some(match n.security.as_str() {
        "WPA2-Enterprise" | "WPA3-Enterprise" | "auth 3" | "auth 11" => "enterprise",
        "WPA2-Personal" => "no-ccmp",
        "open" | "auth 2" | "auth 4" => "wep-or-wpa",
        "WPA3" => "WPA3",
        "OWE" => "OWE",
        _ => "unsupported",
    })
}
pub fn has_line_break_or_null(s: &str) -> bool {
    s.contains(['\r', '\n', '\0'])
}
pub fn write_sta_config(
    dir: &Path,
    n: &WlanNetwork,
    tap: &str,
    accel: bool,
    he: bool,
    mac: &str,
) -> io::Result<PathBuf> {
    let text = sta_text(n, tap, accel, he, mac)?;
    check(dir)?;
    let run = dir.join("run");
    secure_dir(&run)?;
    let file = run.join("sta.conf");
    atomic(&file, text.as_bytes())?;
    Ok(file)
}
fn sta_text(n: &WlanNetwork, tap: &str, accel: bool, he: bool, mac: &str) -> io::Result<String> {
    let pass = n.passphrase.as_deref().unwrap_or_default();
    if [
        &n.ssid,
        &n.bssid,
        tap,
        mac,
        pass,
        n.psk_hex.as_deref().unwrap_or_default(),
    ]
    .into_iter()
    .any(has_line_break_or_null)
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let ba = accel as u8;
    let mut text=format!("ssid={}\r\nbssid={}\r\nchannel={}\r\ntap={tap}\r\nba={ba}\r\ntap_writers={ba}\r\nhe={}\r\n",n.ssid,n.bssid,n.channel,he as u8);
    if n.windows_gcmp256 {
        text.push_str("windows_gcmp256=1\r\n");
    }
    if !mac.is_empty() {
        text += &format!("mac={mac}\r\n")
    }
    if n.open {
        text += "open=1\r\n"
    } else if let Some(k) = &n.psk_hex {
        text += &format!("psk={k}\r\n")
    } else {
        text += &format!("passphrase={pass}\r\n")
    }
    Ok(text)
}
type Id = [u8; 16];
#[repr(C)]
struct Connect {
    mode: u32,
    name: *const u16,
    ssid: usize,
    bssids: usize,
    bss: u32,
    flags: u32,
}
#[link(name = "wlanapi")]
extern "system" {
    fn WlanOpenHandle(v: u32, r: usize, version: *mut u32, h: *mut usize) -> u32;
    fn WlanCloseHandle(h: usize, r: usize) -> u32;
    fn WlanEnumInterfaces(h: usize, r: usize, p: *mut *mut u8) -> u32;
    fn WlanQueryInterface(
        h: usize,
        id: *const Id,
        op: u32,
        r: usize,
        size: *mut u32,
        p: *mut *mut u8,
        t: *mut u32,
    ) -> u32;
    fn WlanSetInterface(
        h: usize,
        id: *const Id,
        op: u32,
        size: u32,
        p: *const PhyRadioState,
        r: usize,
    ) -> u32;
    fn WlanGetProfileList(h: usize, id: *const Id, r: usize, p: *mut *mut u8) -> u32;
    fn WlanGetProfile(
        h: usize,
        id: *const Id,
        name: *const u16,
        r: usize,
        p: *mut *mut u8,
        flags: *mut u32,
        access: *mut u32,
    ) -> u32;
    fn WlanSetProfile(
        h: usize,
        id: *const Id,
        flags: u32,
        xml: *const u16,
        sd: usize,
        overwrite: i32,
        r: usize,
        reason: *mut u32,
    ) -> u32;
    fn WlanConnect(h: usize, id: *const Id, p: *const Connect, r: usize) -> u32;
    fn WlanDisconnect(h: usize, id: *const Id, r: usize) -> u32;
    fn WlanScan(h: usize, id: *const Id, ssid: usize, ie: usize, r: usize) -> u32;
    fn WlanFreeMemory(p: *mut u8);
}
struct Handle(usize);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, 0);
        }
    }
}
struct Mem(*mut u8);
impl Drop for Mem {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WlanFreeMemory(self.0) }
        }
    }
}
fn ok(code: u32) -> Result<(), u32> {
    if code == 0 {
        Ok(())
    } else {
        Err(code)
    }
}
fn open() -> Result<Handle, u32> {
    let mut h = 0;
    unsafe { ok(WlanOpenHandle(2, 0, &mut 0, &mut h))? }
    Ok(Handle(h))
}
fn word(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[..4].try_into().unwrap())
}
fn name(b: &[u8]) -> String {
    String::from_utf16_lossy(
        &b.chunks_exact(2)
            .map(|x| u16::from_le_bytes([x[0], x[1]]))
            .take_while(|v| *v != 0)
            .collect::<Vec<_>>(),
    )
}
fn list<T>(id: Option<Uuid>, f: impl Fn(&[u8]) -> T) -> Result<Vec<T>, u32> {
    let h = open()?;
    let mut p = Mem(null_mut());
    unsafe {
        let stride = if let Some(id) = id {
            ok(WlanGetProfileList(h.0, &id.to_bytes_le(), 0, &mut p.0))?;
            516
        } else {
            ok(WlanEnumInterfaces(h.0, 0, &mut p.0))?;
            532
        };
        if p.0.is_null() {
            return Ok(vec![]);
        }
        let count = p.0.cast::<u32>().read() as usize;
        Ok(std::slice::from_raw_parts(p.0.add(8), count * stride)
            .chunks_exact(stride)
            .map(f)
            .collect())
    }
}
pub fn interfaces() -> Vec<(Uuid, u32)> {
    list(None, |b| {
        (
            Uuid::from_bytes_le(b[..16].try_into().unwrap()),
            word(&b[528..]),
        )
    })
    .unwrap_or_default()
}
pub fn is_connected(id: Uuid) -> bool {
    interfaces().contains(&(id, 1))
}
pub fn is_connecting(id: Option<Uuid>) -> bool {
    interfaces()
        .iter()
        .any(|(i, s)| id.is_none_or(|v| v == *i) && matches!(s, 5..=7))
}
pub fn profile_list(id: Uuid) -> Result<Vec<(String, u32)>, u32> {
    list(Some(id), |b| (name(&b[..512]), word(&b[512..])))
}
pub fn profile_names(id: Uuid) -> Vec<String> {
    profile_list(id)
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.0)
        .collect()
}
pub fn get_profile(id: Uuid, n: &str, plain: bool) -> Result<String, u32> {
    let h = open()?;
    let mut p = Mem(null_mut());
    unsafe {
        ok(WlanGetProfile(
            h.0,
            &id.to_bytes_le(),
            wide(n).as_ptr(),
            0,
            &mut p.0,
            &mut (if plain { 4 } else { 0 }),
            &mut 0,
        ))?;
        Ok(string(p.0.cast()))
    }
}
pub fn set_profile(id: Uuid, xml: &str) -> Result<(), u32> {
    let h = open()?;
    unsafe {
        ok(WlanSetProfile(
            h.0,
            &id.to_bytes_le(),
            0,
            wide(xml).as_ptr(),
            0,
            0,
            0,
            &mut 0,
        ))
    }
}
pub fn saved_profiles(id: Uuid) -> Vec<SavedProfile> {
    let mut seen = std::collections::HashSet::new();
    profile_names(id)
        .into_iter()
        .filter_map(|n| parse_profile(&get_profile(id, &n, true).ok()?, &n))
        .filter(|p| seen.insert(p.ssid.clone()))
        .collect()
}
fn query(id: Uuid, op: u32) -> Result<Vec<u8>, u32> {
    let h = open()?;
    let mut p = Mem(null_mut());
    let mut len = 0;
    unsafe {
        ok(WlanQueryInterface(
            h.0,
            &id.to_bytes_le(),
            op,
            0,
            &mut len,
            &mut p.0,
            &mut 0,
        ))?;
        if p.0.is_null() {
            return Ok(Vec::new());
        }
        Ok(std::slice::from_raw_parts(p.0, len as usize).to_vec())
    }
}
pub fn current(read_key: bool, id: Option<Uuid>) -> Option<WlanNetwork> {
    current_with_access(read_key, id).0
}

// Windows reports the cipher of its current association, not the full RSN
// suite list. A PSK or SAE network may also offer CCMP-128 to the radio.
fn can_read_personal_key(auth: u32, cipher: u32) -> bool {
    matches!(auth, 7 | 9) && matches!(cipher, 4 | 9)
}

#[test]
fn windows_gcmp256_does_not_rule_out_a_ccmp_association() {
    for auth in [7, 9] {
        assert!(can_read_personal_key(auth, 9));
        assert!(can_read_personal_key(auth, 4));
        assert!(!can_read_personal_key(auth, 2));
    }
    // WPA3 Enterprise 192-bit (8) is distinct from SAE (9).
    for auth in [1, 6, 8, 10, 11] {
        assert!(!can_read_personal_key(auth, 4));
        assert!(!can_read_personal_key(auth, 9));
    }
}

pub fn current_with_access(read_key: bool, id: Option<Uuid>) -> (Option<WlanNetwork>, bool) {
    let mut denied = false;
    let network = interfaces()
        .into_iter()
        .filter(|(i, s)| *s == 1 && id.is_none_or(|v| v == *i))
        .find_map(|(i, _)| {
            let b = query(i, 7)
                .inspect_err(|&code| denied |= code == 5)
                .ok()?;
            if b.len() < 604 || word(&b) != 1 {
                return None;
            }
            let auth = word(&b[596..]);
            let cipher = word(&b[600..]);
            let mut n = WlanNetwork {
                ssid: String::from_utf8_lossy(&b[524..524 + word(&b[520..]).min(32) as usize])
                    .into_owned(),
                bssid: b[560..566]
                    .iter()
                    .map(|x| format!("{x:02x}"))
                    .collect::<Vec<_>>()
                    .join(":"),
                channel: query(i, 8)
                    .ok()
                    .filter(|b| b.len() >= 4)
                    .map_or(0, |b| word(&b) as i32),
                security: match auth {
                    1 => "open".into(),
                    7 => "WPA2-Personal".into(),
                    6 => "WPA2-Enterprise".into(),
                    8 => "WPA3-Enterprise".into(),
                    9 => "WPA3".into(),
                    10 => "OWE".into(),
                    _ => format!("auth {auth}"),
                },
                windows_gcmp256: cipher == 9,
                open: matches!((auth, cipher), (1, 0) | (10, 4)),
                ..Default::default()
            };
            if read_key && can_read_personal_key(auth, cipher) {
                if let Some((pass, psk)) = get_profile(i, &name(&b[8..520]), true)
                    .ok()
                    .and_then(|xml| extract_shared_key(&xml))
                {
                    n.passphrase = pass;
                    n.psk_hex = psk
                }
            }
            Some(n)
        });
    (network, denied)
}
pub fn disconnect(id: Uuid) -> Result<(), u32> {
    let h = open()?;
    unsafe { ok(WlanDisconnect(h.0, &id.to_bytes_le(), 0)) }
}
pub fn scan(id: Uuid) -> Result<(), u32> {
    let h = open()?;
    unsafe { ok(WlanScan(h.0, &id.to_bytes_le(), 0, 0, 0)) }
}
/// The Windows profile to connect: `preferred` when Windows has it. `saved` holds only the
/// personal and open ones, so an 802.1X network is found by its profile name (#473).
fn default_profile(saved: &[SavedProfile], names: Vec<String>, preferred: &str) -> Option<String> {
    saved
        .iter()
        .find(|p| p.ssid == preferred)
        .map(|p| p.name.clone())
        .or_else(|| names.iter().find(|n| *n == preferred).cloned())
        .or_else(|| {
            saved
                .iter()
                .min_by_key(|p| (!p.auto_connect, p.hidden))
                .map(|p| p.name.clone())
        })
        .or_else(|| names.into_iter().next())
}
pub fn connect_default(id: Uuid, preferred: &str, cancel: &dyn Fn() -> bool) -> bool {
    let Some(n) = default_profile(&saved_profiles(id), profile_names(id), preferred) else {
        return false;
    };
    let w = wide(&n);
    let p = Connect {
        mode: 0,
        name: w.as_ptr(),
        ssid: 0,
        bssids: 0,
        bss: 1,
        flags: 0,
    };
    let start = Instant::now();
    let mut attempts = 0;
    while start.elapsed().as_secs() < 20 && !cancel() {
        if is_connected(id) {
            if ipv4_ready(id) || current(false, Some(id)).is_some() {
                return true;
            }
        } else if attempts < 2
            && start.elapsed().as_secs() >= 5 * attempts
            && !is_connecting(Some(id))
        {
            if let Ok(h) = open() {
                unsafe {
                    WlanConnect(h.0, &id.to_bytes_le(), &p, 0);
                }
            }
            attempts += 1
        }
        std::thread::sleep(Duration::from_secs(1))
    }
    false
}
#[repr(u32)]
#[derive(PartialEq, Clone, Copy)]
pub enum Dot11RadioState {
    Unknown,
    On,
    Off,
}
#[repr(C)]
pub struct PhyRadioState {
    index: u32,
    software: Dot11RadioState,
    hardware: Dot11RadioState,
}
fn phys(id: Uuid) -> Option<Vec<PhyRadioState>> {
    let b = query(id, 4).ok()?;
    let count = word(b.get(..4)?) as usize;
    if !(1..=64).contains(&count) {
        return None;
    }
    let state = |x| match x {
        1 => Dot11RadioState::On,
        2 => Dot11RadioState::Off,
        _ => Dot11RadioState::Unknown,
    };
    Some(
        b.get(4..4 + 12 * count)?
            .chunks_exact(12)
            .map(|p| PhyRadioState {
                index: word(p),
                software: state(word(&p[4..])),
                hardware: state(word(&p[8..])),
            })
            .collect(),
    )
}
fn unanimous(p: &[PhyRadioState]) -> Option<bool> {
    let s = p.first()?.software;
    (s != Dot11RadioState::Unknown && p.iter().all(|v| v.software == s))
        .then_some(s == Dot11RadioState::On)
}
pub fn software_radio_enabled(id: Uuid) -> Option<bool> {
    unanimous(&phys(id)?)
}
pub fn try_restore_software_radio(id: Uuid, on: bool) -> bool {
    let (Ok(h), Some(states)) = (open(), phys(id)) else {
        return false;
    };
    let software = if on {
        Dot11RadioState::On
    } else {
        Dot11RadioState::Off
    };
    for p in states {
        if p.software != software
            && unsafe {
                WlanSetInterface(
                    h.0,
                    &id.to_bytes_le(),
                    4,
                    12,
                    &PhyRadioState {
                        index: p.index,
                        software,
                        hardware: Dot11RadioState::Unknown,
                    },
                    0,
                )
            } != 0
        {
            return false;
        }
    }
    software_radio_enabled(id) == Some(on)
}
pub fn is_apipa(ip: Ipv4Addr) -> bool {
    is_ipv4_apipa(ip)
}
pub fn ipv4_ready(id: Uuid) -> bool {
    adapters()
        .iter()
        .any(|a| a.id == id && a.kind == 71 && a.pair().is_some())
}
pub fn wait_for_ipv4(id: Uuid, timeout: Duration, cancel: &dyn Fn() -> bool) -> bool {
    let start = Instant::now();
    while !cancel() {
        if ipv4_ready(id) {
            return true;
        }
        if start.elapsed() >= timeout {
            break;
        }
        std::thread::sleep(Duration::from_millis(250))
    }
    false
}
pub fn wired_up() -> bool {
    adapters().iter().any(|a| {
        a.up && matches!(a.kind, 6 | 62 | 69 | 117)
            && !station_tap_is_known_name(&a.name)
            && !a.gateways.is_empty()
            && ![
                "tap-windows",
                "wintun",
                "wireguard",
                "remote ndis",
                "apple mobile device",
                "bluetooth",
            ]
            .iter()
            .any(|d| a.desc.to_ascii_lowercase().contains(d))
    })
}
#[cfg_attr(test, test)]
pub fn selftest() {
    let saved = |ssid: &str, auto_connect| SavedProfile {
        ssid: ssid.into(),
        name: format!("{ssid} profile"),
        auto_connect,
        ..Default::default()
    };
    let home = [saved("Cafe", false), saved("Home", true)];
    let names = || {
        vec![
            "Cafe profile".into(),
            "Campus".into(),
            "Home profile".into(),
        ]
    };
    for (preferred, want) in [
        ("Cafe", "Cafe profile"),
        ("Campus", "Campus"),
        ("gone", "Home profile"),
        ("", "Home profile"),
    ] {
        assert_eq!(
            default_profile(&home, names(), preferred).as_deref(),
            Some(want)
        );
    }
    assert_eq!(default_profile(&[], vec![], "Home"), None);
    for auth in ["open", "OWE", "WPA2PSK", "WPA3SAE"] {
        let open = matches!(auth, "open" | "OWE");
        let p = SavedProfile {
            name: "other".into(),
            ssid: "A&<'\"☃>".into(),
            passphrase: (!open).then(|| "password&<>".into()),
            open,
            hidden: true,
            ..Default::default()
        };
        let xml = profile_xml(&p, auth).unwrap();
        assert_eq!(parse_profile(&xml, "other"), Some(p));
    }
    assert_eq!(value("<x:name>&#x41;&#66;</x:name>", "name").unwrap(), "AB");
    for s in ["MyWiFi-5G", "pass!@# 123"] {
        assert!(!has_line_break_or_null(s))
    }
    for s in ["a\nbssid=x", "a\rb", "a\0b"] {
        assert!(has_line_break_or_null(s))
    }
    let mut n = WlanNetwork {
        passphrase: Some("pass\ntap=evil".into()),
        ..Default::default()
    };
    assert_eq!(
        write_sta_config(Path::new(""), &n, "tap", false, false, "")
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );
    assert_eq!(unjoinable(&n), None);
    n.passphrase = None;
    for (s, why) in [
        ("WPA2-Enterprise", "enterprise"),
        ("WPA3-Enterprise", "enterprise"),
        ("open", "wep-or-wpa"),
        ("WPA2-Personal", "no-ccmp"),
    ] {
        n.security = s.into();
        assert_eq!(unjoinable(&n), Some(why))
    }
    n.open = true;
    assert_eq!(unjoinable(&n), None);
    let p = SavedProfile {
        ssid: "hidden".into(),
        psk_hex: Some("00".repeat(32)),
        name: "raw".into(),
        auto_connect: true,
        ..Default::default()
    };
    let xml = profile_xml(&p, "WPA2PSK").unwrap();
    assert_eq!(parse_profile(&xml, "raw"), Some(p));
    assert!(parse_profile(
        &xml.replace(">false</protected>", ">true</protected>"),
        "raw"
    )
    .is_none());
    assert!(parse_profile(&xml.replace("WPA2PSK", "WPA2"), "raw").is_none());
    let wpa3_xml = profile_xml(
        &SavedProfile {
            ssid: "Wpa3Net".into(),
            passphrase: Some("wpa3secret".into()),
            name: "Wpa3Net".into(),
            ..Default::default()
        },
        "WPA3SAE",
    )
    .unwrap()
    .replace("<authentication>WPA3SAE</authentication>", "<authentication>WPA3</authentication>");
    assert!(parse_profile(&wpa3_xml, "enterprise").is_none());
    assert_eq!(
        extract_shared_key(&wpa3_xml),
        Some((Some("wpa3secret".into()), None))
    );
    assert_eq!(
        extract_shared_key(&wpa3_xml.replace(">false</protected>", ">true</protected>")),
        None
    );
    let station = WlanNetwork {
        ssid: "Test".into(),
        bssid: "00:11:22:33:44:55".into(),
        channel: 36,
        passphrase: Some("pass1234".into()),
        ..Default::default()
    };
    assert_eq!(sta_text(&station,"{TAP}",true,false,"AA").unwrap(),"ssid=Test\r\nbssid=00:11:22:33:44:55\r\nchannel=36\r\ntap={TAP}\r\nba=1\r\ntap_writers=1\r\nhe=0\r\nmac=AA\r\npassphrase=pass1234\r\n");
    let mixed = WlanNetwork { windows_gcmp256: true, ..station.clone() };
    assert_eq!(unjoinable(&mixed), None);
    assert!(sta_text(&mixed, "tap", false, false, "").unwrap().contains("windows_gcmp256=1\r\n"));
    assert!(sta_text(&station, "bad\0", false, false, "").is_err());
    assert!(sta_text(&station, "tap", false, false, "bad\r").is_err());
    assert!(sta_text(
        &WlanNetwork {
            open: true,
            ..station.clone()
        },
        "tap",
        false,
        true,
        ""
    )
    .unwrap()
    .ends_with("he=1\r\nopen=1\r\n"));
    assert!(sta_text(
        &WlanNetwork {
            psk_hex: Some("abcd".into()),
            ..station
        },
        "tap",
        false,
        false,
        ""
    )
    .unwrap()
    .ends_with("psk=abcd\r\n"));
    let phy = |software| PhyRadioState {
        index: 0,
        software,
        hardware: Dot11RadioState::Unknown,
    };
    use Dot11RadioState::*;
    assert_eq!(unanimous(&[phy(On), phy(Off)]), None);
    assert_eq!(unanimous(&[phy(On)]), Some(true));
    assert_eq!(unanimous(&[]), None);
}
