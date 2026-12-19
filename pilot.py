"""Build the neutral on-foot reference for each active catalogue, never the player's outfit."""
import argparse
import xml.etree.ElementTree as ET
import json
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from pose import relaxed_pose, skeleton, skin_points
from build import SRC, app_dir, discover, info, installations

POSE_VERSION = 2
PARTS = ("m_rsi_odyssey_undersuit_01.skinm", "m_rsi_odyssey_undersuit_helmet_02.skinm")
STREAMS = {
    0xB3A70D5E, 0xEECDC168, 0x38A581FE, 0xEE057252, 0x9D51C5EE, 0x91329AE9,
    0xD9EED421, 0x677C7B23, 0x6ECA3708, 0xB95E9A1B, 0x9CF3F615,
}


def triangles(raw, skin, pose):
    if raw[:4] != b"#ivo":
        raise ValueError("Unsupported skin signature")
    buf = memoryview(raw)[32:]
    vertices, count, subsets = struct.unpack_from("<3I", buf, 8)
    box = np.frombuffer(buf, "<f4", 6, offset=48).reshape(2, 3).astype(float)
    start = 72 + 48 * subsets
    offset = next(i for i in range(start, min(start + 2048, len(buf) - 8), 4)
                  if struct.unpack_from("<I", buf, i)[0] in STREAMS)
    points = ids = weights = None
    while offset + 8 <= len(buf):
        kind, width = struct.unpack_from("<II", buf, offset)
        if not 1 <= width <= 64:
            break
        offset += 8
        if kind == 0xEECDC168 and width in (2, 4):
            ids = np.frombuffer(buf, "<u" + str(width), count, offset=offset)
        elif (kind, width) in ((0x6ECA3708, 24), (0x677C7B23, 12)):
            weights = np.ndarray((vertices, width), np.uint8, buffer=buf, offset=offset)
        elif kind in (0xB3A70D5E, 0x91329AE9):
            compressed = kind == 0xB3A70D5E
            dtype = np.dtype("<i2" if compressed else "<f4")
            points = np.ndarray((vertices, 3), dtype, buffer=buf, offset=offset,
                                strides=(width, dtype.itemsize)).astype(float)
            if compressed:
                points = box.mean(0) + points * (box[1] - box[0]) / 65534
        offset = (offset + width * (count if kind == 0xEECDC168 else vertices) + 7) & ~7
    if points is None or ids is None or count % 3 or not np.isfinite(points).all():
        raise ValueError("Incomplete skin")
    if weights is None:
        raise ValueError("Unweighted skin")
    points = skin_points(points, weights, skeleton(skin), pose)
    faces = (points[:, [0, 2, 1]] * 12)[ids].reshape(-1, 9)
    return np.column_stack((faces, np.zeros((len(faces), 2))))


def widget_shape(raw):
    """Retain geometry only. Never send SVG markup, scripts or references to the UI."""
    if len(raw) > 16384 or b"<!DOCTYPE" in raw.upper():
        raise ValueError("Invalid HUD icon")
    svg = ET.fromstring(raw)
    box = svg.attrib["viewBox"]
    if not re.fullmatch(r"(?:[0-9.]+ ){3}[0-9.]+", box):
        raise ValueError("Invalid HUD bounds")
    paths = []
    for node in svg:
        kind = node.tag.rsplit("}", 1)[-1]
        if kind == "polygon":
            points = node.attrib["points"].strip()
            if not re.fullmatch(r"[0-9,. \t\n-]+", points):
                raise ValueError("Invalid polygon")
            paths.append("M" + points + "Z")
        elif kind == "path" and re.fullmatch(r"[MmZzLlHhVvCcSsQqTtAa0-9,.\s+-]+", node.attrib["d"]):
            paths.append(node.attrib["d"])
        else:
            raise ValueError("Unsupported icon")
    if not paths:
        raise ValueError("Missing symbol")
    return box, " ".join(paths)


def crime_icons(pak, root, source, directory):
    channel = source["channel"]
    pattern = re.compile(r"(?i)^data/ui/textures/vector/h_hudscreens/visor/sc/default/"
                         r"crime_widget/pu_status_widget_crime_shield_(\w+)\.svg\t")
    parts = {p.lower().rsplit("_shield_", 1)[-1][:-4]: stats
             for p, stats in pak.entries(channel, pattern)}
    names = ["fill", "outline", "tick_neutral"] + [f"{i}_star" for i in range(1, 6)]
    shapes = []
    for name in names:
        stats = parts[name]
        if stats[2] > 16384:
            raise ValueError("Oversized HUD icon")
        shapes.append(widget_shape(pak.extract(channel, stats)))
    if len({box for box, _ in shapes}) != 1 or info(root, channel) != source:
        raise ValueError("HUD icon set mismatch")
    data = dict(viewbox=shapes[0][0], fill=shapes[0][1], outline=shapes[1][1],
                levels=[shape for _, shape in shapes[2:]])
    output = directory / "crimestat.json"
    staged = Path("crimestat.tmp")
    staged.write_text(json.dumps(data), encoding="utf-8")
    os.replace(staged, output)


def render(root, channel):
    folder = app_dir() / "catalogs" / channel
    ref = json.loads((folder / "current.json").read_bytes())["generation"]
    if not re.fullmatch(r"[0-9]+/[0-9a-f]{32}", ref):
        raise ValueError("Unexpected generation")
    source = info(root, channel)
    if ref.split("/")[0] != source["build"]:
        raise ValueError("Rebuild catalogue first")
    target = folder / ref / "pilot.png"
    marker = target.with_suffix(".pose")
    pilot_ready = target.is_file() and marker.is_file() and marker.read_bytes() == str(POSE_VERSION).encode()
    if pilot_ready and (target.parent / "crimestat.json").is_file():
        return
    os.environ["SC_ROOT"] = str(root)
    sys.path.insert(0, str(SRC))
    import pak
    pak.root = root
    cwd = Path.cwd()
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        try:
            os.chdir(temp)
            pak.index(channel)
            try:
                crime_icons(pak, root, source, target.parent)
            except (OSError, KeyError, ValueError, AssertionError, ET.ParseError) as error:
                print(channel, "CrimeStat icons unavailable:", type(error).__name__, file=sys.stderr)
            if pilot_ready:
                return
            entries = {p.lower().rsplit("/", 1)[-1]: stat for p, stat in
                       pak.entries(channel, re.compile(r"(?i)odyssey_undersuit.*\.skinm?\t"))}
            skins = {name: pak.extract(channel, entries[name[:-1]]) for name in PARTS}
            pose = relaxed_pose(skins[PARTS[0]])
            mesh = np.vstack([triangles(pak.extract(channel, entries[name]), skins[name], pose)
                              for name in PARTS])
            image = Path(temp) / "pilot.png"
            subprocess.run(["node", str(SRC / "render.cjs"), "920", "top", "2", str(image), "-"],
                           input=mesh.astype("<f4").tobytes(), check=True)
            if info(root, channel) != source:
                raise ValueError("Installation changed during extraction")
            os.replace(image, target)
            marker.write_bytes(str(POSE_VERSION).encode())
            print(channel, "pilot reference ready")
        finally:
            os.chdir(cwd)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--root")
    parser.add_argument("--channel", choices=("all", "LIVE", "PTU"), default="all")
    args = parser.parse_args()
    for channel, root in installations(discover(args.root)).items():
        if args.channel in ("all", channel):
            try:
                render(root, channel)
            except (OSError, KeyError, ValueError, StopIteration, IndexError, struct.error,
                    subprocess.CalledProcessError) as err:
                print(channel, "pilot reference unavailable:", type(err).__name__, file=sys.stderr)
