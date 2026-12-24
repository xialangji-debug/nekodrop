// SPDX-License-Identifier: GPL-2.0-only
use super::*;
impl SupervisorInner {
    pub(super) fn networks(&self) -> Vec<Value> {
        let mut names = HashSet::new();
        let mut selected = vec![];
        for row in &self.rt.scan {
            if !names.insert(&row.ssid) {
                continue;
            }
            let aps: Vec<_> = self
                .rt
                .scan
                .iter()
                .filter(|a| a.ssid == row.ssid)
                .cloned()
                .collect();
            let profile = self.rt.known.selection_profile(&row.ssid);
            let ap = aps
                .iter()
                .find(|a| {
                    self.rt.station
                        && self.wifi == "connected"
                        && self.rt.net.as_ref().is_some_and(|n| {
                            n.ssid == a.ssid && n.bssid.eq_ignore_ascii_case(&a.bssid)
                        })
                })
                .or_else(|| selection::for_name(&aps, profile.as_ref(), None))
                .or_else(|| aps.iter().max_by_key(|a| a.dbm))
                .unwrap();
            let known = self.rt.known.find(&row.ssid);
            selected.push((ap.dbm,json!({"ssid":ap.ssid,"bssid":ap.bssid,"channel":ap.channel,"dbm":ap.dbm,"security":ap.security,"saved":known.is_some_and(|e|e.has_key()),"auto":known.is_some_and(|e|e.auto_connect),"connected":self.ssid==ap.ssid&&self.wifi=="connected"})))
        }
        selected.sort_by_key(|a| std::cmp::Reverse(a.0));
        selected.into_iter().map(|v| v.1).collect()
    }
    pub(super) fn scan(&mut self, ssid: &str, background: bool, now: Instant) {
        if self.fixed_concurrent() {
            return;
        }
        if self.state != RadioState::On || self.mode_changing {
            self.rt.pending_scan = Some(ssid.into());
            return;
        }
        let mut cmd = if background && self.traits().slow_scan {
            "scan-bg"
        } else {
            "scan"
        }
        .to_owned();
        if !ssid.is_empty() {
            cmd.push(' ');
            cmd += &hex::encode_upper(ssid.as_bytes())
        }
        self.rt.rows.clear();
        self.scanning = true;
        self.rt.scan_start = Some(now);
        self.rt.commands.push_back(cmd)
    }
    pub(super) fn connect(
        &mut self,
        cmd: &Value,
        automatic: Option<WifiAp>,
        now: Instant,
    ) -> &'static str {
        if self.effective_mode() != NetMode::Concurrent {
            return "needs concurrent mode";
        }
        let ssid = cmd["ssid"].as_str().unwrap_or("");
        let pw = cmd["password"].as_str().filter(|s| !s.is_empty());
        if ssid.is_empty()
            || crate::wlan::has_line_break_or_null(ssid)
            || pw.is_some_and(crate::wlan::has_line_break_or_null)
        {
            return "the network name or password contains invalid characters";
        }
        if let Some(p) = pw {
            if !((8..=63).contains(&p.encode_utf16().count())
                || (p.len() == 64 && p.bytes().all(|v| v.is_ascii_hexdigit())))
            {
                return "the password must be 8 to 63 characters";
            }
        }
        let profile = self.rt.known.selection_profile(ssid);
        let known = self.rt.known.find(ssid);
        let hidden = cmd["hidden"] == true || known.is_some_and(|k| k.hidden);
        let auto = automatic.is_some();
        let aps: Vec<_> = self
            .rt
            .scan
            .iter()
            .filter(|ap| {
                ap.ssid == ssid
                    && (cmd["retry"] != true
                        || !selection::is_cooling_down(self.rt.failed.get(&ap.key()).copied(), now))
            })
            .cloned()
            .collect();
        let target = automatic.or_else(|| selection::for_name(&aps, profile.as_ref(), pw).cloned());
        if target.is_none() && !aps.is_empty() {
            return "no compatible access point for this network";
        }
        if target.is_none()
            || !auto
                && self
                    .rt
                    .scan_at
                    .is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(20))
                && !self.scanning
        {
            if self.scanning && !hidden {
                return "still scanning; try again in a moment";
            }
            self.rt.pending_join = Some(cmd.clone());
            if !self.scanning {
                self.scan(ssid, false, now)
            }
            return "";
        }
        let ap = target.unwrap();
        let security = ap.security;
        if !selection::is_joinable(&security) {
            return match security.as_str() {
                "802.1x" => "enterprise (802.1X) networks are not supported yet",
                "wep" => "WEP networks are not supported",
                _ => "this network's security is not supported",
            };
        }
        let open = selection::is_open(&security);
        let (mut pass, mut psk) = (None, None);
        if !open {
            if let Some(p) = pw {
                if p.len() == 64 && p.bytes().all(|v| v.is_ascii_hexdigit()) {
                    psk = Some(p.to_owned())
                } else if (8..=63).contains(&p.encode_utf16().count()) {
                    pass = Some(p.to_owned())
                } else {
                    return "the password must be 8 to 63 characters";
                }
            } else if let Some(k) = known.filter(|k| k.passphrase.is_some() || k.psk_hex.is_some())
            {
                pass = k.passphrase.clone();
                psk = k.psk_hex.clone()
            } else {
                return "password needed";
            }
            if security == "wpa3-sae" && pass.is_none() {
                return "WPA3 needs the Wi-Fi password itself, not a 64-digit key";
            }
        }
        if self.rt.station
            && self.wifi == "connected"
            && self.rt.net.as_ref().is_some_and(|n| {
                n.ssid == ssid
                    && n.bssid.eq_ignore_ascii_case(&ap.bssid)
                    && n.passphrase == pass
                    && n.psk_hex == psk
                    && n.open == open
            })
        {
            if !auto {
                self.rt.known.remember(
                    ssid,
                    pass,
                    psk,
                    open,
                    cmd["auto"].as_bool(),
                    true,
                    hidden.then_some(true),
                );
                self.rt.manual = true;
                self.rt.confirmed = false
            }
            return "";
        }
        if !auto {
            self.rt.known.remember(
                ssid,
                pass.clone(),
                psk.clone(),
                open,
                cmd["auto"].as_bool(),
                true,
                hidden.then_some(true),
            )
        }
        self.rt.net = Some(WlanNetwork {
            ssid: ssid.into(),
            bssid: ap.bssid,
            channel: ap.channel,
            security,
            windows_gcmp256: false,
            passphrase: pass,
            psk_hex: psk,
            open,
        });
        self.rt.manual = !auto && cmd["inherited"] != true;
        self.rt.pending_join = None;
        self.rt.user_off = false;
        self.wifi_error.clear();
        self.ssid = ssid.into();
        self.note(format!(
            "Wi-Fi: joining \"{ssid}\" ({}, channel {})",
            if auto {
                "auto-connect"
            } else if cmd["inherited"] == true {
                "inherited from Windows"
            } else {
                "chosen in nekodrop"
            },
            self.rt.net.as_ref().map_or(0, |n| n.channel)
        ));
        self.relaunch();
        ""
    }
    pub(super) fn disconnect(&mut self) {
        self.rt.user_off = true;
        self.rt.manual = false;
        self.rt.net = None;
        self.rt.pending_join = None;
        self.rt.pending_scan = None;
        self.ssid.clear();
        self.wifi.clear();
        self.rt.joined = None;
        self.relaunch()
    }
    pub(super) fn after_scan(&mut self, now: Instant, wired: bool) {
        self.scanning = false;
        self.rt.scan_at = Some(now);
        self.rt.scan_backoff_at = Some(now);
        self.rt.scan = std::mem::take(&mut self.rt.rows);
        self.rt
            .failed
            .retain(|_, t| selection::is_cooling_down(Some(*t), now));
        if let Some(pc) = self.rt.pending_join.take() {
            let ssid = pc["ssid"].as_str().unwrap_or("");
            if !self.rt.scan.iter().any(|a| a.ssid == ssid) {
                if self.rt.scan_count < 2 {
                    self.rt.scan_count += 1;
                    self.scan(ssid, false, now);
                    self.rt.pending_join = Some(pc);
                    return;
                }
                if pc["inherited"] == true && !self.caps.station_on_24ghz {
                    self.unsupported(ssid.into(), "24ghz-only".into())
                }
                self.wifi_error = format!("\"{ssid}\" was not found")
            } else {
                self.wifi_error = self.connect(&pc, None, now).into()
            }
            self.rt.scan_count = 0;
            return;
        }
        if !self.rt.wanted
            || self.rt.user_off
            || self.wifi == "connected"
            || self.mode_changing
            || self.effective_mode() != NetMode::Concurrent
            || wired
            || self
                .rt
                .down
                .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(20))
            || self.traits().slow_scan
                && now.saturating_duration_since(self.last_use) <= Duration::from_secs(10)
        {
            return;
        }
        if let Some(best) = selection::automatic(
            &self.rt.scan,
            |n| self.rt.known.selection_profile(n),
            |ap| selection::is_cooling_down(self.rt.failed.get(&ap.key()).copied(), now),
        )
        .cloned()
        {
            self.connect(&json!({"ssid":best.ssid}), Some(best), now);
        } else if let Some(name) = self
            .rt
            .known
            .all()
            .into_iter()
            .find(|e| {
                e.has_key() && e.auto_connect && e.hidden && !self.rt.hidden.contains(&e.ssid)
            })
            .map(|e| e.ssid.clone())
        {
            self.rt.hidden.insert(name.clone());
            self.scan(&name, true, now)
        }
    }
    pub(super) fn wifi_state(&mut self, state: &str, reason: &str, now: Instant) {
        if state == "unsupported" {
            self.wifi_error = format!("unsupported-network:{reason}");
            if self.fixed_concurrent() {
                // Never silently change a request to stay online into an
                // on-demand takeover that would disconnect the user's Wi-Fi.
                self.fault("RTL8922AE cannot keep the current Wi-Fi connection".into(), now);
                return;
            }
            if !self.rt.manual
                && !self.ssid.is_empty()
                && self.effective_mode() == NetMode::Concurrent
            {
                self.unsupported(self.ssid.clone(), reason.into())
            }
            return;
        }
        if state != self.wifi {
            self.rt.confirmed = false;
            self.rt.joined = None;
            if self.fixed_station_active() {
                self.rt.fixed.gateway_alternate = false;
            }
            if self.wifi == "connected" {
                self.rt.down = Some(now);
            }
        }
        self.wifi = state.into();
        if state == "connected" {
            self.rt.slow_scans = 0;
            self.rt.joined.get_or_insert(now);
            self.wifi_error.clear()
        }
        if state == "failed" {
            if let Some(n) = &self.rt.net {
                self.rt
                    .failed
                    .entry((n.ssid.clone(), n.bssid.to_ascii_uppercase(), n.channel))
                    .or_insert(now);
                if self.rt.manual
                    && !self.scanning
                    && self
                        .rt
                        .scan_at
                        .is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(20))
                {
                    self.rt.pending_join = Some(json!({"ssid":n.ssid,"retry":true}));
                    self.scan(&self.ssid.clone(), false, now)
                }
            }
        }
    }
}
impl Supervisor {
    pub(super) fn probe(&self, now: Instant) {
        let (id, joined, epoch, fixed, repair) = {
            let mut s = self.lock();
            let (Some(id), Some(j)) = (s.config.station_tap_id, s.rt.joined) else {
                return;
            };
            let fixed = s.fixed_station_active();
            // The normal 20 s DHCP grace + 15 s poll interval can leave just
            // one probe before the hard 50 s deadline. During the one fixed
            // rejoin retry sooner, but never count early misses as failures.
            let repair = match s.rt.fixed.gateway {
                Repair::Waiting(start) if fixed => Some(start),
                _ => None,
            };
            let (grace, interval) = if repair.is_some() { (5, 5) } else { (20, 15) };
            if !s.rt.station
                || !s.rt.wanted
                || s.mode_changing
                || now.saturating_duration_since(j) < Duration::from_secs(grace)
                || s.rt.yield_until.is_some_and(|t| now < t)
                || s.rt
                    .probe
                    .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(interval))
            {
                return;
            }
            s.rt.probe = Some(now);
            (id, j, s.rt.epoch, fixed, repair)
        };
        let reply = self.hw.ping(id);
        // The rejoin command itself and "wifi connected" are not proof of a
        // working path. Do not let a cached OS hint on the old join acknowledge
        // a command that never arrived. A real ICMP reply is still sufficient.
        let alternate = fixed
            && repair.is_none_or(|start| joined > start)
            && matches!(reply, Gateway::Silent(ip) if self.hw.station_online(id, ip));
        let mut s = self.lock();
        if s.rt.epoch != epoch
            || s.rt.joined != Some(joined)
            || s.config.station_tap_id != Some(id)
            || !s.rt.wanted
            || s.fixed_station_active() != fixed
        {
            return;
        }
        let echo = matches!(reply, Gateway::Alive(_));
        let alive = echo || alternate;
        if fixed && alternate != s.rt.fixed.gateway_alternate {
            s.rt.fixed.gateway_alternate = alternate;
            if alternate {
                s.note("rtw8922-sta: gateway-alternate");
            } else if !echo {
                // A router which has never replied to ICMP must not trigger
                // takeover/rejoin loops, but a lapsed hint cannot keep HE or
                // automatic sleep re-entry eligible on an unverified path.
                if s.rt.gateway.is_none_or(|ip| !s.rt.answered.contains(&ip)) {
                    s.rt.confirmed = false;
                }
            }
        }
        if repair.is_some() && !alive {
            // Keep the original deadline, including while the route is absent.
            // Four short-interval misses must not abort a live repair early.
            s.rt.fixed.missing = matches!(reply, Gateway::Missing);
            return;
        }
        match reply {
            Gateway::Missing => {
                if now.saturating_duration_since(joined) <= Duration::from_secs(90) {
                    return;
                }
                if fixed {
                    s.rt.fixed.missing = true;
                }
            }
            Gateway::Alive(ip) | Gateway::Silent(ip) => {
                if s.rt.gateway != Some(ip) {
                    s.rt.gateway = Some(ip);
                    s.rt.fixed.missing = false;
                    s.rt.failures = 0
                }
                if alive {
                    if echo {
                        s.rt.answered.insert(ip);
                    }
                    s.rt.failures = 0;
                    if fixed {
                        s.rt.fixed.missing = false;
                        if s.rt.fixed.gateway.waiting() {
                            s.rt.fixed.gateway = Repair::Used;
                            s.note("rtw8922-sta: gateway-recovered");
                        }
                    }
                    if !s.rt.confirmed {
                        if !fixed {
                            let ssid = s.ssid.clone();
                            let manual = s.rt.manual;
                            s.rt.known.confirm_connection(&ssid, manual, now_ms());
                        }
                        s.rt.confirmed = true
                    }
                } else if !s.rt.answered.contains(&ip) {
                    return;
                }
            }
        }
        if !alive {
            s.rt.failures += 1;
            if s.rt.retained && s.rt.failures >= 4 {
                s.stop()
            } else if s.rt.failures >= 4 && fixed {
                // Use the same WifiStation command as Intel/MediaTek, but never
                // reset the whole radio. Only retry a previously working link
                // with a route, once. The watchdog bounds even a lost command.
                if s.rt.fixed.gateway == Repair::Available
                    && !s.rt.fixed.missing
                    && !s.rt.fixed.awdl.waiting()
                    && s.rt.confirmed
                    && s.wifi == "connected"
                {
                    s.rt.fixed.gateway = Repair::Waiting(now);
                    s.rt.failures = 0;
                    s.rt.confirmed = false;
                    s.note("rtw8922-sta: gateway-rejoin");
                    s.rt.commands.push_back("rejoin".into());
                } else {
                    s.fault("RTL8922AE Wi-Fi gateway unavailable".into(), now);
                }
            } else if s.rt.failures == 4 {
                s.note("the gateway does not answer; joining Wi-Fi again");
                s.rt.commands.push_back("rejoin".into())
            } else if s.rt.failures >= 8 {
                s.rt.failures = 0;
                s.note("the gateway still does not answer; restarting the radio");
                s.relaunch()
            }
        }
        drop(s);
        if echo {
            self.hw.dns(id, joined)
        }
    }
}
