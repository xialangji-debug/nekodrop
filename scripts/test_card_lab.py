# SPDX-License-Identifier: GPL-2.0-only
import json
import re
import tempfile
import unittest
from pathlib import Path
import card_lab as lab


class Lab(unittest.TestCase):
    def test_matrix(self):
        data = lab.table()
        for hwid, level, *family in json.loads(lab.read("sdk/radio/cases.json")):
            with self.subTest(hwid=hwid):
                if level == "invalid":
                    with self.assertRaises(ValueError):
                        lab.assess(hwid, data)
                    continue
                result = lab.assess(hwid, data)
                self.assertEqual(result["level"], level)
                if family:
                    self.assertEqual(result["family"], family[0])
                for name in result.get("inspect", []):
                    self.assertTrue((lab.ROOT/name).is_file(), name)

    def test_radio_desktop_and_status_counter_schemas_agree(self):
        radio = lab.read("rtw89radio/src/radio_rtw89_main.cpp")
        desktop = lab.read("rust/crates/nekodrop-gpui/src/live/radio_trace.rs")
        for group in ("link", "flow", "perf", "tune", "queue"):
            with self.subTest(group=group):
                keys = getattr(lab, group.upper() + "_KEYS")
                fmt = radio.split('std::printf("rtw8922-' + group + ': ', 1)[1].split('\\n"', 1)[0]
                self.assertEqual(re.findall(r"([a-z0-9_]+)=%(?:llu|u)", fmt), keys)
                self.assertIn('"' + " ".join(keys) + '"', desktop)
                sample = "rtw8922-" + group + ": " + " ".join(k + "=0" for k in keys)
                self.assertIsNotNone(getattr(lab, group.upper() + "_LINE").fullmatch(sample))

    def test_desktop_counters_are_scoped_to_the_last_explicit_link(self):
        link = ("1800000000000 rtw8922-link: station=0 channel=149 width=80 "
                "tail_holds=0 tail_us=0 return_m8=0 return_ack=0\n")
        queue = ("1800000000001 rtw8922-queue: early_ba=1 defer_polls=3 "
                 "return_polls=20 recoveries=2 recovered=1 holds=4 recovery_us=500\n")
        with tempfile.TemporaryDirectory() as folder:
            log = Path(folder)/"desktop.txt"
            for bad in ["2", "0 private", "+1", "-1", "18446744073709551616"]:
                log.write_text(link.replace("station=0", "station=" + bad) + queue)
                self.assertNotIn("rtw8922_queue", lab.progress(log))
            log.write_text(link + queue)
            first = lab.progress(log)
            self.assertEqual(first["rtw8922_link"]["station"], 0)
            self.assertEqual(first["rtw8922_queue"]["recovery_us"], 500)
            self.assertNotIn("rtw8922_sta", first)
            station = link.replace("station=0 channel=149", "station=1 channel=44")
            log.write_text(link + queue + "1800000001000 rtw8922-sta: start\n" + station)
            second = lab.progress(log)
            self.assertEqual(second["rtw8922_link"]["station"], 1)
            self.assertEqual(second["channel"], 44)
            self.assertNotIn("rtw8922_queue", second)
            log.write_text(station + queue + "1800000002000 rtw8922-sta: handback\n" +
                           queue.replace("early_ba=1", "early_ba=123"))
            self.assertEqual(lab.progress(log)["rtw8922_queue"]["early_ba"], 1)

    def test_fixed_station_tuning_is_optional_numeric_and_isolated(self):
        sample = ("radio: rtw8922-tune: rx_mcs_peak=9 m7_bytes=51 m8_bytes=30 "
                  "m8_tx=12 m8_ack=10 m8_fail=2 probes=1 promoted=0 backoff=1 slower=0 "
                  "leave_fail=3 return_fail=0 middle_fail=1 unknown_fail=1 fail_run=3 depth=60 "
                  "drains=1 lead_us=2000 he80_rx=13 he80_retry=1\n")
        with tempfile.TemporaryDirectory() as folder:
            log = Path(folder)/"radio.log"
            text = sample + "rtw8922-sta: start\nrtw8922-sta: he-start\n" + sample
            for bad in ["-1", "18446744073709551616", "7 private", "1.0"]:
                text += sample.replace("he80_rx=13", "he80_rx=" + bad)
            text += "rtw8922-sta: handback\n" + sample.replace("he80_rx=13", "he80_rx=99")
            log.write_text(text)
            state = lab.progress(log)
            self.assertEqual(state["rtw8922_tune"]["he80_rx"], 13)
            self.assertEqual(state["rtw8922_tune"]["m8_ack"], 10)
            self.assertEqual(state["rtw8922_sta"], ["start", "he-start", "handback"])
            self.assertNotIn("private", json.dumps(state))
            log.write_text(text + "rtw8922-sta: start\n")
            self.assertNotIn("rtw8922_tune", lab.progress(log))

    def test_queue_sample_requires_full_numeric_schema_and_station_scope(self):
        sample = ("radio: rtw8922-queue: early_ba=1 defer_polls=20 return_polls=121 "
                  "recoveries=3 recovered=2 holds=10 recovery_us=2501\n")
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory)/"run.log"
            log.write_text(sample)
            self.assertNotIn("rtw8922_queue", lab.progress(log))
            text = ("rtw8922-sta: start\nrtw8922-sta: he-request\nrtw8922-sta: phy-not-ready\n"
                    "rtw8922-sta: vht-request\nrtw8922-sta: phy-unchanged\n" + sample)
            log.write_text(text + sample.replace("2501", str(1 << 64)) +
                           sample.replace("2501", "private") + "rtw8922-sta: he-request private\n")
            state = lab.progress(log)
            self.assertEqual(state["rtw8922_sta"], ["start", "he-request", "phy-not-ready",
                                                    "vht-request", "phy-unchanged"])
            self.assertEqual(state["rtw8922_queue"]["recovery_us"], 2501)
            self.assertNotIn("private", json.dumps(state))
            log.write_text(text + "rtw8922-sta: start\n")
            self.assertNotIn("rtw8922_queue", lab.progress(log))

    def test_fixed_station_flow_is_numeric_bounded_and_scoped_to_a_launch(self):
        # Keep a literal sample so a producer/parser schema mismatch is visible.
        sample = ("2026-01-01 11:22:33 radio: rtw8922-flow: rx_data=120 rx_ba=110 reordered=3 "
                  "gaps=1 late=1 duplicates=0 deferred_drop=0 tx_data=70 ampdu=60 acked=59 "
                  "amsdu=30 retry_fail=1 rate_down=0 tx_busy=2 tx_peak=12 tx_drop=0 sta_rx_drop=0 "
                  "sta_tx_drop=0 tap_peak=3 tap_drop=0 tap_fail=0 sta_rate=8 sta_fail=0\n")
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory)/"run.log"
            log.write_text(sample)
            self.assertNotIn("rtw8922_flow", lab.progress(log))
            lines = "rtw8922-sta: start\n" + sample
            for bad in ["private-text", "22 extra=33", "18446744073709551616", "-1"]:
                lines += sample.replace("rx_data=120", "rx_data=" + bad)
            lines += "rtw8922-sta: handback\n" + sample.replace("rx_data=120", "rx_data=999")
            log.write_text(lines)
            last = lab.progress(log)
            self.assertEqual(last["rtw8922_flow"]["rx_data"], 120)
            self.assertEqual(last["rtw8922_flow"]["acked"], 59)
            self.assertNotIn("private-text", json.dumps(last))
            self.assertEqual(last["next"], "verify_windows_wifi")
            log.write_text(lines + "rtw8922-sta: start\nrtw8922-sta: resume-confirmed\n")
            new = lab.progress(log)
            self.assertNotIn("rtw8922_flow", new)
            self.assertEqual(new["rtw8922_sta"], ["start", "resume-confirmed"])

    def test_pressure_counters_are_optional_numeric_and_only_in_active_session(self):
        sample = ("2026-01-01 11:22:33 radio: rtw8922-perf: slide_ready=61 resync=1 shm_rx_drop=0 "
                  "crc=11 icv=0 rx_rate=810 tx_rate=552 vht=300 rx_ba_bytes=4294967297 tx_ba_bytes=101 "
                  "rx_retry=7 ba_limit=60 preflight=1024 peer_us=51 full_us=360 slots_valid=1 slots_here=12\n")
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory)/"run.log"
            log.write_text("rtw8922-sta: resume\n" + sample)
            self.assertNotIn("rtw8922_perf", lab.progress(log))
            lines = "rtw8922-sta: start\n" + sample
            for bad in ["private-text", "-2", "1 name=private", "18446744073709551616", "12.0"]:
                lines += sample.replace("slide_ready=61", "slide_ready=99").replace("slots_here=12", "slots_here=" + bad)
            lines += "rtw8922-sta: handback\n" + "rtw8922-sta: native-ready\n"*17
            log.write_text(lines + sample.replace("slide_ready=61", "slide_ready=99"))
            last = lab.progress(log)
            self.assertEqual(last["rtw8922_perf"]["slide_ready"], 61)
            self.assertEqual(last["rtw8922_perf"]["rx_ba_bytes"], 4294967297)
            self.assertEqual(last["next"], "verify_windows_wifi")
            self.assertNotIn("rtw8922_flow", last)
            self.assertNotIn("private", json.dumps(last))
            log.write_text(lines + "rtw8922-sta: start\n")
            self.assertNotIn("rtw8922_perf", lab.progress(log))

    def test_observation(self):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory)/"run.log"
            log.write_text("radio: firmware alive\nradio: ready on channel 149\nrx: 7 frames, 0 awdl\n")
            self.assertEqual(lab.progress(log)["next"], "awdl_rx")
            log.write_text("radio: ready on channel 44\nrx: 50 frames, 1 AWDL action frames\n")
            self.assertEqual(lab.progress(log)["next"], "confirm_tx_on_peer")
            log.write_text("radio: ready on channel 44\nrx: 5 frames, 1 awdl\nradio: ready on channel 6\n")
            self.assertEqual(lab.progress(log)["next"], "awdl_rx")

    def test_fixed_station_markers_are_bounded_and_do_not_echo_log_data(self):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory)/"run.log"
            log.write_text("rtw8922-sta: start\nradio: ready on channel 44\nrx: 5 frames, 1 awdl\n"
                           "rtw8922-sta: awdl-exit\nrtw8922-sta: handback\n"
                           "2026-01-01 11:22:33 rtw8922-sta: start\nradio: ready on channel 149\n"
                           "radio: rtw8922-sta: awdl-exit\nrtw8922-sta: private-text\n"
                           "rtw8922-sta: awdl-exit private-text\n"
                           "rtw8922-sta: gateway-rejoin\nrtw8922-sta: gateway-alternate\n"
                           "rtw8922-sta: gateway-alternate private-text\nrtw8922-sta: gateway-recovered\n"
                           "rtw8922-sta: resume\nrtw8922-sta: handback\n")
            result = lab.progress(log)
            self.assertEqual(result["rtw8922_sta"],
                             ["start", "gateway-rejoin", "gateway-alternate", "gateway-recovered", "resume", "handback"])
            self.assertEqual(result["next"], "verify_windows_wifi")
            self.assertFalse(result["awdl_rx"])
            self.assertNotIn("private-text", json.dumps(result))
            log.write_text("rtw8922-sta: awdl-restart\n"*100)
            self.assertLessEqual(len(lab.progress(log)["rtw8922_sta"]), 16)

    def test_scaffold(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)/"lab-demo"
            lab.scaffold(path)
            manifest = json.loads((path/"radio.json").read_text())
            self.assertEqual(manifest["hardware"], [])
            with self.assertRaises(FileExistsError):
                lab.scaffold(path)


if __name__ == "__main__":
    unittest.main()
