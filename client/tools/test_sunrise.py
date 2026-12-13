"""Offline port checks. Run from a Sunset Git checkout, with Python 3.11+ and Git."""

import hashlib
import json
from pathlib import Path
import tempfile
import tomllib
import unittest
import zipfile

import sunrise


class SunriseTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = sunrise.read(sunrise.SOURCE / "horizon-mod.toml")
        cls.pin = tomllib.loads(sunrise.read(sunrise.PORT / "pin.toml"))

    def test_manifest_preserves_unrelated_hooks_and_late_modules(self):
        original = tomllib.loads(self.text)
        port = sunrise.manifest(self.text, self.pin)
        self.assertEqual(tomllib.loads(sunrise.encode(port)), port)
        self.assertEqual(port["version"], original["version"])
        self.assertEqual(port["id"], "sunset")
        src, dest = original["native"], port["native"]
        self.assertEqual(dest["sunrise"], self.pin["sunrise"])
        self.assertNotIn("horizon", dest)
        self.assertEqual(dest["mixins"], src["mixins"])
        self.assertEqual([row["id"] for row in dest["module"]],
                         [row["id"] for row in src["module"] if row["id"] not in self.pin["skip_modules"]])
        hooks = {row["id"]: row for row in dest["mixin"]}
        self.assertEqual(set(hooks), ({r["id"] for r in src["mixin"]} - set(self.pin["skip_mixins"]))
                         | {r["id"] for r in self.pin["extra"]})
        for row in src["mixin"]:
            key = row["id"]
            if key in self.pin["skip_mixins"] or key in self.pin["replace"]:
                continue
            expected = json.loads(sunrise.rename(json.dumps(row)))
            expected["target"] = self.pin["targets"].get(key, expected["target"])
            self.assertEqual(hooks[key], expected)
        self.assertNotIn("selector", hooks["screen_keys"])
        self.assertEqual(hooks["screen_keys"]["kind"], "RETURN")

    def test_rejects_stale_or_conflicting_pin(self):
        for change in ({"mixins": "0" * 40}, {"game": "0"},
                       {"targets": {"missing": "foo"}}, {"skip_mixins": ["screen_keys"]},
                       {"extra": [{"id": "screen_keys"}]}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                sunrise.manifest(self.text, {**self.pin, **change})

if __name__ == "__main__":
    unittest.main()
