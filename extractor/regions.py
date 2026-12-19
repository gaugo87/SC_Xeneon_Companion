"""Bind mining providers to named map objects using the containing SOC graph."""

import io
import json
import re
import struct as st
import xml.etree.ElementTree as ET
import zipfile
from collections import defaultdict
from pathlib import Path

from base import csvout, save
from db import ch, get, ids, offs, tr, types
from pak import entries, extract
from soc import cry

stars = {k.lower(): k for k in types["StarMapObject"]}
places = []
for k in stars.values():
    r = get(k)
    places.append(
        [
            k,
            ids[k],
            tr(r.get("name")),
            r.get("parent"),
            r.get("type"),
            r.get("jurisdiction"),
            tr(r.get("description")),
        ]
    )
csvout("places.csv", "Record|GUID|Name|Parent|Type|Jurisdiction|Description", places)
providers = defaultdict(set)
children = defaultdict(set)
links = defaultdict(set)
problems = []


def norm(s):
    return s.lower().replace("\\", "/").removeprefix("data/")


def inspect_soc(path, stats):
    source = norm(path)
    stem = Path(source).stem
    z = zipfile.ZipFile(io.BytesIO(extract(ch, stats)))
    for member in z.infolist():
        leaf = member.filename.lower().split("/")[-1]
        if leaf not in (stem + ".xml", "pivot.entxml", stem + ".soc"):
            continue
        member.orig_filename = member.filename.replace("/", chr(92))
        raw = z.read(member)
        if leaf.endswith(".soc"):
            if b"HarvestableProviderComponent" not in raw:
                continue
            offsets = (m.start() for m in re.finditer(rb"CryXmlB\x00", raw))
        else:
            offsets = [0]
        for offset in offsets:
            try:
                doc = cry(raw[offset:])
            except (ValueError, ET.ParseError, st.error, IndexError) as error:
                problems.append((source, leaf, offset, type(error).__name__))
                continue
            for node in doc.iter("HarvestableProviderComponent"):
                preset = offs.get(node.get("preset", "").lower())
                if preset:
                    providers[source].add((preset, member.filename, offset))
            for child in doc.iter("Child"):
                name = norm(child.get("name", ""))
                if name:
                    children[source].add(name)
                rec_name = offs.get(child.get("starMapRecord", "").lower())
                if rec_name and rec_name.startswith("StarMapObject."):
                    links[source].add(rec_name)
                    if name:
                        links[name].add(rec_name)


for path, stats0 in entries(
    ch, re.compile(r"(?i)^data/objectcontainers/pu/system/.+?\.socpak\t")
):
    try:
        inspect_soc(path, stats0)
    except (zipfile.BadZipFile, RuntimeError, ET.ParseError) as exc:
        problems.append((path, "archive", 0, type(exc).__name__))
regions = set()
for v in json.loads(Path(ch + ".soc").read_bytes()):
    k = offs.get(v["provider"].get("preset"))
    if k and v["star"] and v["child"]:
        regions.add((k, v["star"], "surface", norm(v["soc"]), v["pivot"], 0))
for path, presets in providers.items():
    for k, entry, off in presets:
        if not k.startswith("HarvestableProviderPreset."):
            continue
        for star in links[path]:
            regions.add((k, star, "container", path, entry, off))
        # A sibling landmark contextualizes an area, never a live rock or exact position.
        for parent, kids in children.items():
            if path not in kids or not any(
                t in path for t in ("gascloud", "asteroid", "belt", "lagrange")
            ):
                continue
            if len(parent.split("/")) < 6 or len(kids) > 35:
                continue
            for star in links[parent]:
                regions.add((k, star, "nearby", parent, path + "#" + entry, off))
csvout("regions.csv", "Preset|Star|Relation|Source|Entry|Offset", sorted(regions))
save("region-issues.json", problems)
print(
    "Mapped regions:",
    len(regions),
    "providers:",
    len(providers),
    "unreadable fragments:",
    len(problems),
)
