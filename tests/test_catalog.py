"""Opt-in, read-only smoke tests for the installed catalogs."""

import os
import sqlite3
import unittest
from contextlib import closing

import build


@unittest.skipUnless(
    os.environ.get("SC_TEST_CATALOGS") == "1", "requires a local build"
)
class CatalogTests(unittest.TestCase):
    def snapshots(self):
        found = 0
        for channel in build.CHANNELS:
            path = build.active(build.app_dir() / "catalogs" / channel)
            if path:
                found += 1
                yield channel, path
        self.assertGreater(found, 0, "Run Build.ps1 first")

    def test_artifacts_match_channel_and_source(self):
        for channel, path in self.snapshots():
            report = build.validate(path)
            self.assertEqual(report["source"]["channel"], channel)
            self.assertEqual(report["source"]["extractor"], build.source_id())
            self.assertEqual(
                report["counts"]["ships"] - report["counts"]["illustrated"],
                report["issues"]["missing_hulls"],
            )

    def test_ground_visuals(self):
        for channel, path in self.snapshots():
            with self.subTest(channel=channel), closing(
                sqlite3.connect((path / "catalog.sqlite").as_uri() + "?mode=ro", uri=True)
            ) as db:
                rows = db.execute(
                    "SELECT v.record, s.image, s.triangles FROM vehicle_definitions v "
                    "JOIN records r USING(record) LEFT JOIN ships s USING(record) "
                    "WHERE r.path LIKE '%/groundvehicles/%'"
                ).fetchall()
                self.assertTrue(rows)
                for record, image, triangles in rows:
                    self.assertTrue(image and triangles > 0, record)

    def test_power_suit_visuals(self):
        for channel, path in self.snapshots():
            with self.subTest(channel=channel), closing(
                sqlite3.connect((path / "catalog.sqlite").as_uri() + "?mode=ro", uri=True)
            ) as db:
                rows = db.execute(
                    "SELECT i.record, s.image, s.triangles FROM items i "
                    "LEFT JOIN ships s USING(record) WHERE i.subtype='Vehicle_PowerSuit'"
                ).fetchall()
                for record, image, triangles in rows:
                    self.assertTrue(image and triangles > 0, record)

    def test_cross_domain_links(self):
        for channel, path in self.snapshots():
            with (
                self.subTest(channel=channel),
                closing(
                    sqlite3.connect(
                        (path / "catalog.sqlite").as_uri() + "?mode=ro", uri=True
                    )
                ) as db,
            ):
                for query in (
                    "select 1 from mission_blueprints b join recipes r using(blueprint) join ingredients i using(blueprint,tier)",
                    "select 1 from mission_briefs b join contracts c on b.contract_id=c.id where b.description is not null",
                    "select 1 from minerals_by_location where rocks>1 and signature>0",
                    "select 1 from reputation_steps where amount>0 and threshold>0",
                    "select 1 from factory_ammo where max_count>0",
                    "select 1 from vehicle_profiles v join ships s using(record) where crew>0 and image is not null",
                ):
                    self.assertIsNotNone(
                        db.execute(query + " limit 1").fetchone(), query
                    )
                self.assertIsNone(
                    db.execute(
                        "select 1 from ships where image is not null and (triangles<=0 or image_sha256 is null)"
                    ).fetchone()
                )
                self.assertIsNone(
                    db.execute(
                        "select 1 from reputation_steps where threshold>0 and (successes_from_zero*amount<threshold or (successes_from_zero-1)*amount>=threshold)"
                    ).fetchone()
                )
                self.assertIsNone(
                    db.execute(
                        "select 1 from signatures where abs(signature-base_rs*rocks)>.0001"
                    ).fetchone()
                )


if __name__ == "__main__":
    unittest.main()
