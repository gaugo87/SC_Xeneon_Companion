"""Check the companion's static labels without reading any game data."""

import json
from pathlib import Path
import re
import unittest


WEB = Path(__file__).resolve().parents[1] / "web"
STRING = r'"(?:[^"\\]|\\.)*"'


class TranslationTests(unittest.TestCase):
    def test_labels_and_placeholders(self):
        source = (WEB / "i18n.ts").read_text(encoding="utf-8")
        labels = set()
        for key, row in re.findall(rf"^    ({STRING}): (\[.*\]),?$", source, re.M):
            english = json.loads(key)
            self.assertNotIn(english, labels)
            labels.add(english)
            values = json.loads(row)
            self.assertEqual(len(values), 4, english)
            slots = sorted(re.findall(r"{\w+}", english))
            for value in values:
                self.assertEqual(sorted(re.findall(r"{\w+}", value)), slots, english)
        for file in WEB.glob("*.ts"):
            for key in re.findall(rf"\btr\(\s*({STRING})", file.read_text(encoding="utf-8")):
                self.assertIn(json.loads(key), labels, file.name)
