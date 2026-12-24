// SPDX-License-Identifier: GPL-2.0-only
use super::*;
use crate::control_parser::normalize_radio_line;
fn age(now: Instant, t: Instant) -> Duration {
    now.saturating_duration_since(t)
}
fn seconds(n: u64) -> Duration {
    Duration::from_secs(n)
}
fn bss(v: &Value) -> Option<WifiAp> {
    let ssid = v["ssid"].as_str().map(str::to_owned).or_else(|| {
        Some(String::from_utf8_lossy(&hex::decode(v["ssid_hex"].as_str()?).ok()?).into_owned())
    })?;
    let bssid = v["bssid"].as_str().filter(|v| !v.is_empty())?;
    Some(WifiAp::new(
        ssid,
        bssid,
        v["channel"].as_i64()?.try_into().ok()?,
        v["dbm"].as_i64()?.try_into().ok()?,
        v["security"].as_str().unwrap_or(""),
    ))
}
fn event(text: &str) -> Value {
    if text.starts_with('{') {
        return serde_json::from_str(text).unwrap_or_default();
    }
    if text.contains("transmitting allowed here") {
        return json!({"event":"channel","state":"active"});
    }
    let Some(rest) = text.strip_prefix("event: ") else {
        return Value::Null;
    };
    let (kind, arg) = rest.split_once(' ').unwrap_or((rest, ""));
    match kind {
        "bss" => {
            let f: Vec<_> = arg.split(' ').collect();
            if f.len() != 5 {
                return Value::Null;
            }
            json!({"event":"bss","bssid":f[0],"channel":f[1].parse::<i32>().ok(),"dbm":f[2].parse::<i32>().ok(),"security":f[3],"ssid_hex":f[4]})
        }
        "wifi" => json!({"event":"wifi","state":arg}),
        "wifi-unsupported" => json!({"event":"wifi","state":"unsupported","reason":arg}),
        "wifi-yield" => json!({"event":"wifi_yield","on":arg=="on"}),
        "channel" => json!({"event":"channel","state":arg.split_whitespace().last()}),
        "peer-country" | "country" => json!({"event":"peer","country":arg}),
        "peer-sequence" => {
            json!({"event":"peer","sequence":arg.split_once(' ').map(|(_,s)|s.split(',').filter_map(|n|n.trim().parse::<i32>().ok()).collect::<Vec<_>>())})
        }
        "peer-channel" => json!({"event":"peer","channel":arg.parse::<i32>().ok()}),
        "scan-started" | "scan-done" | "scan-interrupted" => {
            json!({"event":"scan","state":&kind[5..],"reason":arg})
        }
        _ => Value::Null,
    }
}
impl SupervisorInner {
    /// Parses `awdld` output for activity timestamps and throttles repetitive
    /// `"unhandled frame"` warnings (matching `Supervisor.Lines.cs`: first line
    /// is logged once, then one summary per minute so `service.log` and MCP
    /// buffers are not flooded on noisy links, e.g. #537).
    fn awdl_line<'a>(&mut self, line: &'a str, now: Instant) -> Option<std::borrow::Cow<'a, str>> {
        if line.contains("unhandled frame") {
            match self.rt.unhandled_at {
                None => {
                    self.rt.unhandled_at = Some(now);
                    return Some(std::borrow::Cow::Owned(format!(
                        "{line} (repeats are counted once a minute)"
                    )));
                }
                Some(since) => {
                    self.rt.unhandled_count = self.rt.unhandled_count.saturating_add(1);
                    if now.saturating_duration_since(since) >= seconds(60) {
                        let count = std::mem::take(&mut self.rt.unhandled_count);
                        self.rt.unhandled_at = Some(now);
                        return Some(std::borrow::Cow::Owned(format!(
                            "{count} more unhandled frames"
                        )));
                    }
                    return None;
                }
            }
        }
        let count = |pattern| {
            line.split_once(pattern).and_then(|(_, v)| {
                v.split_whitespace()
                    .next()?
                    .trim_end_matches(',')
                    .parse::<u64>()
                    .ok()
            })
        };
        let unicast = count("| unicast rx ");
        if let Some(v) = unicast {
            if self.rt.unicast.replace(v).is_some_and(|old| old < v) {
                self.last_data = now;
                self.last_use = now
            }
        }
        if line.contains("| rx action ") {
            if let Some(v) = count(", data ") {
                if self.rt.awdl_data.replace(v).is_some_and(|old| old < v) && unicast.is_none() {
                    self.last_data = now;
                    self.last_use = now
                }
            }
        }
        Some(std::borrow::Cow::Borrowed(line))
    }
    pub(super) fn fault(&mut self, detail: String, now: Instant) {
        self.state = RadioState::Error;
        self.detail = detail;
        self.mode_changing = false;
        // A lost firmware ACK can leave the second identity partially applied.
        // Return the card through the normal stop path instead of retrying it.
        if self.fixed_concurrent() {
            // Stable markers for the offline card lab. Do not include the
            // process message, network name, addresses or config path.
            if self.fixed_station_active() {
                let reason = match self.detail.as_str() {
                    "radio exited" => "radio-exit",
                    "awdld exited" => "awdl-exit",
                    "radio startup timed out" => "start-timeout",
                    "RTL8922AE Wi-Fi association timed out" => "association-timeout",
                    "RTL8922AE Wi-Fi gateway unavailable" if self.rt.fixed.missing => "gateway-missing",
                    "RTL8922AE Wi-Fi gateway unavailable" => "gateway-silent",
                    "RTL8922AE Wi-Fi rejoin timed out" => "gateway-timeout",
                    "RTL8922AE AWDL reconnect timed out" => "awdl-timeout",
                    "RTL8922AE cannot keep the current Wi-Fi connection" => "unsupported",
                    _ => "other-fault",
                };
                self.note(format!("rtw8922-sta: {reason}"));
            }
            self.rt.hold = true;
        }
        if self.rt.hold || self.rt.retries >= 5 {
            if !self.rt.hold {
                if self.detail.to_ascii_lowercase().contains("dma")
                    || self.detail.contains("lockable 4 KiB")
                {
                    self.rt.dma_until = Some(now + seconds(60))
                }
                self.note(format!("last failure: {}", self.detail));
                if self.detail != crate::control_parser::FRAGMENTED_DMA {
                    self.detail = "the radio keeps failing".into()
                }
            }
            self.note(format!("{}; giving the card back", self.detail));
            self.rt.hold = true;
            self.stop()
        } else {
            let wait = (5u64 << self.rt.retries).min(30);
            self.note(format!(
                "start failed: {}; trying again in {wait} s",
                self.detail
            ));
            self.rt.retry_at = Some(now + seconds(wait))
        }
    }
    fn fallback(&self, now: Instant) -> bool {
        AwdlChannelPolicy::quiet_channel_fallback(
            self.channel,
            self.config.peer_visits_149,
            age(now, self.last_awdl_heard),
            age(now, self.started_at),
            age(now, self.last_data),
            self.rx_awdl > 0,
            self.effective_pin(),
        )
    }
    /// Looks after the card once Windows has woken; true when that queued work.
    fn wake_up(&mut self, at: Instant, now: Instant) -> bool {
        if self.rt.shutdown || self.rt.stopping {
            return false;
        }
        if !self.rt.wanted {
            // Sleep can revive a card that had fallen off the PCIe bus (#338).
            if self.config.card_off_bus {
                self.queue(Work::Return)
            }
            return self.config.card_off_bus;
        }
        // Windows reports one wake more than once, and a little late.
        if self.state == RadioState::Off || at < self.started_at + seconds(5) {
            return false;
        }
        if self.fixed_concurrent() {
            // Always restore Windows first. 'at' may precede a long sleep:
            // start the bounded re-entry window on this worker tick instead.
            let plan = resume::Reentry::after_sleep(self, now);
            self.note("rtw8922-sta: resume");
            self.mode(NetMode::Off, now);
            self.rt.reentry = plan;
        } else if self.rt.retained {
            self.stop()
        } else {
            self.rt.retries = 0;
            self.rt.failures = 0;
            self.relaunch()
        }
        self.rt.pending.is_some()
    }
    fn auto_scan_delay(&self) -> Duration {
        if self.traits().slow_scan {
            seconds((30u64 << self.rt.slow_scans.min(4)).min(300))
        } else {
            seconds(30)
        }
    }
    fn auto_scan_ready(&self, now: Instant) -> bool {
        let delay = self.auto_scan_delay();
        self.effective_mode() == NetMode::Concurrent
            && !self.mode_changing
            && !self.rt.user_off
            && self.wifi != "connected"
            && !self.scanning
            && self.rt.down.is_none_or(|t| age(now, t) > seconds(20))
            && self.rt.scan_at.is_none_or(|t| age(now, t) > delay)
            && self.rt.scan_backoff_at.is_none_or(|t| age(now, t) > delay)
            && (!self.traits().slow_scan
                || age(now, self.last_use) > seconds(10)
                    && self
                        .rt
                        .known
                        .all()
                        .iter()
                        .any(|k| k.has_key() && k.auto_connect))
    }
    fn watch(&mut self, now: Instant, radio: bool, awdl: bool, tap: bool, wired: bool) {
        if self.rt.pending.is_some() {
            return;
        }
        if self.rt.woke.take().is_some_and(|at| self.wake_up(at, now)) {
            return;
        }
        if let Some(t) = self.rt.retry_at {
            if now >= t {
                if self.rt.stopping {
                    self.queue(Work::Return)
                } else if self.rt.wanted {
                    self.rt.retries += 1;
                    self.relaunch()
                }
            }
            return;
        }
        if !self.rt.wanted {
            return;
        }
        if let Some((resume, version, start)) = self.rt.switch {
            if !radio || !tap || self.wifi != "connected" || age(now, start) >= seconds(5) {
                self.switch_failed()
            } else if awdl_pipe_confirmed(
                resume,
                self.awdl_attached,
                true,
                version,
                self.rt.version,
            ) && resume == awdl
            {
                self.switched(resume)
            }
            return;
        }
        if self.rt.retained {
            if !radio || self.wifi != "connected" {
                self.stop()
            }
            return;
        }
        // RTL8821 family radios can apply PHY/RF tables for ~50 s before they
        // announce "ready on channel"; awdld only waits ~15 s for the radio's
        // greeting, so it starts after the radio is ready, and the radio gets
        // a longer startup budget than the faster cards.
        let slow_start = self.rt.card.as_ref().is_some_and(|c| {
            matches!(
                c.profile.chip,
                crate::card_catalog::ChipKind::Rtl8821Usb
                    | crate::card_catalog::ChipKind::Rtl8821
                    | crate::card_catalog::ChipKind::Plugin  // nekodrop: plugin card, same slow start
            )
        });
        let startup_timed_out = self.state == RadioState::Starting
            && age(now, self.started_at) > if slow_start { seconds(180) } else { seconds(60) };
        if !radio || self.state == RadioState::On && !awdl || startup_timed_out {
            self.fault(
                if !radio {
                    "radio exited"
                } else if !awdl && !startup_timed_out {
                    "awdld exited"
                } else {
                    "radio startup timed out"
                }
                .into(),
                now,
            );
            return;
        }
        if self.state != RadioState::On {
            return;
        }
        if self.fixed_station_active() {
            if let Some(deadline) = self.rt.fixed.verify_resume_by {
                if self.rt.confirmed && self.awdl_attached && self.wifi == "connected" {
                    self.rt.fixed.verify_resume_by = None;
                    self.note("rtw8922-sta: resume-confirmed");
                } else if now >= deadline {
                    self.note("rtw8922-sta: resume-timeout");
                    self.mode(NetMode::Off, now);
                    return;
                }
            }
            // The shared station has 15 s to associate. Probe a repaired link
            // more often, without extending the deadline on repeated events,
            // an absent route or an unresponsive gateway.
            if self.rt.fixed.gateway.expired(now, seconds(50)) {
                self.note(match self.rt.fixed.gateway {
                    Repair::Waiting(start) if self.rt.joined.is_none_or(|j| j <= start) =>
                        "rtw8922-sta: gateway-no-join",
                    _ if self.rt.fixed.missing => "rtw8922-sta: gateway-no-route",
                    _ => "rtw8922-sta: gateway-no-reply",
                });
                self.fault("RTL8922AE Wi-Fi rejoin timed out".into(), now);
                return;
            }
            if self.rt.fixed.awdl.expired(now, seconds(15)) {
                self.fault("RTL8922AE AWDL reconnect timed out".into(), now);
                return;
            }
        }
        // The pinned RTL8922AE experiment cannot scan for another AP. Allow
        // the radio's 15 s association attempt, but do not hold the card forever.
        if self.fixed_station_active() && self.wifi != "connected" {
            let down = *self.rt.down.get_or_insert(now);
            if age(now, down) > seconds(20) {
                self.fault("RTL8922AE Wi-Fi association timed out".into(), now);
            }
            return;
        }
        if age(now, self.started_at) > seconds(120) {
            self.rt.retries = 0
        }
        if self.scanning
            && self
                .rt
                .scan_start
                .is_some_and(|t| age(now, t) > seconds(30))
        {
            self.scanning = false;
            self.rt.rows.clear()
        }
        if !self.visible_panels.is_empty() {
            self.last_use = now
        }
        let quick = self.config.quick_release_ondemand && self.rt.quick.is_some_and(|t| now >= t);
        if self.effective_mode() == NetMode::OnDemand
            && (quick
                || age(now, self.last_use)
                    > seconds(self.config.idle_seconds.clamp(15, 600) as u64))
        {
            self.note(if quick {
                "stopping: the transfer is done"
            } else {
                "stopping: idle"
            });
            self.passive_wake_gate.begin_hand_back(now, quick);
            self.stop();
            return;
        }
        if self.effective_pin() == 0 {
            let passive = self.traits().passive_channel_fallback
                && self.rt.passive.is_some_and(|t| age(now, t) >= seconds(30))
                && self.channel > 14
                && self.rx_to_us == 0
                && self.wifi != "connected";
            if passive || self.fallback(now) {
                self.rt.peer = None;
                self.rt.avoid5 = true;
                self.config.peer_channel = 0;
                self.note(format!(
                    "channel {} is not usable here; moving to 6",
                    self.channel
                ));
                self.queue(Work::Launch(6));
                return;
            }
            if let Some((ch, t)) = self.rt.peer {
                if ch != self.channel
                    && AwdlChannelPolicy::channel_move_ready(
                        matches!(self.channel, 44 | 149),
                        age(now, self.last_data),
                        age(now, t),
                        age(now, self.started_at),
                        age(now, self.last_awdl_heard),
                    )
                {
                    self.note(format!("peer uses channel {ch}; moving there"));
                    self.queue(Work::Launch(ch));
                    return;
                }
            }
        }
        if !wired && self.auto_scan_ready(now) {
            if self.traits().slow_scan {
                self.rt.slow_scans = (self.rt.slow_scans + 1).min(4)
            }
            self.scan("", true, now)
        }
    }
}
impl Supervisor {
    pub fn ingest_radio_line(&self, line: &str, now: Instant) -> Vec<RadioControlEvent> {
        let text = normalize_radio_line(line).trim();
        let v = event(text);
        let mut parsed = if text.starts_with("event: ") {
            parse_radio_line(&v.to_string())
        } else {
            parse_radio_line(line)
        };
        if let Some(mac) = crate::tap_mac::mt7925_firmware_mac(text) {
            parsed.push(RadioControlEvent::FactoryMac { mac })
        }

        let wired = v["state"] == "done" && self.hw.wired();
        let mut s = self.lock();
        let mut save = false;
        let mut changed = false;
        if matches!(line.trim(), "rtw8922-he80: rx-ready" | "radio: rtw8922-he80: rx-ready")
            && s.fixed_station_active()
        {
            s.rt.fixed.he80_ready = true;
        }
        if matches!(line.trim(), "rtw8922-he80: rx-observed" | "radio: rtw8922-he80: rx-observed")
            && s.fixed_station_active() && s.rt.he && s.awdl_attached
            && s.rt.fixed.he80_ready && s.rt.fixed.attach_by.is_none()
            && !s.rt.fixed.he80_observed
        {
            s.rt.fixed.he80_observed = true;
            changed = true;
        }
        match v["event"].as_str() {
            Some("bss") => {
                if let Some(ap) =
                    bss(&v).filter(|a| selection::supports(a, s.caps.station_on_24ghz))
                {
                    s.rt.rows.push(ap)
                }
            }
            Some("peer") => {
                if let Some(country) = v["country"].as_str().filter(|c| c.len() == 2) {
                    if s.config.country != country {
                        s.config.country = country.into();
                        changed = true;
                        save = true
                    }
                }
                if v["sequence"]
                    .as_array()
                    .is_some_and(|a| a.contains(&json!(149)))
                    || v["channel"] == 149
                {
                    s.config.peer_visits_149 = true;
                    save = true
                }
                if let Some(ch @ (44 | 149)) = v["channel"].as_i64() {
                    let ch = ch as i32;
                    if s.effective_pin() == 0 && !s.rt.avoid5 {
                        if s.rt.peer.is_none_or(|p| p.0 != ch) {
                            s.rt.peer = Some((ch, now))
                        }
                        if s.channel == ch {
                            s.config.peer_channel = ch;
                            save = true
                        }
                    }
                }
            }
            Some("channel") => {
                if v["state"] == "active" {
                    s.rt.passive = None
                } else if v["state"] == "passive" {
                    s.rt.passive = Some(now)
                }
            }
            Some("wifi_yield") => s.rt.yield_until = Some(now + seconds(30)),
            _ => {}
        }
        for ev in &parsed {
            use RadioControlEvent::*;
            match ev {
                Ready { channel } => {
                    if s.state != RadioState::On {
                        s.last_use = now
                    }
                    s.state = RadioState::On;
                    s.mode_changing = false;
                    s.rt.retry_at = None;
                    if s.config.card_off_bus {
                        s.config.card_off_bus = false;
                        save = true
                    }
                    if let Some(ch) = channel {
                        s.channel = *ch
                    }
                    if let Some(name) = s.rt.pending_scan.take() {
                        s.rt.down = None;
                        let background = s.rt.pending_join.is_none();
                        s.scan(&name, background, now)
                    }
                    changed = true;
                }
                Channel { channel } => {
                    s.channel = *channel;
                    changed = true
                }
                Client { attached } => {
                    s.awdl_attached = *attached;
                    if !*attached {
                        s.rt.fixed.he80_observed = false;
                        s.cancel_fixed_phy();
                    }
                    if *attached && s.rt.fixed.attach_by.is_some_and(|deadline| now < deadline) {
                        s.rt.fixed.attach_by = None;
                        s.note("rtw8922-sta: phy-attached");
                    }
                    if *attached && s.fixed_station_active() && s.rt.fixed.awdl.waiting()
                        && !s.rt.fixed.awdl.expired(now, seconds(15))
                    {
                        s.rt.fixed.awdl = Repair::Used;
                        s.note("rtw8922-sta: awdl-recovered");
                    }
                    s.rt.version += 1
                }
                FactoryMac { mac } => {
                    if let Some(c) = &s.rt.card {
                        let id = c.instance_id.clone();
                        s.config.hardware_mac_card = id;
                        s.config.hardware_mac = mac.clone();
                        save = true
                    }
                }
                Wifi { state } => {
                    s.wifi_state(state, v["reason"].as_str().unwrap_or(""), now);
                    changed = true;
                    save |= state == "unsupported"
                }
                Scan { state, frames } => {
                    if let Some(f) = frames {
                        s.rx_deaf.scanned(*f)
                    }
                    match state.as_deref() {
                        Some("done") => {
                            s.after_scan(now, wired);
                            changed = true;
                            save |= s.rt.stopping
                        }
                        Some("interrupted") => {
                            s.scanning = false;
                            s.rt.rows.clear();
                            s.rt.scan_backoff_at = Some(now);
                            if let Some(pc) = s.rt.pending_join.take() {
                                if v["reason"] == "air-drop" {
                                    s.scan(pc["ssid"].as_str().unwrap_or(""), false, now);
                                    s.rt.pending_join = Some(pc)
                                } else {
                                    s.wifi_error =
                                        "could not return to the AirDrop channel during the scan"
                                            .into()
                                }
                            }
                            changed = true
                        }
                        _ => {}
                    }
                }
                Stats {
                    rx_frames,
                    rx_to_us,
                    rx_awdl,
                    tx_submitted,
                    tx_done,
                    tx_failed,
                } => {
                    if let Some(n) = rx_to_us {
                        if *n > s.rx_to_us {
                            s.last_data = now;
                            s.last_use = now
                        }
                        s.rx_to_us = *n
                    }
                    if let Some(n) = rx_awdl {
                        if *n > s.rx_awdl {
                            s.last_awdl_heard = now
                        }
                        s.rx_awdl = *n
                    }
                    let ch = s.channel;
                    if let Some(n) = rx_frames {
                        changed |= s.rx_deaf.observe(*n, ch, now)
                    }
                    if let (Some(sub), Some(done)) = (tx_submitted, tx_done) {
                        if s.state == RadioState::On
                            && s.rt.wanted
                            && s.tx_stall.observe(*sub, *done, tx_failed.unwrap_or(0), now)
                        {
                            s.stop_trial(now);
                            if ch > 14
                                && s.config.ax201_sof_narrow_149.is_none()
                                && s.rt.card.as_ref().is_some_and(|c| {
                                    crate::card_catalog::is_ax201_sof_hr_7a70(&c.profile)
                                })
                            {
                                s.config.ax201_sof_narrow_149 = Some(true);
                                save = true;
                                s.rt.stall = Some(now);
                                s.note(format!(
                                    "AX201 (SoF/HR2 7A70) stopped sending at 80 MHz; switching channel {ch} to 20 MHz"
                                ));
                                s.queue(Work::Launch(ch));
                                changed = true;
                            } else {
                                let again = s.rt.stall.is_some_and(|t| {
                                    age(now, t) < AwdlChannelPolicy::TX_STALL_COOLDOWN
                                });
                                let next = AwdlChannelPolicy::tx_stall_channel(
                                    ch,
                                    s.config.start_channel,
                                    s.effective_pin(),
                                    again,
                                );
                                if next > 0 {
                                    s.rt.stall = Some(now);
                                    s.note(format!(
                                        "the radio stopped sending; restarting it on channel {next}"
                                    ));
                                    s.queue(Work::Launch(next));
                                    changed = true
                                }
                            }
                            s.tx_stall.reset()
                        }
                    }
                }
                Fault { kind, detail } => {
                    let mut msg = detail.clone();
                    if kind == "off_bus" {
                        s.config.card_off_bus = true;
                        save = true;
                        s.rt.hold = true
                    }
                    if kind == "early_firmware"
                        && (!s.traits().early_firmware_fault
                            || age(now, s.started_at) > seconds(30))
                    {
                        continue;
                    }
                    if kind == "early_firmware" {
                        s.rt.hold = true;
                        msg =
                            "The Wi-Fi firmware stopped during startup. Select Retry to try again."
                                .into()
                    }
                    s.fault(msg, now);
                    changed = true
                }
            }
        }
        if save {
            self.save(&s)
        }
        drop(s);
        if changed {
            self.publish()
        }
        parsed
    }
    /// awdld found no IPv6 on awdl0: says why in the log, and starts again once mended (#504).
    fn repair_awdl_ipv6(&self) {
        let epoch = {
            let mut s = self.lock();
            if std::mem::replace(&mut s.rt.ipv6_checked, true) {
                return;
            }
            s.rt.epoch
        };
        let (hw, inner) = (self.hw.clone(), self.inner.clone());
        self.hw.background(Box::new(move || {
            let state = hw.repair_awdl_ipv6();
            let mut s = inner.lock().unwrap_or_else(|e| e.into_inner());
            s.note(crate::awdl_ipv6::message(state));
            if state == crate::awdl_ipv6::Ipv6::Repaired && s.rt.epoch == epoch {
                s.relaunch()
            }
        }));
    }
    // A PHY advertisement is an awdld-only change. Keep the radio, TAP,
    // station identity and gateway evidence live. A new pipe attachment is
    // mandatory; on failure give the baseline child exactly one chance.
    fn apply_fixed_he80(&self, now: Instant) {
        let (epoch, traits, enable, request) = {
            let mut s = self.lock();
            let request = s.rt.fixed.he80_request;
            let expired = s.rt.fixed.attach_by.is_some_and(|until| now >= until);
            if !s.fixed_station_active() || !s.rt.wanted || s.rt.pending.is_some()
                || s.rt.woke.is_some() || s.rt.retry_at.is_some()
            {
                s.cancel_fixed_phy();
                return;
            }
            let enable = if expired {
                s.rt.fixed.attach_by = None;
                if !s.rt.he {
                    s.fault("RTL8922AE AWDL reconnect timed out".into(), now);
                    return;
                }
                s.rt.fixed.phy_outcome = Some("fallback");
                s.note("rtw8922-sta: he-fallback");
                false
            } else {
                let Some(trial) = request else { return };
                if !s.fixed_he80_ready() || trial.last_data != s.last_data
                    || age(now, trial.since) >= seconds(10)
                {
                    s.cancel_fixed_phy();
                    return;
                }
                // Do not drop a click just because the last transfer ended
                // <5 s ago. No extra time is granted for newly arrived data.
                if age(now, s.last_data) < seconds(5) { return; }
                trial.enable
            };
            (s.rt.epoch, s.traits(), enable, request)
        };
        let supported = !enable || self.hw.supports_he80_rx();
        let alive = self.hw.alive(true) && self.hw.alive(false);
        {
            // Capability probing runs without the state lock. Re-check
            // cancellations, mode changes and new traffic before stopping.
            let mut s = self.lock();
            if s.rt.epoch != epoch || s.rt.fixed.he80_request != request { return; }
            if !alive || request.is_some_and(|trial| {
                !s.fixed_he80_ready() || trial.last_data != s.last_data
            }) {
                s.cancel_fixed_phy();
                return;
            }
            s.rt.fixed.he80_request = None;
            if !supported {
                s.rt.fixed.he80_ready = false;
                s.rt.fixed.phy_outcome = Some("unavailable");
                s.note("rtw8922-sta: he-unavailable");
                return;
            }
        }
        let stopped = self.hw.stop(traits, true);
        let mut s = self.lock();
        if s.rt.epoch != epoch { return; }
        if !stopped {
            s.rt.fixed.phy_outcome = Some("failed");
            s.note("rtw8922-sta: phy-stop-failed");
            return;
        }
        s.rt.fixed.he80_observed = false;
        s.rt.he = enable;
        s.rt.awdl_started = false;
        s.awdl_attached = false;
        s.rt.fixed.attach_by = Some(now + seconds(15));
        s.rt.awdl_data = None;
        s.rt.unicast = None;
        s.note(if enable { "rtw8922-sta: he-start" } else { "rtw8922-sta: vht-start" });
    }

    pub fn tick(&self, now: Instant) {
        {
            let mut s = self.lock();
            if let Some((_, until, _, _)) = s.trial {
                if now >= until || s.state == RadioState::Error || s.rx_deaf.is_deaf()
                    || !s.concurrent_fallback.is_empty() || s.config.card_off_bus {
                    s.stop_trial(now);
                }
            }
        }
        let _gate = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        let before = self.snapshot();
        for output in self.hw.output() {
            let log_line = {
                let mut s = self.lock();
                if output.generation != s.rt.generation {
                    continue;
                }
                if !s.rt.wanted
                    || s.rt.retry_at.is_some()
                    || matches!(s.rt.pending, Some(Work::Launch(_) | Work::Return))
                {
                    if output.radio
                        && parse_radio_line(&output.line).iter().any(
                            |v| matches!(v,RadioControlEvent::Fault{kind,..} if kind=="off_bus"),
                        )
                    {
                        s.config.card_off_bus = true;
                        self.save(&s)
                    }
                    continue;
                }
                if output.radio {
                    Some(std::borrow::Cow::Borrowed(output.line.as_str()))
                } else {
                    s.awdl_line(&output.line, now)
                }
            };
            if let Some(logged) = log_line {
                self.log(&format!(
                    "{}: {logged}",
                    if output.radio { "radio" } else { "awdld" },
                ));
            }
            if output.radio {
                self.ingest_radio_line(&output.line, now);
            } else if crate::awdl_ipv6::is_missing(&output.line) {
                self.repair_awdl_ipv6();
            }
        }
        self.apply_fixed_he80(now);
        let (need, check) = {
            let s = self.lock();
            (
                s.rt.wanted && s.rt.pending.is_none(),
                s.config.station_tap_id.filter(|_| s.rt.switch.is_some()),
            )
        };
        let radio = need && self.hw.alive(true);
        let mut awdl = need && self.hw.alive(false);
        let start = {
            let mut s = self.lock();
            // RTL8821 family radios can apply PHY/RF tables for ~50 s before they
            // announce ready; awdld times out after ~15 s waiting for that
            // greeting, so start it only once the radio is ready. Faster cards
            // keep the 10 s head start they have always had.
            let slow_start = s.rt.card.as_ref().is_some_and(|c| {
                matches!(
                    c.profile.chip,
                    crate::card_catalog::ChipKind::Rtl8821Usb
                        | crate::card_catalog::ChipKind::Rtl8821
                        | crate::card_catalog::ChipKind::Plugin  // nekodrop: plugin card, same slow start
                )
            });
            let can_start = need && radio
                && !awdl
                && (s.state == RadioState::On
                    || s.state == RadioState::Starting
                        && age(now, s.started_at) >= seconds(10)
                        && !slow_start)
                && s.rt.switch.is_none()
                && !s.rt.retained
                && s.rt.retry_at.is_none();
            // An exited AWDL child need not take down the user's working
            // Internet link. Retry just that child once, and require a new
            // pipe attachment. Never race an explicit return or a wake.
            if can_start
                && s.rt.awdl_started
                && s.fixed_station_active()
                && s.rt.wanted && s.rt.pending.is_none() && s.rt.woke.is_none()
                && s.state == RadioState::On && s.wifi == "connected"
                && s.rt.confirmed && s.rt.failures == 0
                && s.rt.fixed.awdl == Repair::Available
                && !s.rt.fixed.gateway.waiting()
            {
                s.rt.fixed.awdl = Repair::Waiting(now);
                if s.rt.he {
                    s.rt.he = false;
                    s.rt.fixed.he80_observed = false;
                    s.rt.fixed.phy_outcome = Some("fallback");
                    s.note("rtw8922-sta: he-fallback");
                }
                s.rt.fixed.attach_by = None;
                s.awdl_attached = false;
                s.note("rtw8922-sta: awdl-restart");
                true
            } else {
                can_start && !s.rt.awdl_started
            }
        };
        if start {
            let mut result = self.start_awdl();
            if result.is_err() {
                let mut s = self.lock();
                if s.fixed_station_active() && s.rt.he && s.rt.wanted && s.rt.pending.is_none() {
                    s.rt.he = false;
                    s.rt.fixed.he80_observed = false;
                    s.rt.fixed.phy_outcome = Some("fallback");
                    s.note("rtw8922-sta: he-fallback");
                    drop(s);
                    result = self.start_awdl();
                }
            }
            match result {
                Ok(()) => {
                    self.lock().rt.awdl_started = true;
                    awdl = true
                }
                Err(e) => self.lock().fault(e, now),
            }
        }
        let tap = check.is_some_and(|id| self.hw.has_gateway(id));
        let should_scan = {
            let s = self.lock();
            s.rt.wanted && s.state == RadioState::On && s.auto_scan_ready(now)
        };
        let wired = should_scan && self.hw.wired();
        let woke = self.lock().rt.woke.is_some();
        self.lock().watch(now, radio, awdl, tap, wired);
        if woke && self.lock().rt.pending.is_some() {
            self.log("Windows woke from sleep; checking the Wi-Fi card again")
        }
        let reentry = self.poll_reentry(now);
        self.probe(now);
        self.log_notes();
        let (work, epoch, commands) = {
            let mut s = self.lock();
            (
                s.rt.pending.take(),
                s.rt.epoch,
                std::mem::take(&mut s.rt.commands),
            )
        };
        for cmd in commands {
            if self.lock().rt.epoch == epoch {
                self.hw.command(&cmd)
            }
        }
        let result = match work {
            Some(Work::Launch(ch)) => {
                self.lock().rt.awdl_started = false;
                let guard = reentry.filter(|(e, _, _)| *e == epoch)
                    .map(|(_, target, after_sleep)| (target, after_sleep));
                self.launch(epoch, ch, now, guard)
            }
            Some(Work::Return) => self.hand_back(epoch, now),
            Some(Work::Switch(resume)) => {
                self.switch(epoch, resume, now);
                Ok(())
            }
            None => Ok(()),
        };
        if let Err(e) = result {
            self.log(&e);
            let mut s = self.lock();
            if s.rt.epoch == epoch {
                if work == Some(Work::Return) {
                    s.cancel_reentry();
                    s.rt.proxy_ready = false;
                    s.state = RadioState::Error;
                    s.rt.stopping = false;
                    s.rt.quit_return = false;
                    s.mode_changing = false;
                    s.detail = e
                } else {
                    s.fault(e, now)
                }
            }
        }
        self.log_notes();
        let snap = self.snapshot();
        if snap != before {
            self.emit_change(&snap)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awdl_unhandled_frame_warnings_are_rate_limited() {
        let t0 = Instant::now();
        let mut inner = SupervisorInner {
            trial: None,
            next_trial: None,
            rt: SupervisorRuntime::new(KnownNetworks::memory(), t0),
            config: ServiceConfig::default(),
            state: RadioState::On,
            mode_changing: false,
            channel: 149,
            detail: String::new(),
            wifi: String::new(),
            ssid: String::new(),
            wifi_error: String::new(),
            concurrent_fallback: String::new(),
            scanning: false,
            card_name: String::new(),
            active_profile: None,
            caps: AdapterCapabilities::INTEL_DEFAULT,
            profiles: builtin_profiles(),
            visible_panels: HashSet::new(),
            radio_holds: HashSet::new(),
            tx_stall: TxStallDetector::new(),
            rx_deaf: RxDeafDetector::new(),
            passive_wake_gate: PassiveWakeGate::new(),
            rx_to_us: 0,
            rx_awdl: 0,
            awdl_attached: false,
            last_use: t0,
            last_data: t0,
            last_awdl_heard: t0,
            started_at: t0,
        };

        let first = inner.awdl_line("19:15:57 WARN : unhandled frame (-3)", t0);
        assert_eq!(
            first.as_deref(),
            Some("19:15:57 WARN : unhandled frame (-3) (repeats are counted once a minute)")
        );

        assert!(inner.awdl_line("19:15:58 WARN : unhandled frame (-3)", t0 + seconds(1)).is_none());
        assert!(inner.awdl_line("19:15:59 WARN : unhandled frame (-3)", t0 + seconds(59)).is_none());

        let normal = inner.awdl_line(
            "19:16:00 INFO : peers 1 | rx action 10, data 5 | unicast rx 3 | sync tree",
            t0 + seconds(59),
        );
        assert_eq!(
            normal.as_deref(),
            Some("19:16:00 INFO : peers 1 | rx action 10, data 5 | unicast rx 3 | sync tree")
        );

        let summary = inner.awdl_line("19:16:57 WARN : unhandled frame (-3)", t0 + seconds(60));
        assert_eq!(summary.as_deref(), Some("3 more unhandled frames"));
        assert!(inner.awdl_line("19:16:58 WARN : unhandled frame (-3)", t0 + seconds(61)).is_none());
    }

    #[test]
    fn multicast_only_awdl_data_does_not_refresh_last_data_when_unicast_is_known() {
        let t0 = Instant::now();
        let mut inner = SupervisorInner {
            trial: None,
            next_trial: None,
            rt: SupervisorRuntime::new(KnownNetworks::memory(), t0),
            config: ServiceConfig::default(),
            state: RadioState::On,
            mode_changing: false,
            channel: 6,
            detail: String::new(),
            wifi: String::new(),
            ssid: String::new(),
            wifi_error: String::new(),
            concurrent_fallback: String::new(),
            scanning: false,
            card_name: String::new(),
            active_profile: None,
            caps: AdapterCapabilities::INTEL_DEFAULT,
            profiles: builtin_profiles(),
            visible_panels: HashSet::new(),
            radio_holds: HashSet::new(),
            tx_stall: TxStallDetector::new(),
            rx_deaf: RxDeafDetector::new(),
            passive_wake_gate: PassiveWakeGate::new(),
            rx_to_us: 0,
            rx_awdl: 0,
            awdl_attached: false,
            last_use: t0,
            last_data: t0,
            last_awdl_heard: t0,
            started_at: t0,
        };

        // Prime initial counters.
        inner.awdl_line(
            "01:25:17 INFO : peers 1 | rx action 6, data 10 | tx action 225, data 85 | unicast rx 0 | sync tree",
            t0 + seconds(5),
        );
        assert_eq!(inner.last_data, t0);

        // Background multicast mDNS increases `data` while `unicast rx` stays 0:
        // must not refresh `last_data` so channel_move_ready can move from ch 6 to 149.
        inner.awdl_line(
            "01:25:22 INFO : peers 1 | rx action 16, data 14 | tx action 310, data 130 | unicast rx 0 | sync tree",
            t0 + seconds(15),
        );
        assert_eq!(inner.last_data, t0);
        assert_eq!(inner.last_use, t0);

        // Real unicast RX traffic refreshes both `last_data` and `last_use`.
        inner.awdl_line(
            "01:25:25 INFO : peers 1 | rx action 20, data 15 | tx action 340, data 140 | unicast rx 1 | sync tree",
            t0 + seconds(20),
        );
        assert_eq!(inner.last_data, t0 + seconds(20));
        assert_eq!(inner.last_use, t0 + seconds(20));
    }
}
