// SPDX-License-Identifier: GPL-2.0-only
//! The desktop already receives service.log events. Keep only reconstructed
//! counters and known lifecycle states; never read or retain a system log.
use serde_json::Value;
use std::collections::VecDeque;
use std::fmt::Write;
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: usize = 384;
const GROUPS: &[(&str, &str)] = &[
    (
        "link",
        "station channel width tail_holds tail_us return_m8 return_ack",
    ),
    (
        "flow",
        "rx_data rx_ba reordered gaps late duplicates deferred_drop tx_data ampdu acked amsdu retry_fail rate_down tx_busy tx_peak tx_drop sta_rx_drop sta_tx_drop tap_peak tap_drop tap_fail sta_rate sta_fail",
    ),
    (
        "perf",
        "slide_ready resync shm_rx_drop crc icv rx_rate tx_rate vht rx_ba_bytes tx_ba_bytes rx_retry ba_limit preflight peer_us full_us slots_valid slots_here",
    ),
    (
        "tune",
        "rx_mcs_peak m7_bytes m8_bytes m8_tx m8_ack m8_fail probes promoted backoff slower leave_fail return_fail middle_fail unknown_fail fail_run depth drains lead_us he80_rx he80_retry",
    ),
    (
        "queue",
        "early_ba defer_polls return_polls recoveries recovered holds recovery_us",
    ),
];

const MARKERS: &str = "start handback native-ready resume resume-confirmed resume-timeout resume-cancelled \
    gateway-rejoin gateway-alternate gateway-recovered gateway-timeout gateway-missing gateway-silent \
    gateway-no-join gateway-no-route gateway-no-reply \
    awdl-restart awdl-recovered awdl-exit awdl-timeout radio-exit start-timeout association-timeout \
    unsupported other-fault he-request vht-request phy-not-ready phy-unchanged phy-busy phy-cancelled \
    phy-stop-failed phy-attached he-start vht-start he-unavailable he-fallback";

fn clean(line: &str) -> Option<String> {
    if line.len() > 1024 {
        return None;
    }
    if let Some(status) = line.strip_prefix("rtw8922-sta: ") {
        let known = MARKERS.split_ascii_whitespace().find(|&m| m == status)?;
        return Some(format!("rtw8922-sta: {known}"));
    }
    // The daemon's log_line includes a radio prefix for HE markers.
    // The supervisor adds one more; numeric printf groups have just one.
    let body = line.strip_prefix("radio: rtw8922-").or_else(|| {
        line.strip_prefix("radio: radio: rtw8922-")
            .filter(|v| v.starts_with("he80: "))
    })?;
    if matches!(body, "he80: rx-ready" | "he80: rx-observed") {
        return Some(format!("rtw8922-{body}"));
    }
    let (group, fields) = body.split_once(": ")?;
    let &(name, keys) = GROUPS.iter().find(|&&(key, _)| key == group)?;
    let mut parts = fields.split(' ');
    let mut result = format!("rtw8922-{name}:");
    for key in keys.split(' ') {
        let (label, digits) = parts.next()?.split_once('=')?;
        if label != key || digits.len() > 20 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n = digits.parse::<u64>().ok()?;
        if matches!(key, "station" | "slots_valid") && n > 1
            || key == "slots_here" && n > 16
            || key == "channel" && n > 233
            || key == "width" && !matches!(n, 0 | 20 | 40 | 80)
        {
            return None;
        }
        write!(result, " {key}={n}").ok()?;
    }
    parts.next().is_none().then_some(result)
}

#[derive(Default)]
pub(super) struct RadioTrace {
    entries: VecDeque<(u128, String)>,
    state: Option<String>,
}

impl RadioTrace {
    fn push(&mut self, row: String) {
        if self.entries.len() >= LIMIT {
            self.entries.pop_front();
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        self.entries.push_back((now.as_millis(), row));
    }

    pub(super) fn record(&mut self, frame: &Value) {
        if self.state.is_none() || frame["event"] != "service.log" {
            return;
        }
        if let Some(row) = frame["data"]["line"].as_str().and_then(clean) {
            self.push(row);
        }
    }

    pub(super) fn state(&mut self, f: &Value) {
        if f["fixedStation"] != true {
            if self.state.take().is_some() {
                self.push("rtw8922-state: disconnected".into());
            }
            return;
        }
        let known = |field: &str, allowed: &'static str| {
            allowed
                .split(' ')
                .find(|&v| f[field] == v)
                .unwrap_or("unknown")
        };
        let mode = known("effectiveMode", "off ondemand concurrent");
        let radio = known("radio", "off starting ready on returning error");
        let he = known(
            "he80Status",
            "inactive ready waiting starting advertised observed fallback unavailable failed cancelled",
        );
        let ch = f["channel"].as_u64().filter(|&n| n <= 233).unwrap_or(0);
        let connected = u8::from(f["wifi"] == "connected");
        let row = format!(
            "rtw8922-state: mode={mode} radio={radio} channel={ch} connected={connected} he80={he}"
        );
        if self.state.as_ref() != Some(&row) {
            self.state = Some(row.clone());
            self.push(row);
        }
    }

    pub(super) fn report(&self) -> String {
        if self.entries.is_empty() {
            return String::new();
        }
        let mut text = String::from(
            "RTL8922AE: unix_ms client observations; counters reset per radio launch\n",
        );
        for (ts, row) in &self.entries {
            let _ = writeln!(text, "{ts} {row}");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn complete_numeric_groups_only() {
        for &(group, keys) in GROUPS {
            let prefix = format!("radio: rtw8922-{group}: ");
            let fields = keys
                .split(' ')
                .map(|k| format!("{k}=0"))
                .collect::<Vec<_>>()
                .join(" ");
            let line = format!("{prefix}{fields}");
            assert_eq!(clean(&line), Some(format!("rtw8922-{group}: {fields}")));
            for bad in [
                line.replacen("=0", "=+1", 1),
                line.replacen("=0", "=18446744073709551616", 1),
                line.replacen("=0", "=0\nprivate", 1),
                line.replacen("=0", "=１２", 1),
                line.replacen("=0", "=0 extra=1", 1),
                line[..line.len() - 1].to_owned(),
                format!("{line} ssid=private"),
                format!("awdld: {line}"),
            ] {
                assert_eq!(clean(&bad), None);
            }
        }
        assert!(clean("radio: rtw8922-link: station=1 channel=44 width=80 tail_holds=23 tail_us=18446744073709551615 return_m8=34 return_ack=33").is_some());
        assert!(
            clean("radio: rtw8922-link: station=2 channel=44 width=80 tail_holds=0 tail_us=0 return_m8=0 return_ack=0")
                .is_none()
        );
        assert!(clean("rtw8922-sta: he-start private").is_none());
        for state in [
            "gateway-alternate",
            "gateway-no-join",
            "gateway-no-route",
            "gateway-no-reply",
        ] {
            assert!(clean(&format!("rtw8922-sta: {state}")).is_some());
        }
        assert!(clean("rtw8922-sta: gateway-alternate private").is_none());
        assert!(clean("radio: rtw8922-he80: rx-observed").is_some());
        assert!(clean("radio: radio: rtw8922-he80: rx-observed").is_some());
        assert!(clean("radio: radio: rtw8922-he80: rx-ready private").is_none());
    }

    #[test]
    fn bounded_and_separate_from_identifiers_and_unrelated_radios() {
        let mut trace = RadioTrace::default();
        let marker =
            json!({"event":"service.log","data":{"event":"log","line":"rtw8922-sta: start"}});
        trace.state(&json!({"hardwareId":"10ec:8922"}));
        trace.record(&marker);
        assert!(trace.report().is_empty());
        let mut f = json!({"fixedStation":true,"effectiveMode":"ondemand","channel":149,
            "wifi":"private","ssid":"private","radio":"on","he80Status":"private"});
        trace.state(&f);
        trace.state(&f);
        trace.record(&json!({"event":"protocol.log","data":{"line":"rtw8922-sta: handback"}}));
        trace.record(&json!({"event":"service.log","data":{"line":"rtw8922-sta: start private"}}));
        trace.record(&marker);
        f["effectiveMode"] = json!("concurrent");
        f["channel"] = json!(44);
        trace.state(&f);
        let report = trace.report();
        assert_eq!(report.lines().count(), 4);
        assert!(report.contains("mode=ondemand") && report.contains("mode=concurrent"));
        assert!(!report.contains("private") && !report.contains("handback"));
        for _ in 0..LIMIT + 10 {
            trace.record(&marker);
        }
        assert_eq!(trace.entries.len(), LIMIT);
        trace.state(&Value::Null);
        trace.record(&marker);
        assert!(trace.report().ends_with("disconnected\n"));
    }
}
