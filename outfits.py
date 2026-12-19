"""Cache fitted clothing meshes per build. Never read or persist the player's identity."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import sqlite3
import struct
import subprocess
import sys
import tempfile

import numpy as np
from build import SRC, app_dir, discover, info, installations
from pilot import PARTS, POSE_VERSION, triangles
from pose import relaxed_pose


def generate(root, channel, force=False):
    catalog = app_dir() / "catalogs" / channel
    ref = json.loads((catalog / "current.json").read_bytes())["generation"]
    src = info(root, channel)
    if not re.fullmatch(src["build"] + "/[a-f0-9]{32}", ref):
        raise ValueError("Rebuild catalogue first")
    folder = catalog / ref
    meta = json.loads((folder / "manifest.json").read_bytes())["source"]
    if any(meta.get(k) != v for k, v in src.items()):
        raise ValueError("Game changed since catalogue extraction")
    cache = folder / "outfits"
    cache.mkdir(exist_ok=True)
    index = cache / "index.json"
    install = str((root / channel).resolve())
    if not force and index.exists():
        previous = json.loads(index.read_bytes())
        if previous.get("version") == POSE_VERSION and previous.get("install") == install:
            print(channel, "outfit catalogue current")
            return
    os.environ.update(SC_ROOT=str(root), SC=channel)
    sys.path.insert(0, str(SRC))
    import pak
    cwd = Path.cwd()
    with tempfile.TemporaryDirectory(dir=catalog) as tmp:
        try:
            os.chdir(tmp)
            pak.prepare(channel)
            import db
            with sqlite3.connect((folder / "catalog.sqlite").as_uri()+"?mode=ro", uri=True) as conn:
                records = [r[0] for r in conn.execute(
                    "SELECT record FROM items WHERE item_type GLOB 'Char_Armor_*' "
                    "OR item_type GLOB 'Char_Clothing_*' OR item_type GLOB 'Char_Accessory_*'")]
            entries = {p.lower(): v for p,v in pak.entries(channel, re.compile(
                r'(?i)^data/objects/characters/human/male_v7/.*\.skinm?\t'))}
            reference = next(path for path in entries if path.endswith("/" + PARTS[0][:-1]))
            pose = relaxed_pose(pak.extract(channel, entries[reference]))
            # One standard rig, shared by every colour variant. Only explicit
            # wearable skin references qualify, never display props or crates.
            resolved = {}
            missing = set()
            classes = {}
            for record in records:
                if record not in db.rec:
                    continue
                names = {("data/"+val.lower().replace(chr(92),"/")+"m")
                         for key,val in db.walk(db.get(record),"") if isinstance(val,str)
                         and val.lower().endswith(".skin") and key.endswith(".path")}
                ids = []
                for name in sorted(names & entries.keys()):
                    if name in missing:
                        continue
                    if name not in resolved:
                        digest = hashlib.sha256(f"{POSE_VERSION}/{name}".encode()).hexdigest()
                        target = cache / (digest+".gz")
                        if force or not target.exists():
                            try:
                                skin = pak.extract(channel, entries[name[:-1]])
                                mesh = triangles(pak.extract(channel, entries[name]), skin, pose).astype("<f4")
                                if not len(mesh) or np.abs(mesh).max() > 45:
                                    raise ValueError("Invalid skin bounds")
                            except (ValueError, KeyError, StopIteration, IndexError, AssertionError, struct.error):
                                missing.add(name)
                                continue
                            temp = Path(tmp) / "next.gz"
                            temp.write_bytes(gzip.compress(mesh.tobytes(),compresslevel=1,mtime=0))
                            os.replace(temp, target)
                        resolved[name] = digest
                    ids.append(resolved[name])
                if ids:
                    classes[record.split(".",1)[1].lower()] = ids
            if info(root,channel) != src:
                raise ValueError("Game changed during extraction")
            blob = dict(version=POSE_VERSION,build=src["build"],install=install,classes=classes)
            temp = Path(tmp) / "index.json"
            temp.write_text(json.dumps(blob,ensure_ascii=False),encoding="utf-8")
            os.replace(temp,index)
            print(channel,"wearables",len(classes),"/",len(records),"meshes",len(resolved),
                  "unsupported meshes",len(missing))
        finally:
            os.chdir(cwd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--channel", choices=("all","PTU","LIVE"),default="all")
    parser.add_argument("--root",type=Path)
    parser.add_argument("--force",action="store_true")
    args = parser.parse_args()
    for ch, root in installations(discover(args.root)).items():
        if args.channel == "all":
            # The DataCore reader loads a single build per process.
            cmd = [sys.executable,"-B",str(Path(__file__).resolve()),"--channel",ch,"--root",str(root)]
            subprocess.run(cmd+(["--force"] if args.force else []),check=True)
        elif args.channel == ch:
            generate(root,ch,args.force)
