"""Common extraction utilities. Each stage runs in a fresh process for a single build."""

import csv
import json
import struct as st
from functools import cache
from pathlib import Path

from db import (
    b,
    base,
    ch,
    en,
    ids,
    layout,
    name,
    obj,
    paths,
    pools,
    rec,
    size,
    sn,
    tr,
    walk,
)
from pak import root, sha

out = Path("corpus") / ch
out.mkdir(exist_ok=True, parents=True)
manifest = json.loads((root / ch / "build_manifest.id").read_bytes())["Data"]
build = manifest["RequestedP4ChangeNum"]
files = json.loads(Path(ch + ".files").read_text())
assert files["dcb"]["sha256"] == sha(b)
assert files["ini"]["sha256"] == sha(Path(ch + ".ini").read_bytes())


def js(d):
    return json.dumps(d, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def save(file, d):
    (out / file).write_text(
        json.dumps(d, ensure_ascii=False, indent=1, allow_nan=False), encoding="utf8"
    )


def lines(file, rows):
    with open(out / file, "w", encoding="utf8") as f:
        for row in rows:
            f.write(js(row) + "\n")


def csvout(file, cols, rows):
    with open(out / file, "w", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f, delimiter=";")
        w.writerow(cols.split("|"))
        for r in rows:
            w.writerow([js(x) if type(x) in (dict, list) else x for x in r])


def sub(d, *names):
    return {k: d[k] for k in names if k in d}


def comps(k, keep=None):
    i, j = rec[k]
    pos = base[i] + j * size(i)
    off = next(v[-1] for v in layout(i)[0] if v[0] == "Components")
    count, idx = st.unpack_from("<II", b, pos + off)
    for m in range(count):
        y, z = st.unpack_from("<II", b, pools[272] + (idx + m) * 8)
        if y < len(sn) and (not keep or sn[y] in keep):
            yield m, obj(y, base[y] + size(y) * z, 24)


@cache
def item(k):
    if k not in rec:
        return None
    for j, x in comps(k, ["SAttachableComponentParams"]):
        a = x["AttachDef"]
        return (j, a, tr(a["Localization"]["Name"]))


def label(k):
    r = item(k)
    return r[2] if r else k


def enum(nm):
    pn, n, j = next(x for x in en if name(x[0]) == nm)
    return [name(st.unpack_from("<I", b, pools[0] + 4 * t)[0]) for t in range(j, j + n)]


def record(k, d):
    return dict(record=k, guid=ids[k], path=paths[k], data=d)


def names(d):
    return {
        x: tr(x)
        for p, x in walk(d)
        if type(x) == str and x.startswith("@") and x != tr(x) and len(x) < 110
    }


def key(k):
    return k.split(".", 1)[-1]
