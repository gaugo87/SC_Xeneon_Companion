"""Assemble the versioned SQLite catalogue and a report. No user data is read."""

import csv
import json
import os
import sqlite3
from datetime import datetime, timezone
from pathlib import Path

# The order here is the typed boundary between extraction and publication.
# :i and :r are SQLite integer and real. Raw conditions and branching costs stay JSON.
SPECS = {
    "mission_briefs": (
        "briefs",
        "contract_id generator source_field description_key description",
    ),
    "vehicle_profiles": (
        "vehicle_profiles",
        "record source_field manufacturer name description crew:i career role career_ref role_ref modification",
    ),
    "ammo_containers": (
        "ammo_containers",
        "record source_field ammo initial_count:i max_count:i warning:r",
    ),
    "records": ("index", "record guid path byte_offset:i byte_length:i"),
    "items": (
        "fiches",
        "record guid path source_field name_key name item_type subtype size:i grade:i manufacturer tags",
    ),
    "loadouts": ("montages", "parent source_field port class_name item item_guid"),
    "ports": ("ports-dcb", "parent source_field definition"),
    "ships": (
        "ships",
        "record guid name class_name vehicle_xml hull signature image image_sha256 triangles:i skipped:i issue",
    ),
    "recipes": (
        "recettes",
        "blueprint guid path product product_guid name tier:i seconds:r source_field mandatory_cost optional_costs",
    ),
    "ingredients": (
        "ingredients",
        "blueprint product tier:i seconds:r source_field branch ingredient guid name quantity:r unit min_quality:r",
    ),
    "blueprint_rewards": (
        "obtention-plans",
        "origin source source_guid source_field contract_id flags chance:r outcomes pool pool_guid pool_size:i slot:i weight:r blueprint blueprint_guid",
    ),
    "contracts": (
        "contrats",
        "generator generator_guid source_field id flags internal_name template broker family title_key title giver_key giver faction scope min_rank max_rank once_only sub_count:i money reputation calculated_rep other_rewards conditions",
    ),
    "variants": ("variantes", "generator parent_id source_field id overrides"),
    "legacy_missions": (
        "broker",
        "record guid path unreleased once_only offer title_key title giver giver_record type reward:r max_reward:r currency plus_bonuses bonus reputation conditions",
    ),
    "contract_results": (
        "resultats",
        "generator contract_field contract_id source_field result_type outcomes detail",
    ),
    "item_rewards": (
        "recompenses-objets",
        "generator contract_field source_field flags outcomes result_type item guid name quantity:r rental_minutes:r owner_only destination home",
    ),
    "ranks": (
        "rangs",
        "scope scope_guid position:i standing guid name threshold:i ceiling:i",
    ),
    "locations": ("places", "record guid name parent type jurisdiction description"),
    "mining_locations": (
        "regions",
        "provider location relation archive_member source_entry byte_offset:i",
    ),
    "mining": (
        "minage",
        "surface provider provider_guid source_field mode group_weight:r relative_weight:r area_overrides:i cluster cluster_guid profile profile_guid rock rock_guid composition_field composition composition_guid signature_field rs:r part:i element element_guid resource resource_guid name min_percent:r max_percent:r probability:r refined",
    ),
    "cluster_sizes": ("clusters", "cluster rocks:i"),
    "shop_stock": (
        "inventaires-locaux",
        "file shop_id source_field guid record name buy_price:r sell_price:r current_inventory:r max_inventory:r rental_offerings",
    ),
}
RAW = {
    "plans": "blueprints",
    "pools-et-defauts": "resources_pools_defaults",
    "sources-contrats": "contracts",
    "conteneurs": "loot_containers",
    "butin-et-boutiques": "loot_shops",
    "parametres-minage": "mining",
}


def encode(x):
    return json.dumps(x, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def import_tables(db, base):
    csv.field_size_limit(64 * 1024 * 1024)
    for table, (file, spec) in SPECS.items():
        columns = spec.split()
        fields = [
            x.split(":")[0]
            + " "
            + (
                "INTEGER"
                if x.endswith(":i")
                else "REAL"
                if x.endswith(":r")
                else "TEXT"
            )
            for x in columns
        ]
        db.execute(f"CREATE TABLE {table} ({','.join(fields)})")
        with (base / (file + ".csv")).open(encoding="utf-8-sig", newline="") as fp:
            data = csv.reader(fp, delimiter=";")
            if len(next(data)) != len(fields):
                raise ValueError("Column mismatch: " + table)
            db.executemany(
                f"INSERT INTO {table} VALUES ({','.join('?' * len(fields))})",
                ([x if x != "" else None for x in row] for row in data),
            )
    db.execute(
        "CREATE TABLE raw_records(domain TEXT,record TEXT,body TEXT NOT NULL CHECK(json_valid(body)),PRIMARY KEY(domain,record)) WITHOUT ROWID"
    )

    def raw():
        for file, domain in RAW.items():
            with (base / (file + ".jsonl")).open(encoding="utf8") as fp:
                for line in fp:
                    yield domain, json.loads(line)["record"], line

    db.executemany("INSERT OR IGNORE INTO raw_records VALUES(?,?,?)", raw())
    db.execute(
        "CREATE TABLE localizations(key TEXT PRIMARY KEY COLLATE NOCASE,value TEXT) WITHOUT ROWID"
    )
    with Path(os.environ["SC"] + ".ini").open(
        encoding="utf-8-sig", errors="replace"
    ) as fp:
        db.executemany(
            "INSERT OR REPLACE INTO localizations VALUES(?,?)",
            (line.rstrip().split("=", 1) for line in fp if "=" in line),
        )
    db.execute(
        "CREATE TABLE vehicle_definitions(record TEXT PRIMARY KEY, field TEXT, xml TEXT)"
    )
    db.executemany(
        "INSERT INTO vehicle_definitions VALUES(?,?,?)",
        ((k, *v) for k, v in read_json(base / "vehicules.json").items()),
    )
    db.execute("CREATE TABLE kiosks(record TEXT,component INTEGER,definition TEXT)")
    db.executemany(
        "INSERT INTO kiosks VALUES(?,?,?)",
        ((k, i, encode(d)) for k, i, d in read_json(base / "kiosques.json")),
    )
    db.execute("CREATE TABLE assemblies(signature TEXT PRIMARY KEY,details TEXT)")
    db.executemany(
        "INSERT INTO assemblies VALUES(?,?)",
        ((k, encode(v)) for k, v in read_json(base / "visuals.json").items()),
    )


def write_release():
    channel = os.environ["SC"]
    base = Path("corpus") / channel
    source = read_json(Path("identity.json"))
    if source["channel"] != channel:
        raise ValueError("Wrong channel")
    destination = Path("result")
    destination.mkdir()
    db = sqlite3.connect(destination / "catalog.sqlite")
    try:
        db.execute("PRAGMA user_version=" + str(int(source["schema"])))
        db.execute("CREATE TABLE metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
        created = datetime.now(timezone.utc).isoformat()
        with db:
            db.executemany(
                "INSERT INTO metadata VALUES(?,?)",
                [
                    ("identity", encode(source)),
                    ("files", encode(read_json(Path(channel + ".files")))),
                    ("created_utc", encode(created)),
                ],
            )
            import_tables(db, base)
            db.executescript(
                Path(__file__).with_name("catalog.sql").read_text(encoding="utf8")
            )
            db.execute("ANALYZE")
        counts = {
            tab: db.execute("SELECT count(*) FROM " + tab).fetchone()[0]
            for tab in SPECS
        }
        counts["illustrated"], counts["images"], counts["distinct_png"] = db.execute(
            "SELECT count(image),count(distinct image),count(distinct image_sha256) FROM ships"
        ).fetchone()
        counts["hulls"] = db.execute(
            "SELECT count(distinct hull) FROM ships"
        ).fetchone()[0]
        counts["with_skipped_parts"] = db.execute(
            "SELECT count(*) FROM ships WHERE skipped>0"
        ).fetchone()[0]
        if counts["illustrated"] < 0.90 * counts["ships"]:
            raise ValueError("Ship image coverage below 90%")
        issues = {}
        for tag, name in [
            ("local_inventory", "index-inventaires"),
            ("mining", "ecarts-minage"),
            ("locations", "region-issues"),
        ]:
            d = read_json(base / (name + ".json"))
            issues[tag] = d["erreurs"] if isinstance(d, dict) else d
        db.row_factory = sqlite3.Row
        issues["missing_hulls"] = [
            dict(r)
            for r in db.execute(
                "SELECT class_name,hull,issue FROM ships WHERE image IS NULL"
            )
        ]
        issues["incomplete_mounts"] = [
            dict(r)
            for r in db.execute(
                "SELECT class_name,signature,skipped FROM ships WHERE skipped>0"
            )
        ]
        issues["skipped_parts"] = {
            k: v["skipped"]
            for k, v in read_json(base / "visuals.json").items()
            if v.get("skipped")
        }
        report = {
            "created_utc": created,
            "source": source,
            "counts": counts,
            "issues": {k: len(v) for k, v in issues.items()},
        }
        for name, body in [("manifest", report), ("issues", issues)]:
            (destination / (name + ".json")).write_text(
                json.dumps(body, ensure_ascii=False, indent=2), encoding="utf8"
            )
        folder = destination / "visuals"
        folder.mkdir()
        for (rel,) in db.execute(
            "SELECT DISTINCT image FROM ships WHERE image IS NOT NULL"
        ):
            img = Path(rel)
            if img.parent != Path("visuals") or img.suffix != ".png":
                raise ValueError("Invalid image reference")
            img.rename(folder / img.name)
    finally:
        db.close()


if __name__ == "__main__":
    write_release()
