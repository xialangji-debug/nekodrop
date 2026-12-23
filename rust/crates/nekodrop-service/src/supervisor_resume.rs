// SPDX-License-Identifier: GPL-2.0-only
//! One-shot Windows → fixed-channel STA transition. Never keep a key, interface
//! GUID or a pending start in storage. The WLAN interface GUID can change on S3.
use super::*;

#[derive(Clone)]
pub(super) struct Target {
    instance: String,
    ssid: String,
    bssid: String,
    channel: i32,
    tap: Uuid,
}

impl Target {
    fn new(card: &CardInfo, link: &WlanNetwork, tap: Uuid) -> Self {
        Self {
            instance: card.instance_id.clone(),
            ssid: link.ssid.clone(),
            bssid: link.bssid.clone(),
            channel: link.channel,
            tap,
        }
    }

    pub(super) fn matches_card(&self, c: &CardInfo) -> bool {
        c.profile.requires_fixed_station() && self.instance.eq_ignore_ascii_case(&c.instance_id)
    }

    pub(super) fn matches_link(&self, link: &WlanNetwork) -> bool {
        !link.open && link.security == "WPA2-Personal" && link.channel == self.channel
            && link.ssid == self.ssid && link.bssid.eq_ignore_ascii_case(&self.bssid)
    }

    pub(super) fn matches_tap(&self, tap: &Adapter) -> bool {
        self.tap == tap.id && !tap.up
    }
}

pub(super) struct Reentry {
    instance: String,
    before_sleep: Option<Target>,
    deadline: Instant,
    next_check: Instant,
    pub(super) restored: bool,
}

impl Reentry {
    pub(super) fn from_demand(card: &CardInfo, now: Instant) -> Self {
        Self {
            instance: card.instance_id.clone(),
            before_sleep: None,
            deadline: now + Duration::from_secs(60),
            next_check: now,
            restored: false,
        }
    }

    pub(super) fn after_sleep(s: &SupervisorInner, now: Instant) -> Option<Self> {
        // A running, explicitly selected, proven link only. Never turn a
        // passive BLE wake, a startup, a trial or a repair into a takeover.
        if !s.fixed_station_active() || s.state != RadioState::On || s.mode_changing
            || !s.awdl_attached || s.wifi != "connected" || !s.rt.confirmed
            || s.rt.failures != 0 || s.rt.fixed.missing || s.rt.fixed.gateway.waiting()
            || s.rt.fixed.awdl.waiting() || s.rt.fixed.verify_resume_by.is_some()
            || s.rt.fixed.attach_by.is_some() || s.rt.fixed.he80_request.is_some()
            || s.rt.user_off || s.rt.manual || s.rt.hold || s.config.paused_after_quit
            || s.config.card_off_bus || s.trial.is_some()
        {
            return None;
        }
        let card = s.rt.card.as_ref()?;
        let link = s.rt.net.as_ref()?;
        if link.channel != 44 || s.effective_pin() != 44 || link.ssid.is_empty() || link.bssid.is_empty() {
            return None;
        }
        let mut plan = Self::from_demand(card, now);
        plan.before_sleep = Some(Target::new(card, link, s.config.station_tap_id?));
        Some(plan)
    }
}

impl SupervisorInner {
    pub(super) fn cancel_reentry(&mut self) {
        if self.rt.reentry.take().is_some() {
            self.config.mode = NetMode::Off;
            self.rt.follow_windows_channel = false;
            self.note("rtw8922-sta: resume-cancelled");
        }
    }
}

impl Supervisor {
    // Called by the existing worker, not by the power callback. Probe at most
    // once a second without the state lock, and consume the plan before launch.
    pub(super) fn poll_reentry(&self, now: Instant) -> Option<(u64, Target, bool)> {
        let (epoch, instance, before) = {
            let mut s = self.lock();
            let plan = s.rt.reentry.as_ref()?;
            if now >= plan.deadline || s.rt.shutdown || s.rt.hold || s.config.paused_after_quit
                || s.config.card_off_bus || s.rt.user_off || s.state == RadioState::Error
            {
                s.cancel_reentry();
                return None;
            }
            if !plan.restored || s.rt.stopping || s.rt.pending.is_some() || now < plan.next_check {
                return None;
            }
            if !s.fixed_native_idle() || !s.rt.vendor_returned || s.state != RadioState::Off {
                s.cancel_reentry();
                return None;
            }
            let epoch = s.rt.epoch;
            let plan = s.rt.reentry.as_mut()?;
            plan.next_check = now + Duration::from_secs(1);
            (epoch, plan.instance.clone(), plan.before_sleep.clone())
        };
        let card = self.hw.find(Some(&instance))?;
        let id = card.network_interface_id.filter(|id| !id.is_nil())?;
        if !card.profile.requires_fixed_station()
            || !card::vendor_driver_started(Some(&card), &instance, &card.inf_path)
        {
            return None;
        }
        let link = self.hw.current_link(&card)?;
        let tap = self.hw.tap()?;
        let same = before.as_ref().is_none_or(|old| {
            old.matches_card(&card) && old.matches_link(&link) && old.matches_tap(&tap)
        });
        if same && !self.hw.native_ipv4_ready(id) {
            return None;
        }
        let mut s = self.lock();
        let plan = s.rt.reentry.as_ref()?;
        if s.rt.epoch != epoch || s.rt.shutdown || s.rt.pending.is_some() {
            return None;
        }
        if !same || tap.up || Instant::now() >= plan.deadline {
            s.cancel_reentry();
            return None;
        }
        s.rt.reentry = None;
        s.note("rtw8922-sta: native-ready");
        s.mode(NetMode::Concurrent, now);
        Some((s.rt.epoch, Target::new(&card, &link, tap.id), before.is_some()))
    }
}
