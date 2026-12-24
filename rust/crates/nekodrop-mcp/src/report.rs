// SPDX-License-Identifier: GPL-2.0-only
//! The chat preview and saved plain text use the same bounded, structured data.
use serde_json::{json, Value};
use std::fmt::Write;

// A healthy Wi-Fi adapter does not imply a healthy USB Bluetooth function
// (#662). Never infer a failed start from a missing row or a failed CM query.
pub fn bluetooth_failed_start(s: &Value) -> bool {
    s.pointer("/windows_evidence/net_devices/bluetooth_usb")
        .and_then(Value::as_array)
        .is_some_and(|rows| rows.iter().any(|row| {
            row["CONFIGRET"] == 0 && row["problem"] == 10 && row["DN_STARTED"] == false
        }))
}

/// One observed signal and one check. The most recent event is not necessarily
/// the incident the user meant; the client matches time and direction in chat.
pub fn analysis(s: &Value) -> Value {
    let trace = current(s);
    let stage = trace[2].as_str().unwrap_or_default();
    let r = &s["radio"];
    let cause = s["recent_diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|e| {
            e["source"] == trace[1]
                && e.get("near_trace_ms")
                    .unwrap_or(&e["unix_ms"])
                    .as_u64()
                    .zip(trace[0].as_u64())
                    .is_some_and(|(a, b)| a.abs_diff(b) <= 10_000)
                && matches!(
                    e["category"].as_str(),
                    Some("certificate" | "timeout" | "storage" | "permission")
                )
        })
        .and_then(|e| e["category"].as_str());
    let (observed, assessment, check) = match stage {
        "declined" => (
            "发送请求被拒绝",
            "已到达接收确认阶段",
            "让对端确认接收，再试一个小文件。",
        ),
        "cancelled" | "rx-cancelled" => (
            "传输已取消",
            "本次记录不足以判断连接故障",
            "确认哪一端取消，再重试一次。",
        ),
        "failed" if cause == Some("certificate") => (
            "发送失败，同协议附近有证书错误",
            "可能卡在安全握手阶段",
            "核对两端版本和系统时间，用同一对端重试。",
        ),
        "failed" if cause == Some("timeout") => (
            "发送失败，同协议附近有超时记录",
            "对端响应可能超时",
            "让对端保持前台，再发一个小文件。",
        ),
        "failed" if cause == Some("storage") => (
            "发送失败，同协议附近有空间不足记录",
            "可能没有足够的存储空间",
            "核对接收目录所在磁盘的剩余空间。",
        ),
        "failed" if cause == Some("permission") => (
            "发送失败，同协议附近有权限错误",
            "文件访问可能被拒绝",
            "核对源文件读取权限和接收目录写入权限。",
        ),
        "failed" => (
            "发送失败",
            "需要区分连接失败和传输中断",
            "对照同一时段的日志分类，确认对端是否出现接收提示。",
        ),
        "rx-auth-timeout" => (
            "接收端登录超时",
            "会话未完成认证",
            "重新连接对端，观察是否完成登录。",
        ),
        "rx-port-timeout" | "rx-udp-timeout" | "rx-setup-error" => (
            "接收会话建立异常",
            "数据通道可能未建立",
            "让两端连接同一非隔离网络，再发一个小文件。",
        ),
        "rx-declined" => (
            "已拒绝接收请求",
            "已到达接收确认阶段",
            "确认是否由接收端主动拒绝。",
        ),
        "tx-gatt-error" => (
            "发送时蓝牙 GATT 连接或查询失败",
            "尚未进入 Wi-Fi 直连阶段，不能仅凭这条记录判断是哪个蓝牙控制器",
            "确认对端仍在互传页面，核对两端蓝牙状态。",
        ),
        "lost" => (
            "接收未完成",
            "当前记录未指明中断原因",
            "核对接收提示与同一时段的日志分类。",
        ),
        stage if stage.starts_with("rx-") && stage.ends_with("-error") => (
            "接收阶段出错",
            "需要核对接收失败的具体阶段",
            "在最近事件中查看对应的 rx 阶段。",
        ),
        stage if stage.starts_with("tx-") && stage.ends_with("-error") => (
            "发送阶段出错",
            "需要核对发送失败的具体阶段",
            "在最近事件中查看对应的 tx 阶段。",
        ),
        "asking" | "offered" => (
            "最近事件是接收请求",
            "尚未看到本次传输的完成记录",
            "确认接收端有没有弹出提示并接受。",
        ),
        "tx" | "rx" => (
            "最近事件是传输进度",
            "仅凭进度不能判断是否中断",
            "再次读取传输字节数，确认是否继续增加。",
        ),
        "sent" | "stored" => (
            "最近一次收发已完成",
            "这条记录未显示失败",
            "按故障时间和收发方向查找失败记录。",
        ),
        _ if s["online"] == false => (
            "没有运行中的传输协议",
            "设备发现可能尚未启动",
            "核对两端选择的协议，启动后刷新附近设备。",
        ),
        _ if s["service_connected"] == false => (
            "本机服务未连接",
            "依赖无线电的 AirDrop 发现可能受影响",
            "若使用 AirDrop，检查 NekoDropService 是否在运行。",
        ),
        _ if r["mode"] == "off" => (
            "无线电已关闭",
            "AirDrop 无法通过无线电发现对端",
            "核对网卡模式后重新搜索。",
        ),
        _ if r["deaf"] == true => (
            "无线电接收停滞",
            "设备发现可能受阻",
            "重试发现并检查接收状态是否恢复。",
        ),
        _ if r["concurrentFallback"] == true => (
            "并发模式已回退",
            "当前模式与所选模式不同",
            "核对网卡支持的模式和当前信道。",
        ),
        "" if bluetooth_failed_start(s) => (
            "Windows 报告 USB 蓝牙控制器启动失败（Code 10）",
            "蓝牙发现可能受影响；Wi-Fi 在线不能排除蓝牙故障，也不能据此确定原因",
            "在设备管理器中核对蓝牙控制器状态。若有多个控制器，请确认实际使用的是哪一个。",
        ),
        _ if s["error_present"] == true => (
            "客户端报告错误",
            "需定位错误发生的阶段",
            "按发生时间核对日志分类。",
        ),
        _ => (
            "当前状态未定位到故障",
            "需要对照这次操作",
            "确认是搜不到设备、没有接收提示，还是传到一半中断。",
        ),
    };
    json!({"observed":observed,"assessment":assessment,"check":check})
}

fn current(s: &Value) -> &Value {
    let latest = &s["trace"][0];
    match (s["unix_ms"].as_u64(), latest[0].as_u64()) {
        (Some(now), Some(t)) if t <= now && now - t <= 600_000 => latest,
        _ => &Value::Null,
    }
}

fn select(row: &Value, keys: &[&str]) -> Value {
    let mut out = json!({});
    for key in keys {
        if let Some(value) = row.get(key) {
            out[*key] = value.clone();
        }
    }
    out
}

fn section(out: &mut String, title: &str, value: &Value) {
    let _ = writeln!(out, "\n## {title}\n\n~~~json");
    match value {
        Value::Array(rows) => {
            out.push_str("[\n");
            for (i, row) in rows.iter().enumerate() {
                let _ = writeln!(out, "  {row}{}", if i + 1 == rows.len() { "" } else { "," });
            }
            out.push_str("]\n");
        }
        _ => {
            let _ = writeln!(out, "{value}");
        }
    }
    out.push_str("~~~\n");
}

fn utc(ms: u64) -> Option<String> {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::FileTimeToSystemTime,
    };
    let ticks = ms.checked_add(11_644_473_600_000)?.checked_mul(10_000)?;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    (unsafe { FileTimeToSystemTime(&ft, &mut st) } != 0).then(|| {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    })
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => "—".to_owned(),
        Value::String(s) => s.replace(['\n', '\r', '|'], " "),
        _ => v.to_string(),
    }
}

pub fn render(s: &Value) -> String {
    let mut out = String::from("# nekodrop 排障报告\n\n## 00 · 速览\n\n|项目|采集值|\n|---|---|\n");
    let win = &s["windows_evidence"];
    let os = &win["windows"];
    let radio = &s["radio"];
    let online = s["active_protocols"]
        .as_array()
        .map(|items| {
            if items.is_empty() {
                "无".to_owned()
            } else {
                items.iter().map(cell).collect::<Vec<_>>().join(", ")
            }
        })
        .unwrap_or_else(|| "—".into());
    let _=writeln!(out,"|nekodrop|{}|\n|Windows Build|{}.{}|\n|无线网卡|{} · {}|\n|模式 / 信道|{} / {}|\n|在线协议|{}|\n|近 10 分钟分类事件|{} 条（采集范围内）|\n",
    cell(&s["version"]),cell(&os["CurrentBuildNumber"]),cell(&os["UBR"]),cell(&radio["card"]),cell(&radio["hardwareId"]),
    cell(radio.get("effectiveMode").filter(|v|!v.is_null()).unwrap_or(&radio["mode"])),cell(&radio["channel"]),online,cell(&s["log_window"]["events_10m"]));
    if bluetooth_failed_start(s) {
        out.push_str("**蓝牙**：至少一个 USB 蓝牙控制器启动失败（Code 10）。Wi-Fi 可能仍正常。详见第 05 节；若有多张网卡，请核对实际使用的蓝牙控制器。\n\n");
    }
    out.push_str("null 或缺项表示未取得；false 表示否。unix_ms 为 Unix 毫秒，age_s 为相对采集时间的秒数。事件由新到旧。\n");
    let at = s["unix_ms"].as_u64();
    let age = |t: &Value| {
        t.as_u64()
            .zip(at)
            .map(|(t, now)| (i128::from(t) - i128::from(now)) / 1000)
    };
    let mut info = select(
        s,
        &[
            "version",
            "unix_ms",
            "online",
            "active_protocols",
            "device_count",
            "service_connected",
            "error_present",
            "busy",
            "lost_windows",
            "runtime",
            "write",
            "trial_allowed",
            "show_transfer_speed",
        ],
    );

    info["time"] = json!(at.and_then(utc));
    info["log_window"] = select(
        &s["log_window"],
        &[
            "requested_s",
            "from_ms",
            "until_ms",
            "covered_s",
            "oldest_ms",
            "newest_ms",
            "capacity_truncated",
            "started_late",
            "events",
            "events_10m",
            "groups_omitted",
        ],
    );
    section(
        &mut out,
        "01 · 客户端与服务连接 / CoreRuntime.status",
        &info,
    );

    section(&mut out, "02 · Windows / CurrentVersion", &win["windows"]);
    section(
        &mut out,
        "03 · NekoDropService / QueryServiceStatus（状态 1 停止，4 运行）",
        &win["NekoDropService"],
    );
    out.push_str("\n## 04 · 各协议运行状态 / ProtocolHost\n\n|协议|已注册|配置开启|就绪|常驻|已创建|在线|让出无线电|\n|---|---|---|---|---|---|---|---|\n");
    if let Some(rows) = s["protocols"].as_object() {
        for (protocol, row) in rows {
            let _ = writeln!(
                out,
                "|{protocol}|{}|{}|{}|{}|{}|{}|{}|",
                row["registered"],
                row["enabled"],
                row["ready"],
                row["resident"],
                row["created"],
                row["online"],
                row["radio_yield"]
            );
        }
    }
    section(
        &mut out,
        "05 · 物理网卡、USB 蓝牙控制器与驱动 / SetupAPI、CM_Get_DevNode_Status、Class 注册表",
        &win["net_devices"],
    );
    let table = win["interfaces"].clone();
    if let Some(rows) = table["rows"].as_array() {
        // A compact matrix preserves counters and column names while fitting
        // machines with many filter interfaces in a copyable Markdown report.
        let columns = [
            "ifIndex",
            "Type",
            "Mtu",
            "OperStatus",
            "AdminStatus",
            "MediaConnectState",
            "PhysicalMediumType",
            "ReceiveLinkSpeed",
            "TransmitLinkSpeed",
            "InOctets",
            "OutOctets",
            "InErrors",
            "OutErrors",
            "InDiscards",
            "OutDiscards",
        ];
        let matrix = rows
            .iter()
            .map(|r| columns.map(|c| &r[c]))
            .collect::<Vec<_>>();
        let _ = writeln!(
            out,
            "\n## 06 · 网络接口 / GetIfTable2（ifIndex 关联，速率 bit/s，计数器为累计值）\n\n~~~json"
        );
        let _ = writeln!(
            out,
            "{{\"count\":{},\"omitted\":{},\"columns\":{},\"rows\":[",
            table["count"],
            table["omitted"],
            json!(columns)
        );
        for (i, row) in matrix.iter().enumerate() {
            let _ = writeln!(
                out,
                "  {}{}",
                json!(row),
                if i + 1 == matrix.len() { "" } else { "," }
            );
        }
        out.push_str("]}\n~~~\n");
    } else {
        section(&mut out, "06 · 网络接口 / GetIfTable2", &table);
    }
    section(
        &mut out,
        "07 · 无线电 / 服务状态",
        &select(
            &s["radio"],
            &[
                "card",
                "hardwareId",
                "radio",
                "mode",
                "effectiveMode",
                "modeChanging",
                "wifi",
                "channel",
                "pinChannel",
                "channelWidth",
                "idleSeconds",
                "deaf",
                "concurrentFallback",
                "scanning",
                "supportedOptions",
                "highThroughput",
                "dataPlaneAccel",
                "stationWifi6",
                "coexPlan",
                "fastUnlock",
                "stationRetained",
                "quickReleaseOnDemand",
                "radioSaved",
                "radioTrial",
            ],
        ),
    );
    let mut buffers = s["buffers"].clone();
    if let Some(skipped) = s.get("inactive_defaults_omitted") {
        if buffers.is_object() {
            buffers["inactive_defaults_omitted"] = skipped.clone();
        }
    }
    section(
        &mut out,
        "08 · 生效配置 / tuning.resolved（缓冲区 KiB，通道数为整数）",
        &buffers,
    );
    let mut stages = Vec::new();
    if let Some(trace) = s["trace"].as_array() {
        for row in trace.iter().take(32) {
            if let Some(fields) = row.as_array() {
                let mut fields = fields.iter().take(5).cloned().collect::<Vec<_>>();
                fields.push(json!(age(&row[0])));
                stages.push(Value::Array(fields));
            }
        }
    }
    section(
        &mut out,
        "09 · 传输阶段 / TransferTrace [unix_ms, protocol, stage, bytes, total, age_s]（最多 32 条）",
        &Value::Array(stages),
    );
    for (key, label, keys, limit) in [
        (
            "recent_diagnostics",
            "10 · 日志事件 / log_query（最近 60 分钟，同类合并，最多 32 组；实际覆盖见 01）",
            &[
                "unix_ms",
                "source",
                "event",
                "category",
                "code",
                "signal",
                "count",
                "first_ms",
                "last_ms",
                "near_trace_ms",
            ][..],
            32,
        ),
        (
            "recent_failures",
            "11 · 历史失败 / history_query（本机记录时间；最多 12 条）",
            &[
                "time",
                "direction",
                "status",
                "bytes",
                "kind",
                "category",
                "signal",
            ][..],
            12,
        ),
        (
            "samples",
            "12 · AirDrop 性能样本 / TX、RX（timestamp 为 Unix 毫秒；最多 32 条）",
            &[
                "timestamp",
                "direction",
                "bytes",
                "MiB_s",
                "upload_ms",
                "ack_ms",
                "receive_ms",
            ][..],
            32,
        ),
        (
            "actions",
            "13 · 本次会话的操作和结果 / audit（requested 已请求，verified 已回读；最多 32 条）",
            &["unix_ms", "operation", "outcome"][..],
            32,
        ),
    ] {
        let rows = s[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let mut selected = rows.iter().map(|row| select(row, keys)).collect::<Vec<_>>();
        if key == "samples" {
            selected.reverse();
        }
        selected.truncate(limit);
        for row in &mut selected {
            if row["unix_ms"].is_number() {
                row["age_s"] = json!(age(&row["unix_ms"]));
            }
        }
        section(&mut out, label, &Value::Array(selected));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_failed_start_is_separate_from_wifi_and_transfer_outcome() {
        let mut s = json!({"online":true,"radio":{"wifi":"connected"},"windows_evidence":{
            "net_devices":{"bluetooth_usb":[
                {"CONFIGRET":0,"problem":0,"DN_STARTED":true},
                {"CONFIGRET":0,"problem":10,"DN_STARTED":false}
            ]}}});
        assert!(bluetooth_failed_start(&s));
        assert!(analysis(&s)["observed"].as_str().unwrap().contains("Code 10"));
        assert!(render(&s).split("## 01").next().unwrap().contains("Code 10"));
        for (key, value, expected) in [
            ("online", json!(false), "没有运行中的传输协议"),
            ("service_connected", json!(false), "本机服务未连接"),
            ("radio", json!({"mode":"off"}), "无线电已关闭"),
            ("radio", json!({"deaf":true}), "无线电接收停滞"),
            ("radio", json!({"concurrentFallback":true}), "并发模式已回退"),
        ] {
            let mut other = s.clone();
            other[key] = value;
            assert_eq!(analysis(&other)["observed"], expected);
            assert!(bluetooth_failed_start(&other));
        }
        s["unix_ms"] = json!(2000);
        s["trace"] = json!([[1900,"airdrop","declined",0,1]]);
        assert_eq!(analysis(&s)["observed"], "发送请求被拒绝");
        for (stage, expected) in [
            ("rx-declined", "已拒绝接收请求"),
            ("rx-handshake-error", "接收阶段出错"),
            ("tx-gatt-error", "发送时蓝牙 GATT 连接或查询失败"),
            ("tx-transfer-error", "发送阶段出错"),
            ("lost", "接收未完成"),
            ("rx-cancelled", "传输已取消"),
        ] {
            s["trace"] = json!([[1900,"mtav1",stage,0,1]]);
            assert_eq!(analysis(&s)["observed"], expected);
            assert!(bluetooth_failed_start(&s));
        }
        for stage in ["started", "future-stage"] {
            s["trace"] = json!([[1900,"mtav1",stage,0,1]]);
            assert!(!analysis(&s)["observed"].as_str().unwrap().contains("Code 10"));
        }
        s["unix_ms"] = json!(601901);
        assert!(analysis(&s)["observed"].as_str().unwrap().contains("Code 10"));
        for invalid in [
            json!({"CONFIGRET":1,"problem":10,"DN_STARTED":false}),
            json!({"CONFIGRET":0,"problem":10,"DN_STARTED":true}),
            json!({"CONFIGRET":0,"problem":22,"DN_STARTED":false}),
            json!({"CONFIGRET":0,"problem":10}),
        ] {
            s["windows_evidence"]["net_devices"]["bluetooth_usb"][1] = invalid;
            assert!(!bluetooth_failed_start(&s));
        }
        assert!(!bluetooth_failed_start(&json!({})));
    }

    #[test]
    fn time_and_summary() {
        assert_eq!(utc(0).as_deref(), Some("1970-01-01T00:00:00Z"));
        assert!(utc(u64::MAX).is_none());
        let s = json!({"unix_ms":30000,"log_window":{"events_10m":9,"secret":"secret"},
            "recent_diagnostics":[{"unix_ms":25000,"count":9,"first_ms":10000,"last_ms":25000,"raw":"secret"}],
            "trace":[[21000,"airdrop","failed",20,30]],"buffers":{},"inactive_defaults_omitted":["xiaomi"]});
        let t = render(&s);
        for k in [
            "## 00",
            "9 条",
            "1970-01-01T00:00:30Z",
            "\"age_s\":-5",
            "20,30,-9",
            "\"count\":9",
            "inactive_defaults_omitted",
        ] {
            assert!(t.contains(k), "{k}");
        }
        assert!(!t.contains("secret"));
    }
    #[test]
    fn correlate_by_protocol_and_time() {
        let mut s = json!({"unix_ms":800000,"trace":[[799000,"airdrop","failed",0,5]],
            "recent_diagnostics":[{"unix_ms":798900,"source":"airdrop","category":"certificate"}]});
        assert!(analysis(&s).to_string().contains("握手"));
        s["recent_diagnostics"][0]["source"] = json!("localsend");
        assert!(!analysis(&s).to_string().contains("握手"));
        s["recent_diagnostics"][0]["source"] = json!("airdrop");
        s["recent_diagnostics"][0]["unix_ms"] = json!(1000);
        assert!(!analysis(&s).to_string().contains("握手"));
        s["unix_ms"] = json!(1600000);
        assert!(analysis(&s).to_string().contains("未定位"));
    }

    #[test]
    fn no_raw_fields_in_shared_report() {
        let s = json!({"radio":{"ssid":"secret","card":"Adapter"},"raw":"secret","trace":[],
            "actions":[{"operation":"undo","outcome":"verified","detail":"secret"}],
            "recent_failures":[{"time":"2026-01-02T12:00:01","direction":"sent","category":"storage","path":"secret"}]});
        let text = render(&s);
        assert!(!text.contains("secret"));
        assert!(text.starts_with("# nekodrop") && !text.contains("初步判断"));
        let blocks = text.split("~~~json\n").skip(1).count();
        assert_eq!(blocks, 12);
        for block in text.split("~~~json\n").skip(1) {
            serde_json::from_str::<Value>(block.split("~~~").next().unwrap()).unwrap();
        }
        assert!(text.contains("undo") && text.contains("verified") && text.contains("storage"));
    }
}
