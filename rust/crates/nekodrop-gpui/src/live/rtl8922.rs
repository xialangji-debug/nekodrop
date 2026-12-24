// SPDX-License-Identifier: GPL-2.0-only
//! Session-only policy for the opt-in fixed station. No device name matching,
//! credential queue, saved preference override or privileged log reader.
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn mode(value: &Value) -> Option<&'static str> {
    ["ondemand", "concurrent", "off"]
        .into_iter()
        .find(|&m| value == m)
}

fn eligible(frame: &Value) -> bool {
    frame["fixedStation"] == true
        && frame["stationRestorePending"] != true
        && frame["modeChanging"] != true
        && frame["radio"] != "error"
        && mode(&frame["mode"]).is_some()
}

// A second command in a settings batch (width, channel, MAC policy etc.)
// could still relaunch the radio. Reject the whole batch before sending any.
pub(super) fn conflicts(frame: &Value, commands: &[Value]) -> bool {
    frame["fixedStation"] == true
        && commands.iter().any(|cmd| {
            !matches!(
                cmd["do"].as_str(),
                Some("mode" | "idle-seconds" | "quick-release-ondemand" | "cards")
            )
        })
}

#[derive(Default)]
pub(super) struct ModeQueue(Option<Change>);

struct Change {
    source: &'static str,
    target: &'static str,
    idle: Option<Instant>,
}

impl ModeQueue {
    pub(super) fn target(&self) -> Option<&'static str> {
        self.0.as_ref().map(|c| c.target)
    }

    // Both the tray/quick menu and preferences use this path. Keep only one
    // validated mode; selecting the live mode again cancels the pending save.
    pub(super) fn defer(&mut self, frame: &Value, cmd: &Value, busy: bool) -> bool {
        if cmd["do"] != "mode" {
            return false;
        }
        let Some(target) = mode(&cmd["mode"]) else {
            return false;
        };
        if !eligible(frame) || (!busy && self.0.is_none()) {
            self.0 = None;
            return false;
        }
        let source = mode(&frame["mode"]).unwrap();
        self.0 = (target != source).then_some(Change {
            source,
            target,
            idle: None,
        });
        true
    }

    // A short quiet interval spans the final ACK and gaps between queued
    // files. Never replay an old selection after disconnect, sleep or error.
    pub(super) fn poll(
        &mut self,
        frame: &Value,
        connected: bool,
        busy: bool,
        now: Instant,
    ) -> Option<Result<Value, ()>> {
        let change = self.0.as_mut()?;
        if !connected || !eligible(frame) || frame["mode"] != change.source {
            self.0 = None;
            return Some(Err(()));
        }
        if busy {
            change.idle = None;
            return None;
        }
        if now.saturating_duration_since(*change.idle.get_or_insert(now)) < Duration::from_secs(1) {
            return None;
        }
        let target = change.target;
        self.0 = None;
        Some(Ok(json!({"do":"mode","mode":target})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed() -> Value {
        json!({"fixedStation":true,"radio":"on","mode":"ondemand"})
    }

    #[test]
    fn queued_until_last_airdrop_including_gaps_and_late_ack() {
        let mut q = ModeQueue::default();
        let f = fixed();
        let cmd = json!({"do":"mode","mode":"concurrent","ignored":"not forwarded"});
        let now = Instant::now();
        assert!(!q.defer(&f, &cmd, false));
        assert!(q.defer(&f, &cmd, true));
        assert_eq!(q.target(), Some("concurrent"));
        for (ms, busy) in [
            (0, true),
            (60000, false),
            (60999, true),
            (65000, false),
            (65999, false),
        ] {
            assert!(
                q.poll(&f, true, busy, now + Duration::from_millis(ms))
                    .is_none()
            );
        }
        assert_eq!(
            q.poll(&f, true, false, now + Duration::from_secs(66)),
            Some(Ok(json!({"do":"mode","mode":"concurrent"})))
        );
        assert!(q.target().is_none());
        assert!(
            q.poll(&f, true, false, now + Duration::from_secs(69))
                .is_none()
        );
    }

    #[test]
    fn pending_selection_is_replaceable_and_never_replayed_on_another_link() {
        let mut q = ModeQueue::default();
        let f = fixed();
        let cmd = json!({"do":"mode","mode":"concurrent"});
        assert!(!q.defer(&json!({"hardwareId":"10ec:8922"}), &cmd, true));
        assert!(!q.defer(&f, &json!({"do":"mode","mode":"invalid"}), true));
        assert!(!q.defer(&f, &json!({"do":"stop"}), true));
        assert!(q.defer(&f, &cmd, true));
        assert!(q.defer(&f, &json!({"do":"mode","mode":"off"}), true));
        assert_eq!(q.target(), Some("off"));
        assert!(q.defer(&f, &json!({"do":"mode","mode":"ondemand"}), false));
        assert_eq!(q.target(), None);
        for (key, value) in [
            ("stationRestorePending", json!(true)),
            ("fixedStation", json!(false)),
            ("radio", json!("error")),
            ("modeChanging", json!(true)),
            ("mode", json!("off")),
            ("disconnect", json!(true)),
        ] {
            let mut next = f.clone();
            next[key] = value;
            assert!(q.defer(&f, &cmd, true));
            assert_eq!(
                q.poll(&next, key != "disconnect", false, Instant::now()),
                Some(Err(()))
            );
            assert_eq!(q.target(), None);
        }
        assert!(!conflicts(
            &f,
            &[cmd.clone(), json!({"do":"idle-seconds","seconds":60})]
        ));
        assert!(conflicts(
            &f,
            &[cmd, json!({"do":"channel-width","width":80})]
        ));
        assert!(!conflicts(&json!({}), &[json!({"do":"card-manual"})]));
    }
}
