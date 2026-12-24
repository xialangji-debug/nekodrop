# SPDX-License-Identifier: GPL-2.0-only
"""Offline adapter lab. No service, device binding or network access."""
import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INDEX = "sdk/radio/catalog.json"
PCI = "driver/regproxy/winawdl_regproxy.inf"
USB = "driver/winusb/nekodrop_winusb.inf"
SVC = "rust/crates/nekodrop-service/src/"
BUILDS = {"iwmradio":"iwm", "iwxradio":"intel", "mtkradio":"mtk", "mtradio":"mt",
          "rtw89radio":"rtw89", "devourer":"rtl"}
COMMON = [SVC+"card_catalog.rs", SVC+"card.rs", SVC+"radio_backends.rs",
          "app/service/CardCatalog.cs", "rust/crates/nekodrop-core/src/firmware.rs",
          "installer/install.ps1", "installer/report.ps1", "installer/restore.ps1",
          "scripts/driver-settings.ps1"]


def read(name):
    return (ROOT / name).read_text(encoding="utf-8-sig")


def parse_id(raw):
    """Keep the board and revision, reject instance serials and partial IDs."""
    value = raw.strip().upper()
    if len(value) > 96:
        raise ValueError("Hardware ID too long")
    base, *tail = value.split("&")
    bus = base[:3]
    if bus not in ("PCI", "USB") or not tail:
        raise ValueError("Use a full PCI or USB hardware ID, not a device name")
    prefixes = ("PCI\\VEN_", "DEV_") if bus == "PCI" else ("USB\\VID_", "PID_")
    widths = {"SUBSYS":8, "REV":2} if bus == "PCI" else {"REV":4, "MI":2}
    vid, pid = base[len(prefixes[0]):], tail[0][4:]
    if not base.startswith(prefixes[0]) or not tail[0].startswith(prefixes[1]) or not all(
            re.fullmatch("[0-9A-F]{4}", n) for n in [vid, pid]):
        raise ValueError("Expected exactly four hex digits per vendor and device")
    fields = {}
    for token in tail[1:]:
        key, _, val = token.partition("_")
        if key not in widths or key in fields or not re.fullmatch("[0-9A-F]{%d}" % widths[key], val):
            raise ValueError("Use Hardware Ids, not the instance path; keep valid SUBSYS/REV/MI")
        fields[key] = val
    return bus+":"+vid+":"+pid, fields.get("SUBSYS", fields.get("MI", "")), fields.get("REV", "")


def table():
    """Only index declared bindings. This index never grants driver support."""
    rows = {}
    for directory in BUILDS:
        if directory == "devourer":
            continue
        for item in json.loads(read(directory+"/radio.json"))["adapters"]:
            key = "PCI:"+item["vendorId"]+":"+item["deviceId"]
            if "subsystemPattern" not in item:
                rows[key] = {"backend":directory, "family":item["familyName"]}
    install = read("installer/install.ps1")
    pci_ids = set()
    for source in [PCI, USB]:
        for hw in re.findall(r"(?im)^[^;\r\n]+=\s*(?:RegProxy|WinUSB_Install),\s*((?:PCI|USB)\\[^\s;]+)",read(source)):
            key, suffix, _ = parse_id(hw)
            if source == PCI:
                pci_ids.add(key)
            if key in rows:
                continue
            match = re.search(r"'"+key[4:]+r"' = @\('supported-rtl(?:-usb)?', '([^']+)'",install)
            if not match:
                raise ValueError("Missing radio manifest or external RTL declaration for "+key)
            rows[key] = {"backend":"devourer","family":match[1]}
            if suffix:
                rows[key]["mi"] = suffix
    if {k for k in rows if k.startswith("PCI:")} != pci_ids:
        raise ValueError("PCI manifest and regproxy INF disagree")
    # The service owns Intel board-level exceptions. Do not infer RF from DEV alone.
    service = read(SVC+"card_catalog.rs")
    families = {"A840":"AX211 (Bz/GF)", "7740":"BE201 (FM)", "E440":"AX211 (Sc/GF)",
                "7AF0":"AX201 (SoF/HR2)", "7A70":"AX201 (SoF/HR2)"}
    for dev, sub in re.findall(r'PCI\\VEN_8086&DEV_(\w{4})&SUBSYS_(\w{8})"',service.split("pub enum ChipKind")[0]):
        rows["PCI:8086:"+dev].setdefault("boards",{})[sub] = families[dev]
    if any(not rows["PCI:8086:"+d].get("boards") for d in families):
        raise ValueError("Review board rules against card_catalog.rs")
    return {"bindings":rows, "routes":json.loads(read("sdk/radio/routes.json")),
            "files":{"common":COMMON, "PCI":PCI, "USB":USB},"builds":BUILDS}


def assess(raw, data):
    key, suffix, rev = parse_id(raw)
    row = data["bindings"].get(key)
    route = data["routes"].get(key+":"+suffix, data["routes"].get(key, {}))
    result = {"key":key, "board_or_mi":suffix, "revision":rev}
    if row:
        if row.get("mi") and suffix != row["mi"]:
            result.update(level="interface-mismatch",next="Select Wi-Fi MI_"+row["mi"]+" only. Do not bind this interface.")
        elif row.get("boards") and not suffix:
            result.update(level="need-board",next="Provide the full PCI SUBSYS for this shared device ID.")
        else:
            result.update(level="listed",backend=row["backend"],
                          family=row.get("boards",{}).get(suffix,row["family"]),
                          next="Check actual service profile and firmware. A listed ID is not a hardware test.")
    else:
        result.update(route or {"level":"research","next":"Collect upstream chip, bus, RF and firmware evidence. No confirmed backend."})
    if "backend" in result:
        backend = result["backend"]
        result["build"] = ".\\dev.ps1 build "+data["builds"][backend]
        result["inspect"] = data["files"]["common"]+[data["files"][key[:3]],
            "scripts/build-radio-rtl.ps1" if backend == "devourer" else backend+"/radio.json"]
    return result


def sync(write=False):
    data = table()
    targets = {INDEX:json.dumps(data,indent=2,sort_keys=True)+"\n"}
    installer = read("installer/install.ps1")
    report = read("installer/report.ps1")
    restore = read("installer/restore.ps1")
    # Copy the static lookup block, never an executable function from another file.
    block = r"(?ms)^\$SupportedIntelIds = .*?^\$WifiKinds = @\{.*?^\}"
    src = re.search(block,installer)[0]
    if not src.isascii():
        raise ValueError("Keep installer tables ASCII for Windows PowerShell 5.1")
    targets["installer/report.ps1"], n = re.subn(block,lambda _:src,report)
    if n != 1:
        raise ValueError("Missing report tables")
    restore, n = re.subn(r"(?m)^\$SupportedIntelIds = .*",lambda _:src.splitlines()[0],restore)
    if n != 1:
        raise ValueError("Missing restore Intel IDs")
    usb = [k[4:] for k in data["bindings"] if k.startswith("USB:")]
    targets["installer/restore.ps1"], n = re.subn(r"(?m)^\$KnownUsbCatalogIds = .*",
        lambda _: "$KnownUsbCatalogIds = @("+", ".join(map(repr,usb))+")",restore)
    if n != 1:
        raise ValueError("Missing restore USB IDs")
    drift = []
    for name, expected in targets.items():
        path = ROOT/name
        if path.exists() and read(name) == expected:
            continue
        if not write:
            drift.append(name)
            continue
        previous = path.read_bytes() if path.exists() else b""
        if b"\r\n" in previous:
            expected = expected.replace("\n","\r\n")
        path.write_bytes((b"\xef\xbb\xbf" if previous.startswith(b"\xef\xbb\xbf") else b"")+expected.encode())
        print("generated",name)
    if drift:
        raise ValueError("Run dev.ps1 sync and review: "+", ".join(drift))
    print(len(data["bindings"]),"binding IDs; manifest/INF and generated tables agree")


def handoff(r):
    print("# NekoDrop · "+r["key"]+" / board or MI: "+(r["board_or_mi"] or "—")+" / REV: "+(r["revision"] or "—"))
    print("Assessment:",r["level"],r.get("family",""),r.get("backend",""))
    if "issue" in r:
        print("Related: #"+str(r["issue"]))
    print("Next:",r["next"])
    print("\nBuild commit / hash: ___  Windows build / driver: ___  Peer / OS: ___")
    print("Evidence or first failing stage: ___  Next owner / next experiment: ___")
    for step in ["offline checks","restore plan ready","radio ready + channel","AWDL RX",
                 "peer observes TX","send + peer opens file","receive + open file",
                 "Wi-Fi returned","sleep / resume","reviewed redacted report"]:
        print("- [ ]",step)
    if r["key"] == "PCI:10EC:8922":
        print("\nOpt-in same-channel build only (docs/RTL8922AE.md):")
        for step in ["matched engine + radio, firmware hashes, AP channel / width",
                     "only station uplink; default HTTPS during send AND receive",
                     "unchanged file returned; SHA-256, bytes and duration per direction",
                     "recovery markers; native Wi-Fi and routing after hand-back"]:
            print("- [ ]",step)


# Only the service emits these exact markers, never pass through daemon text.
FIXED_MARKERS = {
    "start", "gateway-rejoin", "gateway-alternate", "gateway-recovered", "gateway-timeout",
    "gateway-no-join", "gateway-no-route", "gateway-no-reply",
    "gateway-missing", "gateway-silent", "awdl-restart", "awdl-recovered",
    "awdl-exit", "awdl-timeout", "radio-exit", "start-timeout",
    "association-timeout", "unsupported", "other-fault", "resume", "handback",
    "native-ready", "resume-confirmed", "resume-timeout", "resume-cancelled",
    "he-start", "vht-start", "phy-attached", "he-unavailable", "he-fallback",
    "phy-busy", "phy-cancelled", "phy-stop-failed", "he-request", "vht-request", "phy-not-ready", "phy-unchanged",
}
# Local service timestamps or the desktop's unix_ms observation time.
STAMP = r"(?:(?:[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}|[0-9]{13}) )?"
FIXED_LINE = re.compile(STAMP + r"rtw8922-sta: ([a-z-]+)")
LINK_KEYS = "station channel width tail_holds tail_us return_m8 return_ack".split()
FLOW_KEYS = (
    "rx_data rx_ba reordered gaps late duplicates deferred_drop tx_data ampdu acked amsdu "
    "retry_fail rate_down tx_busy tx_peak tx_drop sta_rx_drop sta_tx_drop tap_peak tap_drop "
    "tap_fail sta_rate sta_fail"
).split()
PERF_KEYS = (
    "slide_ready resync shm_rx_drop crc icv rx_rate tx_rate vht rx_ba_bytes tx_ba_bytes "
    "rx_retry ba_limit preflight peer_us full_us slots_valid slots_here"
).split()
TUNE_KEYS = (
    "rx_mcs_peak m7_bytes m8_bytes m8_tx m8_ack m8_fail probes promoted backoff slower "
    "leave_fail return_fail middle_fail unknown_fail fail_run depth drains lead_us he80_rx he80_retry"
).split()


QUEUE_KEYS = "early_ba defer_polls return_polls recoveries recovered holds recovery_us".split()


def counter_line(kind, keys):
    return re.compile(STAMP + r"(?:radio: )?rtw8922-" +
                      kind + ": " + " ".join(key + r"=([0-9]{1,20})" for key in keys))


LINK_LINE = counter_line("link", LINK_KEYS)
FLOW_LINE = counter_line("flow", FLOW_KEYS)
PERF_LINE = counter_line("perf", PERF_KEYS)
TUNE_LINE = counter_line("tune", TUNE_KEYS)
QUEUE_LINE = counter_line("queue", QUEUE_KEYS)


def progress(path):
    counters_active = False
    handback = False
    # Never echo raw log lines, credentials, network names or local paths.
    state = {"firmware_alive":False, "channel":None, "awdl_rx":False}
    def clear_counters():
        for group in ("link", "flow", "perf", "tune", "queue"):
            state.pop("rtw8922_" + group, None)

    with path.open(encoding="utf-8-sig", errors="replace") as lines:
        for line in lines:
            marker = FIXED_LINE.fullmatch(line.rstrip("\r\n"))
            if marker and marker[1] in FIXED_MARKERS:
                if marker[1] == "start":
                    clear_counters()
                    counters_active = True
                    handback = False
                    state.update(firmware_alive=False, channel=None, awdl_rx=False, rtw8922_sta=[])
                elif marker[1] == "handback":
                    counters_active = False
                    handback = True
                events = state.setdefault("rtw8922_sta", [])
                events.append(marker[1])
                del events[:-16]
                continue
            if "rtw8922-link:" in line:
                # Each new-format block identifies its own data path. Never
                # carry a previous mode's samples into a partial new block.
                counters_active = False
                sample = LINK_LINE.fullmatch(line.rstrip("\r\n"))
                if not sample:
                    continue
                values = [int(x) for x in sample.groups()]
                station, channel, width = values[:3]
                if (station > 1 or channel > 233 or width not in (0, 20, 40, 80)
                        or max(values) >= 1 << 64 or (station and handback)):
                    continue
                clear_counters()
                counters_active = True
                if not station:
                    handback = False
                    state.pop("rtw8922_sta", None)
                state["rtw8922_link"] = dict(zip(LINK_KEYS, values))
                state["channel"] = channel or None
                continue
            if ("rtw8922-flow:" in line or "rtw8922-perf:" in line or
                    "rtw8922-tune:" in line or "rtw8922-queue:" in line):
                if "rtw8922-flow:" in line:
                    key, pattern, fields = "rtw8922_flow", FLOW_LINE, FLOW_KEYS
                elif "rtw8922-queue:" in line:
                    key, pattern, fields = "rtw8922_queue", QUEUE_LINE, QUEUE_KEYS
                elif "rtw8922-tune:" in line:
                    key, pattern, fields = "rtw8922_tune", TUNE_LINE, TUNE_KEYS
                else:
                    key, pattern, fields = "rtw8922_perf", PERF_LINE, PERF_KEYS
                sample = pattern.fullmatch(line.rstrip("\r\n"))
                if counters_active and sample:
                    values = [int(x) for x in sample.groups()]
                    if max(values) < 1 << 64:
                        state[key] = dict(zip(fields, values))
                continue
            if "radio: firmware alive" in line:
                state.update(firmware_alive=True, channel=None, awdl_rx=False)
            ready = re.search(r"radio: ready on channel (\d+)\b", line)
            if ready:
                state.update(channel=int(ready[1]), awdl_rx=False)
            if state["channel"] and re.search(r"discovery: first AWDL action frame|rx: \d+ frames, [1-9]\d* (?:AWDL action frames|awdl\b)", line):
                state["awdl_rx"] = True
    state["next"] = ("confirm_tx_on_peer" if state["awdl_rx"] else
                     "awdl_rx" if state["channel"] else "check_radio_start")
    if handback:
        state["next"] = "verify_windows_wifi"
    state["scope"] = "Log markers only. False means not observed. Verify both transfers and Windows Wi-Fi separately."
    return state


def scaffold(path):
    if not re.fullmatch("[a-z][a-z0-9-]{2,38}",path.name):
        raise ValueError("Use a lowercase backend name, e.g. demo-radio")
    path.mkdir(exist_ok=False)
    sample = {"api":1, "name":path.name, "id":"lab."+path.name, "version":"0.1.0",
              "entry":{"exe":path.name+".exe"}, "hardware":[]}
    (path/"radio.json").write_text(json.dumps(sample,indent=2)+"\n")
    (path/"README.md").write_text(
        "# "+path.name+"\n\nOffline draft, not installable: hardware intentionally empty.\n"
        "Read sdk/radio/README.md. Supply an evidenced bus/ID, pin firmware, implement the "
        "radio contract, test a near miss and attach a dev.ps1 handoff report.\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command",choices=("check","sync","card","handoff","status","new"))
    parser.add_argument("value",nargs="?")
    args = parser.parse_args()
    if args.command in ("check","sync"):
        sync(args.command=="sync")
        return
    if not args.value:
        parser.error("Supply a full hardware ID or a single-run log for status")
    if args.command == "new":
        if not re.fullmatch("[a-z][a-z0-9-]{2,38}",args.value):
            raise ValueError("Expected a backend name, not a path")
        scaffold(Path.cwd()/args.value)
        return
    if args.command == "status":
        print(json.dumps(progress(Path(args.value)),indent=2))
        return
    result = assess(args.value,table())
    if args.command == "handoff":
        handoff(result)
    else:
        print(json.dumps(result,indent=2))


if __name__ == "__main__":
    try:
        main()
    except (ValueError,OSError,KeyError) as error:
        sys.exit(str(error))
