"""Assemble visible stock geometry and project the ship catalogue, retaining diagnostics."""

import csv
import json
import os
import re
import struct as st
import subprocess
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor
from functools import cache, lru_cache
from pathlib import Path

import numpy as np
from base import comps, csvout, js, key, label, out, save
from db import ch, ids, paths, types
from pak import entries, extract, sha
from soc import cry


def member(p):
    return "data/" + p.replace("\\", "/").lower().removeprefix("data/")


files = {
    p.lower(): s
    for p, s in entries(ch, re.compile(
        r"(?i)\.(?:cga|cgf|cgam|cgfm|mtl)\t"
        r"|^data/scripts/entities/vehicles/implementations/xml/[^\t]+\.xml\t"
        r"|^data/objects/characters/powersuit/[^\t]+\.(?:cdf|chr|skinm?)\t"
    ))
}


def raw(n):
    return extract(ch, files[n])


def chunk(raw, code):
    if raw[:4] != b"#ivo":
        raise ValueError("unsupported file signature")
    n, base = st.unpack_from("<II", raw, 8)
    for typ, v, a in st.iter_unpack("<IIQ", raw[base : base + n * 16]):
        if typ == code:
            return memoryview(raw)[a:]
    raise ValueError("missing chunk")


@cache
def geometry(k):
    geo = next((x for j, x in comps(k, ["SGeometryResourceParams"])), {})
    d = geo.get("Geometry", {}).get("Geometry", {})
    f = d.get("Geometry", {}).get("path")
    mat = d.get("Material", {}).get("path")
    if not f:
        return "", ""
    f = member(f)
    return f, member(mat) if mat else f[:-3] + "mtl"


@cache
def excluded(mat):
    if mat not in files:
        return ()
    try:
        root = cry(raw(mat))
        return tuple(
            i
            for i, x in enumerate(root.findall("./SubMaterials/*"))
            if (x.get("Shader") or "").lower() == "nodraw"
        )
    except (ET.ParseError, ValueError, st.error, IndexError):
        return ()


def nodes(fn):
    c = chunk(raw(fn), 0x70697FDA)
    _, nc, _, i, j, size = st.unpack_from("<6I", c)
    off = 48 + 208 * nc + 16 + 2 * (i + j)
    names = (
        c[off : off + size].tobytes().decode(errors="replace").lower().split("\0")[:nc]
    )
    M = np.tile(np.eye(4, dtype=np.float32), (nc, 1, 1))
    M[:, :3] = np.ndarray((nc, 3, 4), "<f4", buffer=c, offset=64, strides=(208, 16, 4))
    return names, M


# #ivo mesh streams. Stream headers and subset ranges are verified before use.
def decode(fn, names, M, ignore, ground=False):
    g = chunk(raw(fn + "m"), 0xB8757777)
    n, k, ns = st.unpack_from("<3I", g, 8)
    if not n or not k or not ns:
        raise ValueError("empty mesh")
    bb = np.frombuffer(g, "<f4", 6, offset=48).reshape(2, 3).astype(np.float32)
    start = 72 + 48 * ns
    off = next(
        (
            o
            for o in range(start, min(len(g) - 8, start + 65536), 4)
            if st.unpack_from("<I", g, o)[0]
            in (
                0xB3A70D5E,
                0xEECDC168,
                0x91329AE9,
                0x38A581FE,
                0xEE057252,
                0x9D51C5EE,
                0xD9EED421,
                0x677C7B23,
                0x6ECA3708,
                0xB95E9A1B,
                0x9CF3F615,
            )
        ),
        None,
    )
    if off is None:
        raise ValueError("unknown stream format")
    # Subset data starts after the bounding box. Some files have padding before streams.
    seq = [st.unpack_from("<HHIIIII", g, q) for q in range(72, 72 + 48 * ns, 48)]
    if sum(r[3] for r in seq) != k:
        seq = [st.unpack_from("<HHIIIII", g, q) for q in range(off - 48 * ns, off, 48)]
    v = ix = None
    while off + 8 < len(g):
        a, w = st.unpack_from("<II", g, off)
        if not (1 <= w <= 64):
            break
        off += 8
        if a == 0xEECDC168:
            ix = np.frombuffer(g, "<u" + str(w), k, offset=off).astype("i4")
        if a == 0xB3A70D5E:
            v = np.ndarray((n, 3), "<i2", buffer=g, offset=off, strides=(w, 2)).astype(
                np.float32
            )
            extent = bb[1] - bb[0]
            if ground:
                # Small vehicle parts store a minimum one-metre half extent.
                # Scaling them down a second time leaves gaps around the axles.
                extent = np.maximum(extent, 2.0)
            v = bb.mean(0) + v * extent / 65534
        if a == 0x91329AE9:
            v = np.ndarray((n, 3), "<f4", buffer=g, offset=off, strides=(w, 4))
        off = (off + w * (k if a == 0xEECDC168 else n) + 7) & ~7
        if v is not None and ix is not None:
            break
    if v is None or ix is None:
        raise ValueError("vertex or index stream not found")
    data = np.empty((k // 3, 11), dtype="<f4")
    if names is None:
        # Skinned vertices are already in the common bind pose. Subsets do
        # not refer to rigid nodes like those of vehicle hulls.
        if k % 3 or ix.min() < 0 or ix.max() >= n or not np.isfinite(v).all():
            raise ValueError("invalid suit geometry")
        data[:, :9] = v[ix].reshape(-1, 9)
        data[:, 9:] = 0
        return data
    outidx = 0
    base = 0
    for mat, node, first, nidx, fv, _, num in seq:
        if not nidx:
            continue
        if node >= len(names) or first + nidx > k or nidx % 3:
            raise ValueError("invalid subset")
        t = ix[first : first + nidx]
        lo, hi = int(t.min()), int(t.max())
        if base + lo < fv or base + hi >= fv + num:
            base = fv - lo
        if base + hi >= min(n, fv + num):
            raise ValueError("invalid index")
        if mat in ignore or re.search("(_dmg|destroyed|debris|damaged)", names[node]):
            continue
        points = v[t + base] @ M[node, :3, :3].T + M[node, :3, 3]
        end = outidx + nidx // 3
        data[outidx:end, :9] = points.reshape(-1, 9)
        data[outidx:end, 9] = (
            4 if re.search("glass|canopy_exterior", names[node]) else 0
        )
        data[outidx:end, 10] = mat
        outidx = end
    if outidx == 0 or not np.isfinite(data[:outidx]).all():
        raise ValueError("empty or non-finite vertex data")
    return data[:outidx]


@lru_cache(maxsize=12)
def load_mesh(fn, ignore, ground=False):
    err = []
    for level in (1, 2, 0, 3, 4, 5):
        name = fn if not level else fn[:-4] + "_lod" + str(level) + fn[-4:]
        if name not in files or name + "m" not in files:
            continue
        try:
            names, M = nodes(name)
            # Static suit accessories may have subset 0 but no node table.
            # Their transform comes from the joint on the suit itself.
            if not names and "/powersuit/" in name and name.endswith(".cgf"):
                names, M = ["root"], np.eye(4, dtype=np.float32)[None, :, :]
            triangles = decode(name, names, M, ignore, ground)
            if level and fn in files:
                full_names, full_M = nodes(fn)
                return name, dict(zip(full_names, full_M)), triangles
            return name, dict(zip(names, M)), triangles
        except (ValueError, st.error, IndexError, OverflowError) as e:
            err.append(str(e))
    raise ValueError(", ".join(sorted(set(err))) or "no mesh pair")


index = {k.lower(): k for k in types["EntityClassDefinition"]}


@cache
def loadout(k):
    return next(
        (
            x.get("loadout", {}).get("entries", [])
            for _, x in comps(k, ["SEntityComponentDefaultLoadoutParams"])
        ),
        [],
    )


@cache
def attachment_nodes(record):
    # A logical item port may reference a differently named bone on the turret.
    mapping = {}
    for _, component in comps(record, ["SItemPortContainerComponentParams"]):
        for port in component["Ports"]:
            attachment = port.get("AttachmentImplementation") or {}
            helper = (attachment.get("Helper") or {}).get("Helper") or {}
            bone = helper.get("Name")
            if bone and port.get("Name"):
                mapping[port["Name"].lower()] = bone.lower()
    return mapping


def mounts(k, depth=0, explicit=None, *, suit=False):
    if depth > 2:
        return ()
    result = []
    for e in explicit or loadout(k):
        port = (e.get("itemPortName") or "").lower()
        if not port or re.search(
            "seat|engineering|screen|relay|gun_rack|mattress|ammo_slot|weaponrack|stored_pod|access|controller|locker|_interior|_light_",
            port,
        ):
            continue
        if not depth and not (suit and re.search("shield|backpack", port)) and not re.search(
            "wing|engine|thruster|mav|nacelle|weapon|turret|gun|pod|tail|fin|antenna|array|cargo|module|propulsion|spindle|plating|fairing|nose|fuselage|bumper|stabilizer|grip|canopy|intake|sponson|vtol|extender|mining|pylon|arm_|hull|body|bay|radar_dish|spoiler|rotor|blade|outrigger|tank_ext|landing_leg",
            port,
        ):
            continue
        ref = e.get("entityClassReference") or (
            "EntityClassDefinition." + (e.get("entityClassName") or "")
        )
        ref = index.get(ref.lower())
        if not ref:
            continue
        f, m = geometry(ref)
        if f and f.endswith(("cga", "cgf")):
            child = mounts(ref, depth + 1, (e.get("loadout") or {}).get("entries"))
            result.append(
                (port, attachment_nodes(k).get(port, ""), f, excluded(m), child)
            )
    return tuple(sorted(result))


@cache
def running_gear(xml):
    # Wheels are vehicle subparts, not default loadout items. Each wheel
    # asset also contains its linked suspension; attach the assembly once.
    entry = files.get(member(xml))
    if not entry:
        return ()
    result = []
    for part in cry(extract(ch, entry)).iter("Part"):
        if part.get("class") != "SubPartWheel":
            continue
        sub = part.find("SubPart")
        if sub is None or not sub.get("filename") or not part.get("name"):
            continue
        pivot = sub.get("geometryname", "").lower()
        if not pivot or pivot.endswith("_hidden"):
            continue
        result.append((part.get("name").lower(), member(sub.get("filename")), pivot))
    return tuple(result)


def suit_joints(skin):
    # A skin's absolute bind pose is in model space. The quaternion is XYZW.
    data = chunk(raw(skin), 0xC2011111)
    count = st.unpack_from("<I", data)[0]
    end = 4 + 68 * count
    if not 0 < count <= 8192 or end >= len(data):
        raise ValueError("invalid suit skeleton")
    names = data[end:].tobytes().split(b"\0", count)
    result = {}
    for i, raw_name in enumerate(names[:count]):
        name = raw_name.decode("ascii").lower()
        x, y, z, w, a, b, c = st.unpack_from("<7f", data, 4 + i * 68 + 40)
        matrix = np.array([
            [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w), a],
            [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w), b],
            [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y), c],
            [0, 0, 0, 1],
        ], dtype=np.float32)
        if name and np.isfinite(matrix).all():
            result[name] = matrix
    return result


@lru_cache(maxsize=4)
def suit_mesh(fn):
    if fn not in files:
        raise ValueError("missing suit definition")
    pieces, anchors, used = [], {}, []
    definition = cry(raw(fn))
    rig = definition.find("Model")
    skeleton = member(rig.get("File", "")) if rig is not None else ""
    if skeleton in files:
        anchors.update(suit_joints(skeleton))
    for part in definition.iter("Attachment"):
        if part.get("Type") != "CA_SKIN" or not part.get("Binding"):
            continue
        skin = member(part.get("Binding"))
        if skin not in files or skin + "m" not in files:
            raise ValueError("missing suit mesh: " + skin)
        if skeleton not in files:
            anchors.update(suit_joints(skin))
        piece = decode(skin, None, None, (), True)
        pieces.append(piece)
        used.append((part.get("AName"), skin, len(piece)))
    if not pieces:
        raise ValueError("no suit geometry")
    return pieces, anchors, used


def assemble(job):
    fn, ignore, parts, wheels = job
    suit = fn.endswith(".cdf")
    ground = wheels is not None or suit
    missing = []
    if suit:
        meshes, anchors, parts_used = suit_mesh(fn)
        pieces, used = list(meshes), list(parts_used)
    else:
        name, anchors, hull = load_mesh(fn, ignore, ground)
        used = [("hull", name, len(hull))]
        pieces = [hull]

    def attach(attachments, hardpoints, H):
        for port, bone, file, ignored, sub in attachments:
            node = next(
                (
                    x
                    for x in (
                        bone,
                        port,
                        "hardpoint_" + port,
                        "hardpoint_" + port.rstrip("1"),
                        port.removeprefix("hardpoint_"),
                    )
                    if x and x in hardpoints
                ),
                None,
            )
            if node is None:
                missing.append([port, file, "anchor"])
                continue
            try:
                n, children, a = load_mesh(file, ignored, ground)
            except (ValueError, st.error, IndexError, OverflowError) as error:
                missing.append([port, file, str(error)])
                continue
            matrix = H @ hardpoints[node]
            q = a.copy()
            q[:, :9] = (
                a[:, :9].reshape(-1, 3) @ matrix[:3, :3].T + matrix[:3, 3]
            ).reshape(-1, 9)
            pieces.append(q)
            used.append((port, n, len(a)))
            attach(sub, children, matrix)

    for port, file, pivot in wheels or ():
        try:
            n, children, wheel = load_mesh(file, (), True)
            # Align the tire's pivot, which need not be the asset origin.
            matrix = anchors[port] @ np.linalg.inv(children[pivot])
            q = wheel.copy()
            q[:, :9] = (
                q[:, :9].reshape(-1, 3) @ matrix[:3, :3].T + matrix[:3, 3]
            ).reshape(-1, 9)
            pieces.append(q)
            used.append((port, n, len(q)))
        except (KeyError, ValueError, st.error, IndexError, OverflowError, np.linalg.LinAlgError) as error:
            missing.append([port, file, str(error)])

    attach(parts, anchors, np.eye(4, dtype=np.float32))
    tri = np.vstack(pieces)
    verts = tri[:, :9].reshape(-1, 3)
    if suit:
        # Show upright exoskeletons from the front with a slight turn.
        yaw, tilt = np.radians([16, 8])
        cx, sx = np.cos(yaw), np.sin(yaw)
        ct, stn = np.cos(tilt), np.sin(tilt)
        camera = np.array([[cx, -sx, 0], [-sx*stn, -cx*stn, ct],
                           [sx*ct, cx*ct, stn]], dtype=np.float32)
        verts = verts @ camera.T
    dim = np.ptp(verts, axis=0)
    if not np.isfinite(dim).all() or min(dim[:2]) <= 0:
        raise ValueError("invalid bounds")
    # Normalize only the display scale, keeping relative positions and proportions.
    tri[:, :9] = (
        (verts - (verts.min(0) + verts.max(0)) / 2) * (24 / max(dim[:2]))
    ).reshape(-1, 9)
    return tri, dict(
        parts=used, skipped=missing, bounds=dim.tolist(), triangles=len(tri)
    )


visuals = Path("visuals")


def render(task):
    sig, job = task
    path = visuals / (sig + ".png")
    meta = path.with_suffix(".json")
    try:
        tri, dt = assemble(job)
    except (ValueError, st.error, IndexError, OverflowError, ET.ParseError) as e:
        return sig, {"error": str(e)}
    subprocess.run(
        [
            "node",
            str(Path(__file__).with_name("render.cjs")),
            "480",
            "top",
            "2",
            str(path),
            "-",
        ],
        input=tri.tobytes(),
        stdout=subprocess.DEVNULL,
        check=True,
    )
    dt.update(image=path.as_posix(), sha256=sha(path.read_bytes()))
    meta.write_text(js(dt), encoding="utf8")
    return sig, dt


def main():
    visuals.mkdir(exist_ok=True)
    ships = json.loads((out / "vehicules.json").read_text(encoding="utf8"))
    # Power suits are actors with an item classification, not vehicle XMLs.
    with (out / "fiches.csv").open(encoding="utf-8-sig", newline="") as fp:
        suits = {r["Entité"] for r in csv.DictReader(fp, delimiter=";")
                 if r["Sous-type"] == "Vehicle_PowerSuit"}
    for record in sorted(suits):
        ships.setdefault(record, (None, None))
    jobs = {}
    results = []
    stats = {}
    for k, (field, xml) in ships.items():
        suit = k in suits
        if not suit and not any(group in paths[k] for group in ("/spaceships/", "/groundvehicles/")):
            continue
        fn, mat = geometry(k)
        wheels = running_gear(xml) if "/groundvehicles/" in paths[k] else None
        job = (fn, excluded(mat), mounts(k, suit=suit), wheels)
        sig = sha(js(job[:3] if wheels is None else job).encode())[:24]
        name = label(k).strip().removesuffix("\\n").strip() if wheels is not None else label(k)
        if suit:
            name = re.sub(r"<EM\d+>.*?</EM\d+>", "", name).strip()
        results.append([k, ids[k], name, key(k), xml or fn, fn, sig])
        if not fn:
            stats[sig] = {"error": "no hull geometry"}
        else:
            jobs[sig] = job
    print("Ship records", len(results), "assemblies", len(jobs), flush=True)
    with ThreadPoolExecutor(max_workers=int(os.environ.get("SC_WORKERS", 3))) as pool:
        for i, (sig, details) in enumerate(pool.map(render, jobs.items())):
            stats[sig] = details
            if "error" in details:
                print("Missing", jobs[sig][0], details["error"], flush=True)
            if (i + 1) % 25 == 0:
                print("Rendered", i + 1, "/", len(jobs), flush=True)
    by_hash = {}
    for detail in stats.values():
        if detail.get("image"):
            detail["image"] = by_hash.setdefault(detail["sha256"], detail["image"])
    for r in results:
        dt = stats[r[-1]]
        r.extend(
            [
                dt.get("image"),
                dt.get("sha256"),
                dt.get("triangles", 0),
                len(dt.get("skipped", [])),
                dt.get("error", ""),
            ]
        )
    csvout(
        "ships.csv",
        "Record|GUID|Name|Class|XML|Geometry|Signature|Image|SHA256|Triangles|Unresolved attachments|Issue",
        results,
    )
    save("visuals.json", stats)
    print("With image:", sum(bool(r[7]) for r in results), "/", len(results))


if __name__ == "__main__":
    main()
