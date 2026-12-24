// SPDX-License-Identifier: GPL-2.0-only
use super::*;
impl Supervisor {
    // A successful INF update is not proof the device started. Stop passive
    // wake from reclaiming a failed adapter; an explicit retry remains possible.
    fn handback_failure(&self, c: &CardInfo, epoch: u64, cause: String) -> String {
        let code10 = self.hw.find(Some(&c.instance_id)).is_some_and(|d| {
            d.instance_id.eq_ignore_ascii_case(&c.instance_id)
                && !card::bound_to_proxy(&d)
                && d.problem == 10
        });
        let mut s = self.lock();
        if s.rt.epoch == epoch {
            s.rt.hold = true;
            s.rt.resume = false;
            s.rt.retry_at = None;
            s.rt.dma_until = None;
        }
        if code10 {
            "Windows Wi-Fi driver still reports Code 10 after restart. Automatic takeover paused. Save your work and fully power off the PC before retrying.".into()
        } else {
            cause
        }
    }

    fn check_unclean_restart(&self, c: &CardInfo, epoch: u64) -> Result<()> {
        if !self.reset_card(c, false) && !self.hw.vendor_running(c) {
            return Err(self.handback_failure(
                c, epoch, "Windows Wi-Fi driver did not start after radio shutdown".into(),
            ));
        }
        Ok(())
    }

    /// Restarts the device after an unclean radio stop or vendor Code 10; true when
    /// the Windows driver runs afterwards. `failed`: it did not start, so try a second time.
    fn reset_card(&self, c: &CardInfo, failed: bool) -> bool {
        for _ in 0..if failed { 2 } else { 1 } {
            self.log(if failed {
                "restarting the Wi-Fi device after the Windows driver failed to start"
            } else {
                "restarting the Wi-Fi device after an unclean radio shutdown"
            });
            if self.hw.restart(c) && self.hw.vendor_running(c) {
                return true;
            }
        }
        false
    }
    pub(super) fn hand_back(&self, epoch: u64, now: Instant) -> Result<()> {
        self.wait_restore();
        let (card, traits, cfg, before, preferred, reconnect, taken) = {
            let mut s = self.lock();
            s.rt.generation += 1;
            if s.fixed_station_active() {
                s.note("rtw8922-sta: handback");
            }
            s.rt.station = false;
            s.rt.retained = false;
            let preferred =
                s.rt.net
                    .as_ref()
                    .map(|n| n.ssid.clone())
                    .or_else(|| Some(s.rt.windows_ssid.clone()).filter(|n| !n.is_empty()))
                    .or_else(|| {
                        s.rt.known
                            .all()
                            .into_iter()
                            .filter(|e| e.auto_connect)
                            .min_by_key(|e| e.hidden)
                            .map(|e| e.ssid.clone())
                    })
                    .unwrap_or_default();
            (
                s.rt.card.clone(),
                s.traits(),
                s.config.clone(),
                s.rt.radio_before,
                preferred,
                !s.rt.user_off,
                s.rt.card.is_some(),
            )
        };
        let stopped = self.hw.stop(traits, false);
        let (reset, already_native) = {
            let mut s = self.lock();
            s.rt.unclean |= !stopped && traits.finish_scan_before_stop;
            if s.rt.epoch != epoch {
                return Ok(());
            }
            if !stopped {
                s.cancel_reentry();
            }
            (s.rt.unclean, s.rt.vendor_returned && s.fixed_native_idle())
        };
        if let Some(id) = cfg.station_tap_id {
            match self.hw.release(id) {
                Ok(()) => {
                    let mut s = self.lock();
                    s.config.station_tap_id = None;
                    self.save(&s)
                }
                Err(e) => self.log(&e),
            }
        }
        // Shutdown always queues a return. Do not replay a native preflight
        // rejection or completed hand-back, but still recover a stale proxy.
        if let Some(c) = card.or_else(|| self.hw.find(None)).filter(|c| {
            !already_native || !c.profile.requires_fixed_station() || card::bound_to_proxy(c)
        }) {
            let current = self.hw.find(Some(&c.instance_id));
            let ours = card::bound_to_proxy(&c)
                || current.as_ref().is_some_and(card::bound_to_proxy)
                || taken;
            if ours && !c.profile.proxy_inf_name.is_empty() {
                if cfg.card_off_bus {
                    if self.hw.still_off_bus(&c) {
                        return Err("The Wi-Fi card stopped responding (it is off the PCIe bus). Shut the PC down, unplug its power for a minute, then start it again.".into());
                    }
                    let mut s = self.lock();
                    s.config.card_off_bus = false;
                    s.rt.hold = false;
                    self.save(&s)
                }
                if self.hw.bind_pending(&c) {
                    let mut s = self.lock();
                    if s.rt.epoch == epoch {
                        s.rt.retry_at = Some(now + Duration::from_secs(2));
                        s.rt.stopping = true;
                    }
                    return Ok(());
                }
                let vendor = current.as_ref().is_some_and(|o| {
                    card::vendor_driver_started(Some(o), &c.instance_id, &cfg.vendor_inf)
                });
                if !vendor {
                    self.log("returning Wi-Fi card to Windows");
                    if let Err(e) = self.hw.bind_vendor(&c, &cfg.vendor_inf) {
                        if !self.hw.bind_pending(&c) && e != "driver bind pending" {
                            // A card that lost its state (sleep #474, or MT7922 after failed
                            // firmware start #598) can fail the vendor driver's first start
                            // with Code 10; restart the device even after a clean stop.
                            if !self.reset_card(&c, true) {
                                return Err(self.handback_failure(&c, epoch, e));
                            }
                            self.log("the Windows driver started after a device restart");
                        } else {
                            let mut s = self.lock();
                            if s.rt.epoch == epoch {
                                s.rt.retry_at = Some(now + Duration::from_secs(2));
                                s.rt.stopping = true;
                                s.detail = e;
                                s.state = RadioState::Error;
                            }
                            return Ok(());
                        }
                    } else if reset {
                        self.check_unclean_restart(&c, epoch)?;
                    } else if !self.hw.vendor_running(&c) {
                        // SetupAPI UpdateDriverForPlugAndPlayDevices can return success
                        // while the vendor driver fails to start with Code 10 (#598).
                        if !self.reset_card(&c, true) {
                            return Err(self.handback_failure(
                                &c, epoch, "the Windows Wi-Fi driver failed to start".into(),
                            ));
                        }
                        self.log("the Windows driver started after a device restart");
                    }
                } else if reset {
                    self.check_unclean_restart(&c, epoch)?;
                }
                self.lock().rt.unclean = false;
            }
            let hw = self.hw.clone();
            let inner = self.inner.clone();
            let task = self.hw.background(Box::new(move || {
                let cancel = || inner.lock().unwrap_or_else(|e| e.into_inner()).rt.epoch != epoch;
                if cancel() {
                    return;
                }
                let mut restored = hw.restore(&c, &preferred, before, reconnect && ours, &cancel);
                if !restored && ours && !cancel() && hw.restart(&c) && !cancel() {
                    restored = hw.restore(&c, &preferred, before, reconnect, &cancel);
                }
                if !cancel() {
                    hw.sync_wake(&c, &cancel);
                    let mut s = inner.lock().unwrap_or_else(|e| e.into_inner());
                    if s.rt.epoch == epoch {
                        if !restored {
                            s.cancel_reentry();
                        } else if let Some(plan) = s.rt.reentry.as_mut() {
                            plan.restored = true;
                        }
                    }
                }
            }));
            *self.reconnect.lock().unwrap_or_else(|e| e.into_inner()) = task;
        }
        let mut s = self.lock();
        s.rt.proxy_ready = false;
        s.rt.card = None;
        s.rt.radio_before = None;
        s.rt.vendor_returned = true;
        if s.rt.epoch != epoch {
            return Ok(());
        }
        s.rt.stopping = false;
        s.mode_changing = false;
        s.awdl_attached = false;
        s.channel = 0;
        s.wifi.clear();
        s.ssid.clear();
        s.scanning = false;
        s.rt.net = None;
        s.rt.manual = false;
        s.rt.joined = None;
        s.rt.scan.clear();
        s.rt.scan_at = None;
        s.rt.scan_backoff_at = None;
        if s.rt.hold {
            s.state = RadioState::Error
        } else {
            s.state = RadioState::Off;
            s.detail.clear()
        }
        s.rt.quit_return = false;
        if std::mem::take(&mut s.rt.resume) && !s.rt.shutdown {
            s.start(false)
        }
        Ok(())
    }
}
