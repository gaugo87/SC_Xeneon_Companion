"""DataCore record layouts, typed values, references and English localization."""

import os
import re
import struct as st
from collections import defaultdict
from functools import cache
from pathlib import Path

ch = os.environ["SC"]
b = Path(ch + ".dcb").read_bytes()
h = st.unpack_from("<30I", b)
fm = {
    1: "?",
    2: "b",
    3: "h",
    4: "i",
    5: "q",
    6: "B",
    7: "H",
    8: "I",
    9: "Q",
    10: "I",
    11: "f",
    12: "d",
    13: "I",
    14: "16s",
    15: "I",
    272: "II",
    528: "II",
    784: "I16s",
    0: "I",
}
fm = {k: st.Struct("<" + v) for k, v in fm.items()}
o = 120


def read(n, fmt):
    global o
    a = o
    o += st.calcsize("<" + fmt) * n
    return list(st.iter_unpack("<" + fmt, b[a:o]))


ss = read(h[4], "IiHHI")
pp = read(h[5], "IHHHH")
en = read(h[6], "IHH")
mp = read(h[7], "II")
rr = read(h[8], "IIII16sHH")
pools = {}
for i, t in enumerate(
    [1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 14, 10, 13, 15, 272, 528, 784, 0]
):
    pools[t] = o
    o += h[9 + i] * fm[t].size
a = pools[1]
for t in [2, 3, 4, 5, 6, 7, 8, 9, 1]:
    pools[t] = a
    a += h[8 + t] * fm[t].size
assert a == pools[11] and set(b[pools[1] : a]) == {0, 1}
V = o
N = o + h[28]
o = N + h[29]


def string(i):
    return b[i : b.index(b"\0", i)].decode(errors="replace")


@cache
def val(i):
    return string(V + i)


def name(i):
    return string(N + i)


sn = [name(s[0]) for s in ss]


@cache
def layout(i):
    _, parent, n, j, _ = ss[i]
    l, off = layout(parent) if parent != -1 else ([], 0)
    l = l.copy()
    for pn, typ, t, c, pad in pp[j : j + n]:
        l.append((name(pn), typ, t, c, off))
        off += 8 if c else size(typ) if t == 16 else fm[t].size
    return l, off


def size(i):
    return layout(i)[1]


base = {}
for n, i in mp:
    base[i] = o
    o += size(i) * n
assert o == len(b), (o, len(b))


def guid(raw):
    s = (raw[7::-1] + raw[:7:-1]).hex()
    return f"{s[:8]}-{s[8:12]}-{s[12:16]}-{s[16:20]}-{s[20:]}"


rec = {}
paths = {}
ids = {}
offs = {}
types = defaultdict(list)
dup = []
for a, f, _, i, raw, j, z in rr:
    assert z == size(i), (sn[i], z, size(i))
    k = name(a)
    if k in rec:
        dup.append(k)
        k += "@" + guid(raw)
    g = guid(raw)
    rec[k] = (i, j)
    paths[k] = val(f)
    ids[k] = g
    offs[g] = k
    types[sn[i]].append(k)


def lookup(pat):
    return [k for k in rec if re.search(pat, k, re.I)]


def get(k, depth=25):
    if k in offs:
        k = offs[k]
    i, j = rec[k]
    return obj(i, base[i] + j * size(i), depth)


def obj(i, pos, depth):
    if depth < 0:
        return {"_": sn[i]}
    d = {"_": sn[i]}
    for a, typ, t, c, off in layout(i)[0]:
        p = pos + off
        if c:
            n, j = st.unpack_from("<II", b, p)
            if n > 1000000:
                raise ValueError((sn[i], a, n, j))
            if t == 16:
                z = size(typ)
                q = base[typ] + j * z
                v = [obj(typ, q + m * z, depth - 1) for m in range(n)]
            else:
                z = fm[t].size
                q = pools[t] + j * z
                v = [single(typ, t, q + m * z, depth) for m in range(n)]
        else:
            v = single(typ, t, p, depth)
        d[a] = v
    return d


def single(typ, t, p, depth):
    if t == 16:
        return obj(typ, p, depth - 1)
    u = fm[t].unpack_from(b, p)
    x = u[0]
    if t in (10, 13, 15):
        return val(x)
    if t == 14:
        return guid(x)
    if t == 784:
        if not any(u[1]):
            return None
        g = guid(u[1])
        return offs.get(g, g)
    if t in (272, 528):
        if x == 0xFFFFFFFF or u[1] == 0xFFFFFFFF:
            return None
        if t == 528:
            return f"weak:{sn[x]}:{u[1]}"
        return obj(x, base[x] + u[1] * size(x), depth - 1)
    return x


loc = {
    k.lower(): v
    for k, v in (
        line.split("=", 1)
        for line in Path(ch + ".ini")
        .read_text(encoding="utf-8-sig", errors="replace")
        .splitlines()
        if "=" in line
    )
}
loc.update(
    {
        k.split(",")[0]: v
        for k, v in loc.items()
        if "," in k and k.split(",")[0] not in loc
    }
)


# The optional per-install language overlay is separate from the verified
# archive strings. Missing keys retain their original fallback.
overlay_file = Path(ch + ".local.ini")
if overlay_file.is_file():
    for line in overlay_file.read_text(encoding="utf-8").splitlines():
        if "=" in line:
            key, value = line.split("=", 1)
            loc[key.lower()] = value


def tr(k):
    return loc.get((k or "").lstrip("@").lower(), k)


def walk(x, p=""):
    yield p, x
    if type(x) == dict:
        for k, v in x.items():
            yield from walk(v, (p + "." if p else "") + k)
    if type(x) == list:
        for j, v in enumerate(x):
            yield from walk(v, p + "[" + str(j) + "]")
