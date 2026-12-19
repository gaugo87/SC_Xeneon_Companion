"""Offline unit tests. Use test_catalog.py to exercise installed snapshots."""

import json
import os
import tempfile
import sqlite3
from contextlib import closing
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import build
import localization


class BuilderTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        # Windows may hand out a short (8.3) TEMP path. Match the builder's canonical paths.
        self.root = Path(folder.name).resolve()
        env = patch.dict(os.environ, {"LOCALAPPDATA": str(self.root / "profile")})
        env.start()
        self.addCleanup(env.stop)
        self.options = SimpleNamespace(verify=False, force=True, jobs=1)
        self.game = self.root / "Game With Spaces"
        self.catalogs = build.app_dir() / "catalogs"
        for name, number in [("LIVE", 101), ("PTU", 202)]:
            channel = self.game / name
            channel.mkdir(parents=True)
            (channel / "Data.p4k").write_bytes(b"fixture")
            self.write_build(name, number)

    def write_build(self, name, number):
        (self.game / name / "build_manifest.id").write_text(
            json.dumps({"Data": {"RequestedP4ChangeNum": number}})
        )

    def test_detect_other_builds_without_mixing_channels(self):
        for name in ("HOTFIX", "EPTU", "partial"):
            folder = self.game / name
            folder.mkdir()
            (folder / "Data.p4k").write_bytes(b"fixture")
        self.write_build("HOTFIX", 303)
        self.write_build("EPTU", 404)
        roots = build.discover(self.game / "HOTFIX")
        self.assertEqual(roots, [self.game])
        self.assertEqual(set(build.installations(roots)), {"LIVE", "PTU"})
        self.assertEqual(build.additional_installations(roots), [
            dict(channel="EPTU", build="404"), dict(channel="HOTFIX", build="303")
        ])

    def translation_request(self, **args):
        return dict(dict(action="apply", source="https://translations.example.org/download/FR.ini?channel=live",
                         auto=True, build="101", channel="LIVE"), **args)

    @patch("localization.game_open", return_value=False)
    @patch("localization.download")
    def test_remote_translation_poll_and_restore(self, fetch, _):
        original = b"previous=original"
        target = self.game / "LIVE" / "Data" / "Localization" / "english" / "global.ini"
        target.parent.mkdir(parents=True)
        target.write_bytes(original)
        env = patch.dict(os.environ, {"SC_ROOT": str(self.game)})
        env.start()
        self.addCleanup(env.stop)
        entries = "\n".join(f"Item{i}=Écho" for i in range(120)).encode()
        fetch.return_value = (entries, '"a"')
        run = lambda verb: localization.run(self.translation_request(action=verb))
        with patch("localization.time.time", return_value=100):
            self.assertTrue(run("apply")["backup"])
            self.assertEqual(target.read_bytes(), entries)
            self.assertEqual(run("poll"), {})
            self.assertEqual(fetch.call_count, 1)
        with patch("localization.time.time", return_value=3800):
            fetch.return_value = (None, '"a"')
            self.assertEqual(run("poll")["result"], "current")
            fetch.assert_called_with("https://translations.example.org/download/FR.ini?channel=live", '"a"')
        with patch("localization.time.time", return_value=7500):
            fetch.return_value = (entries + b"\nNext=1", '"b"')
            self.assertEqual(run("poll")["result"], "updated")
            self.assertTrue(target.read_bytes().endswith(b"Next=1"))
        with patch("localization.time.time", return_value=11200):
            fetch.return_value = (b"<html>Error</html>", None)
            self.assertEqual(run("poll")["result"], "invalid")
            self.assertTrue(target.read_bytes().endswith(b"Next=1"))
        self.assertFalse(run("restore")["auto"])
        self.assertEqual(target.read_bytes(), original)
        self.assertFalse((self.game / "PTU" / "Data").exists())
        self.write_build("LIVE", 102)
        with self.assertRaisesRegex(localization.Problem, "changed"):
            run("apply")
        changed=localization.run(self.translation_request(build="102",action="read"))
        self.assertFalse(changed["auto"])
        self.assertEqual(changed["source"], "")

    @patch("localization.download")
    def test_translation_build_and_game_guards(self, fetch):
        entries = "\n".join(f"Text{i}=Texte" for i in range(120)).encode("utf-8-sig")
        fetch.return_value = (entries, None)
        (self.game / "PTU" / "user.cfg").write_text('g_language = "french"')
        target = self.game / "PTU" / "Data" / "Localization" / "french" / "global.ini"
        args = self.translation_request(channel="PTU", build="202", source="https://other.example/ptu.ini")
        with patch.dict(os.environ, {"SC_ROOT": str(self.game)}):
            with patch("localization.game_open", side_effect=[False, True]):
                with self.assertRaisesRegex(localization.Problem, "game"):
                    localization.run(args)
            self.assertFalse(target.exists())
            with patch("localization.game_open", return_value=False):
                self.assertEqual(localization.run(args)["result"], "updated")
            self.assertEqual(entries, target.read_bytes())
            self.assertFalse(localization.run(dict(args, action="disable"))["auto"])
            self.assertFalse((self.game / "LIVE" / "Data").exists())

    def prepare_briefs(self):
        base = self.catalogs / "LIVE"
        generation = "101/" + "a" * 32
        directory = base / generation
        directory.mkdir(parents=True)
        (base / "current.json").write_text(json.dumps(dict(generation=generation, database="catalog.sqlite")))
        db = directory / "catalog.sqlite"
        with closing(sqlite3.connect(db)) as catalog:
            catalog.executescript("""
                CREATE TABLE mission_briefs(description_key, generator, description);
                CREATE TABLE localizations(key PRIMARY KEY,value TEXT);
                CREATE TABLE raw_records(domain,record,body);
                CREATE TABLE contracts(id,template);
                INSERT INTO mission_briefs VALUES('@Contract_Desc','ContractGenerator.X','Name'),
                    ('@pool','ContractGenerator.Org','~mission(Contractor|Desc)');
                INSERT INTO localizations(key) VALUES('Org_Test_Desc_001'),('Org_Test_Title_001'),('Ship_Desc_001');
            """)
        return db

    @patch("localization.destination", side_effect=AssertionError("Access to game file"))
    @patch("localization.download")
    def test_companion_only_translation(self, fetch, _):
        catalog = self.prepare_briefs()
        before = catalog.read_bytes()
        path = self.game / "LIVE" / "Data" / "Localization" / "english" / "global.ini"
        path.parent.mkdir(parents=True)
        path.write_bytes(b"Contract_Desc=English with custom annotations")
        request = self.translation_request(scope="briefs")
        run = lambda verb: localization.run(dict(request, action=verb))
        fetch.return_value = (b"contract_desc,P=Nom : ~mission(TargetName)\nShip_Desc_001=Ship\nOrg_Test_Desc_001=Contrat",
                              '"tag"')
        with patch("localization.time.time", return_value=150):
            item = run("apply")
            self.assertTrue(item["enabled"] and item["auto"])
            self.assertEqual(item["count"], 2)
            self.assertEqual(run("poll"), {})
        fetch.return_value = (b"<!doctype html>", None)
        with patch("localization.time.time", return_value=3900):
            self.assertEqual(run("poll")["result"], "invalid")
            fetch.assert_called_with(request["source"], '"tag"')
        fetch.return_value = (b"Item_123=Other game text", None)
        with self.assertRaisesRegex(localization.Problem, "no_briefs"):
            run("apply")
        self.assertFalse(run("disable")["enabled"])
        self.assertEqual(run("poll"), {})
        self.assertTrue(run("enable")["enabled"])
        self.assertFalse(run("stop")["auto"])
        db = build.app_dir() / "briefs" / "LIVE" / "101" / "texts.sqlite"
        with closing(sqlite3.connect(db)) as conn:
            self.assertEqual(dict(conn.execute("SELECT key,value FROM briefs")), {
                "contract_desc": "Nom : ~mission(TargetName)", "org_test_desc_001": "Contrat"})
        other = dict(request, action="read", build="102")
        self.assertFalse(localization.run(other)["enabled"])
        with self.assertRaisesRegex(localization.Problem, "catalog"):
            localization.run(dict(other, action="apply"))
        self.assertEqual(path.read_bytes(), b"Contract_Desc=English with custom annotations")
        self.assertEqual(catalog.read_bytes(), before)

    @patch("localization.download")
    def test_companion_objectives_and_legacy_cache(self, fetch):
        catalog = self.prepare_briefs()
        family = "ContractTemplate.Sample"
        with closing(sqlite3.connect(catalog)) as conn, conn:
            conn.execute("INSERT INTO contracts VALUES('contract-a', ?)", (family,))
            token = {"_": "ObjectiveDisplayInfo", "shortDescription": "@NextStep"}
            conn.execute("INSERT INTO raw_records VALUES('contracts',?,?)",
                         (family, json.dumps({"data": {"objectiveTokens": [token]}})))
            conn.executescript("""
                INSERT INTO localizations VALUES('NextStep,P','Go to ~mission(Location)'),
                   ('sample_obj_short','Scan'),('sample_obj_long','Wait');
            """)
        before = catalog.read_bytes()
        path = build.app_dir() / "briefs" / "LIVE" / "101" / "texts.sqlite"
        request = self.translation_request(scope="briefs", action="apply")
        fetch.return_value = (b"Contract_Desc=Intro", '"tag"')
        localization.run(request)
        with closing(sqlite3.connect(path)) as db, db:
            db.execute("UPDATE settings SET data=json_remove(data,'$.objective_index')")
            db.execute("DROP TABLE objectives")
        fetch.return_value = (b"Contract_Desc=Intro\nnextstep=Rejoindre ~mission(Location)\n"
                              b"sample_obj_short=Scanner\nsample_obj_long=A\nsample_obj_long=B", '"tag"')
        self.assertEqual(localization.run(request)["count"], 3)
        fetch.assert_called_with(request["source"], None)
        with closing(sqlite3.connect(path)) as db:
            data = json.loads(db.execute("SELECT data FROM objectives WHERE id=1").fetchone()[0])
        self.assertEqual(data["pairs"], [
            ["nextstep,p", "Go to ~mission(Location)", "Rejoindre ~mission(Location)"],
            ["sample_obj_short", "Scan", "Scanner"]])
        self.assertEqual(data["scopes"][data["families"]["contract-a"]], ["nextstep"])
        fetch.return_value = (b"Contract_Desc=Intro", '"new"')
        localization.run(request)
        with closing(sqlite3.connect(path)) as db:
            self.assertEqual(json.loads(db.execute("SELECT data FROM objectives").fetchone()[0])["pairs"], [])
        self.assertEqual(catalog.read_bytes(), before)

    @patch("localization.download", side_effect=AssertionError("Local files stay offline"))
    def test_companion_file_import(self, _):
        self.prepare_briefs()
        user_file = self.root / "traduction perso.ini"
        user_file.write_text("Contract_Desc=Éliminez la cible", encoding="utf-16")
        request = self.translation_request(scope="briefs", action="import")
        with patch.dict(os.environ, {"SCFC_BRIEF_FILE": str(user_file)}):
            result = localization.run(request)
            self.assertTrue(result["enabled"])
            self.assertFalse(result["auto"])
            self.assertEqual(result["source"], "")
            self.assertEqual(result["filename"], user_file.name)
            user_file.write_bytes(b"Contract_Desc=one\nContract_Desc=other")
            with self.assertRaisesRegex(localization.Problem, "no_briefs"):
                localization.run(request)
        self.assertFalse((build.app_dir() / "translations").exists())

    def test_translation_urls(self):
        for url in ["ftp://example.org/lang.ini", "javascript:test", "https:///missing-host",
                    "https://user:pass@example.org/link", "https://host:invalid/a.ini",
                    "https://example.org/a.ini\nHeader: other"]:
            with self.assertRaisesRegex(localization.Problem, "invalid"):
                localization.raw_url(url)
        for url in ["https://cdn.example/a%20file.ini", "https://example.org/download?id=9&lang=fr",
                    "http://localhost:9000/en.ini"]:
            self.assertEqual(localization.raw_url(url), url)
        self.assertEqual(localization.raw_url("https://github.com/demo/text/blob/main/global.ini"),
                         "https://raw.githubusercontent.com/demo/text/main/global.ini")

    def test_localization_overlay_and_channel_updates(self):
        target = self.game / "LIVE" / "data" / "Localization" / "french"
        target.mkdir(parents=True)
        (self.game / "LIVE" / "user.cfg").write_text('g_language = "french"')
        path = target / "global.ini"
        path.write_text("test,1=Écho=12\n;ignored=value", encoding="utf-8-sig")
        build.overlay(self.root, self.game, "LIVE")
        text = (self.root / "LIVE.local.ini").read_text(encoding="utf-8")
        self.assertIn("test=Écho=12", text)
        self.assertNotIn("ignored", text)
        sources = build.installations([self.game])
        self.assertEqual(build.inspect_catalogs(sources)["LIVE"]["state"], "missing")
        parent = self.catalogs / "LIVE"
        parent.mkdir(parents=True)
        folder = self.root / "new"
        folder.mkdir()
        (folder / "manifest.json").write_text(json.dumps({"source": build.identity(self.game, "LIVE")}))
        (folder / "catalog.sqlite").touch()
        build.publish(parent, folder, "101")
        self.assertEqual(build.inspect_catalogs(sources)["LIVE"]["state"], "current")
        path.write_text("test=changed")
        self.assertEqual(build.inspect_catalogs(sources)["LIVE"]["state"], "stale")
        self.assertNotIn("localization", build.identity(self.game, "PTU"))
        (build.app_dir() / "catalog-options.json").write_text('{"translations":false}')
        self.assertNotIn("localization", build.identity(self.game, "LIVE"))

    def test_channels_are_independent(self):
        roots = build.installations(build.discover(self.game / "PTU"))
        self.assertEqual(set(roots), {"LIVE", "PTU"})
        self.assertEqual(build.info(roots["PTU"], "PTU")["build"], "202")
        (self.game / "PTU" / "Data.p4k").unlink()
        self.assertEqual(list(build.installations([self.game])), ["LIVE"])

    def test_untrusted_version_never_becomes_a_path(self):
        self.write_build("PTU", "../previous")
        with self.assertRaises(ValueError):
            build.info(self.game, "PTU")

    def test_pointer_must_remain_in_channel(self):
        (self.root / "current.json").write_text(
            json.dumps({"generation": "../outside"})
        )
        with self.assertRaises(ValueError):
            build.active(self.root)

    def publish_old(self):
        folder = self.root / "old"
        folder.mkdir()
        (folder / "marker").write_text("unchanged")
        parent = self.catalogs / "PTU"
        old = build.publish(parent, folder, "100")
        return parent, old

    def test_failed_build_preserves_catalog_and_profile(self):
        parent, old = self.publish_old()
        profile = build.app_dir() / "user-history"
        profile.write_bytes(b"unchanged")
        with (
            patch("build.shutil.which", return_value="node"),
            patch("build.subprocess.run", side_effect=RuntimeError("test")),
        ):
            with self.assertRaisesRegex(RuntimeError, "test"):
                build.build_one(self.game, "PTU", self.options)
        self.assertEqual(build.active(parent), old)
        self.assertEqual(profile.read_bytes(), b"unchanged")
        self.assertFalse(any(parent.glob(".build-*")))

    def test_patch_during_extraction_is_not_published(self):
        parent, old = self.publish_old()

        def stage(cmd, **kwargs):
            if cmd[-1].endswith("catalog.py"):
                self.write_build("PTU", 203)

        with (
            patch("build.shutil.which", return_value="node"),
            patch("build.subprocess.run", side_effect=stage),
            patch("build.validate", return_value={}),
        ):
            with self.assertRaisesRegex(RuntimeError, "changed"):
                build.build_one(self.game, "PTU", self.options)
        self.assertEqual(build.active(parent), old)

    def test_publication_switch_keeps_previous_generation(self):
        parent, old = self.publish_old()
        folder = self.root / "new"
        folder.mkdir()
        new = build.publish(parent, folder, "101")
        self.assertEqual(build.active(parent), new)
        self.assertEqual((old / "marker").read_text(), "unchanged")
        self.assertNotEqual(new, old)


if __name__ == "__main__":
    unittest.main()
