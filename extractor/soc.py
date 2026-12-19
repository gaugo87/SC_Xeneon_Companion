"""Read CryXmlB and identify terrain providers with an explicit star map relationship."""

import io
import json
import re
import struct as st
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

from db import ch, get, offs, types
from pak import entries, extract, sha


def cry(data):
    if not data.startswith(b"CryXmlB"):
        return ET.fromstring(data)
    _, no, nn, ao, na, co, nc, so, ns = st.unpack_from("<9I", data, 8)

    def z(a):
        return data[so + a : data.index(b"\0", so + a)].decode(errors="replace")

    def node(i):
        k, v, n, m, parent, a, c, _ = st.unpack_from("<IIHHIIII", data, no + i * 28)
        e = ET.Element(
            z(k),
            {
                z(key): z(val)
                for key, val in st.iter_unpack(
                    "<II", data[ao + a * 8 : ao + (a + n) * 8]
                )
            },
        )
        if m:
            e.extend(
                [node(j) for j in st.unpack_from("<" + str(m) + "I", data, co + 4 * c)]
            )
        return e

    return node(0)


def soc(p, stats):
    buffer = extract(ch, stats)
    z = zipfile.ZipFile(io.BytesIO(buffer))

    def sub(m):
        m.orig_filename = m.filename.replace("/", chr(92))
        return z.read(m)

    pv = next((m for m in z.infolist() if m.filename.endswith("/pivot.entxml")), None)
    if not pv:
        return
    e = cry(sub(pv))
    hp = e.find(".//HarvestableProviderComponent")
    if hp is None:
        return
    gn = next(
        (
            m
            for m in z.infolist()
            if m.filename.endswith("/metadata/entitycomponentgotopoint.xml")
        ),
        None,
    )
    go = [x.attrib for x in cry(sub(gn)).iter("Entity")] if gn else []
    nm = Path(p).stem
    k = next(
        (
            k
            for k in types["StarMapObject"]
            if k.lower() == "starmapobject." + nm.lower()
        ),
        None,
    )
    children = []
    if k:
        for m in z.infolist():
            if not m.filename.endswith("/entitycomponentobjectmetadata.xml"):
                continue
            for x in cry(sub(m)).iter():
                for a, v in x.attrib.items():
                    if (
                        a.lower() == "starmaprecordguid"
                        and v in offs
                        and get(offs[v]).get("parent") == k
                    ):
                        children.append((m.filename, x.attrib, offs[v]))
                        break
            if children:
                break
    info = dict(
        soc=p,
        stats=stats,
        sha256=sha(buffer),
        pivot=pv.filename,
        entity=e.attrib,
        provider=hp.attrib,
        goFile=gn.filename if gn else None,
        go=go[:5],
        star=k,
        child=children[:1],
    )

    return info


if __name__ == "__main__":
    result = []
    for p, s in entries(
        ch,
        re.compile(
            r"(?i)^data/objectcontainers/pu/system/(stanton|pyro|nyx)/[^/]+\.socpak\t"
        ),
    ):
        x = soc(p, s)
        if x:
            result.append(x)
    Path(ch + ".soc").write_text(
        json.dumps(result, ensure_ascii=False, indent=1), encoding="utf8"
    )
