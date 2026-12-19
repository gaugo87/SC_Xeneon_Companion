"""Read individual Star Citizen P4K members, including ZIP64 offsets and CRC32C."""

import hashlib
import json
import os
import re
import struct as st
import zipfile
import zlib
from pathlib import Path

import zstandard as zs

root = Path(os.environ["SC_ROOT"])
from ast import literal_eval
from functools import cache
from importlib.metadata import distribution


@cache
def archive_key():
    # Read the public format constant from the installed reader without importing its UI dependencies.
    src = (
        distribution("scdatatools")
        .locate_file("scdatatools/p4k.py")
        .read_text(encoding="utf8")
    )
    return literal_eval(re.search(r"(?m)^DEFAULT_P4K_KEY = (.+)$", src)[1])


def index(ch):
    with (root / ch / "Data.p4k").open("rb") as f:
        e = zipfile._EndRecData(f)
        if not e:
            raise ValueError("Invalid archive header")
        f.seek(e[6])
        buf = f.read(e[5])
        o = 0
        with open(ch + ".idx", "w", encoding="utf8") as w:
            for _ in range(e[4]):
                sig, _, _, fl, m, _, _, crc, cs, n, l, x, y, _, _, _, pos = (
                    st.unpack_from("<4s6H3I5H2I", buf, o)
                )
                assert sig == b"PK\x01\x02", (o, sig)
                o += 46
                p = buf[o : o + l].decode(errors="replace").replace("\\", "/")
                ex = buf[o + l : o + l + x]
                if 0xFFFFFFFF in (cs, n, pos):
                    it = iter(st.unpack_from("<QQQ", ex, 4))
                    n, cs, pos = [
                        next(it) if k == 0xFFFFFFFF else k for k in (n, cs, pos)
                    ]

                w.write(f"{p}\t{pos} {cs} {n} {m} {crc}\n")
                o += l + x + y


def entries(ch, pat):
    with open(ch + ".idx", encoding="utf8") as f:
        for line in f:
            if pat.search(line):
                p, stats = line.rstrip().rsplit("\t", 1)
                yield p, tuple(map(int, stats.split()))


def extract(ch, stats):
    pos, cs, n, m, crc = stats
    with (root / ch / "Data.p4k").open("rb") as f:
        f.seek(pos)
        head = f.read(30)
        l, x = st.unpack_from("<2H", head, 26)
        f.seek(l + x, 1)
        b = f.read(cs)
    if m == 100 and not b.startswith(bytes.fromhex("28b52ffd")):
        from Crypto.Cipher import AES

        k = archive_key()
        b = AES.new(k, AES.MODE_CBC, bytes(16)).decrypt(b)
    if m == 100:
        b = zs.ZstdDecompressor().decompress(b, max_output_size=n)
    if m == 8:
        b = zlib.decompress(b, -15)
    assert len(b) == n, (len(b), n)
    import google_crc32c

    assert google_crc32c.value(b) == crc, (pos, "CRC32C")
    return b


def sha(b):
    return hashlib.sha256(b).hexdigest()


def prepare(ch):
    index(ch)
    files = {}
    for member, stats in entries(
        ch, re.compile(r"(?i)^data/(game2\.dcb|localization/english/global\.ini)\t")
    ):
        data = extract(ch, stats)
        ext = member.split(".")[-1].lower()
        Path(ch + "." + ext).write_bytes(data)
        files[ext] = {"path": member, "sha256": sha(data), "size": len(data)}
    if set(files) != {"dcb", "ini"}:
        raise ValueError("DataCore or localization missing")
    Path(ch + ".files").write_text(json.dumps(files), encoding="utf8")


if __name__ == "__main__":
    prepare(os.environ["SC"])
