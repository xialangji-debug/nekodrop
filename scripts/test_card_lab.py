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
