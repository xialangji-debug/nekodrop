# SPDX-License-Identifier: GPL-2.0-only
import json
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
                           "rtw8922-sta: gateway-rejoin\nrtw8922-sta: gateway-recovered\n"
                           "rtw8922-sta: resume\nrtw8922-sta: handback\n")
            result = lab.progress(log)
            self.assertEqual(result["rtw8922_sta"],
                             ["start", "gateway-rejoin", "gateway-recovered", "resume", "handback"])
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
