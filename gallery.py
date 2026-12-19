"""Write a local inspection sheet beside the published PNGs. No web server."""

import argparse
import json
import sqlite3
from collections import defaultdict
from contextlib import closing
from html import escape
from pathlib import Path

import build

STYLE = """
*{box-sizing:border-box}
body{margin:0;background:#030914;color:#e3f3ff;font:16px 'Segoe UI',sans-serif}
header{position:sticky;top:0;background:#071528f7;z-index:2;border-bottom:1px solid #32648a;padding:20px 3%;display:flex;align-items:center;gap:22px;flex-wrap:wrap}
h1{font-size:21px;letter-spacing:3px;margin:0;font-weight:500}
b,em,summary{color:#81efff;font-style:normal} small{color:#b6cadd;font-size:14px}
input{margin-left:auto;width:min(34ch,100%);background:#102844;border:1px solid #5084aa;color:white;font:inherit;padding:12px 16px}
input::placeholder{color:#a7c7df}
nav{display:flex;justify-content:space-between;align-items:center;padding:18px 3%;color:#aac9df;gap:20px;flex-wrap:wrap}
main{padding:0 3% 40px;display:grid;grid-template-columns:repeat(auto-fill,minmax(262px,1fr));gap:16px;align-items:start}
article{border:1px solid #203957;background:#071528;overflow:hidden}
article:hover{border-color:#5ac9ef}
img{display:block;width:100%;height:auto}
section{padding:13px 15px}
h2{font-weight:550;font-size:18px;margin:0 0 6px}
details{margin-top:8px}summary{cursor:pointer;font-size:14px}
code{display:block;font:13px Consolas,monospace;overflow-wrap:anywhere;color:#b8cce1;margin-top:8px}
.warn{color:#ffcb83}footer{margin:0 3% 34px}
"""
SCRIPT = """
const cards = [...document.querySelectorAll('article')];
const search = document.querySelector('input');
function filter() {
  const keys = search.value.toLowerCase().trim().split(/\\s+/);
  let count = 0;
  for(const card of cards) {
    const data = card.textContent.toLowerCase();
    card.hidden = !keys.every(key=>data.includes(key));
    if(!card.hidden) count++;
  }
  document.querySelector('output').textContent = count + ' / ' + cards.length;
}
search.addEventListener('input', filter);
filter();
"""


def sheet(folder):
    manifest = json.loads((folder / "manifest.json").read_text(encoding="utf-8"))
    src = manifest["source"]
    grouped = defaultdict(list)
    missing = []
    with closing(
        sqlite3.connect((folder / "catalog.sqlite").as_uri() + "?mode=ro", uri=True)
    ) as db:
        db.row_factory = sqlite3.Row
        for row in db.execute("""SELECT class_name,s.name, s.image, s.skipped, s.issue,v.role FROM ships s LEFT JOIN vehicle_profiles v USING(record)
          ORDER BY length(class_name),class_name"""):
            if row["image"]:
                grouped[row["image"]].append(row)
            else:
                missing.append(row)
    result = [
        f"""<!doctype html><html lang="en"><meta charset="UTF-8">
    <meta name="viewport" content="width=device-width,initial-scale=1">
    <title>SC Xeneon Companion · {escape(src["channel"])} ship catalogue</title>
    <style>{STYLE}</style><header><h1>SC XENEON COMPANION</h1>
    <b>{escape(src["channel"])} / {escape(src["build"])}</b>
    <input type="search" aria-label="Filter ships" placeholder="Search ship, role or class"></header>
    <nav><span>TOP VIEW &nbsp; / &nbsp; <output></output> unique images</span>
    <small>Shared images group multiple records. Amber labels identify skipped attachments.</small></nav><main>"""
    ]
    for path, rows in sorted(grouped.items(), key=lambda x: x[1][0]["class_name"]):
        first = rows[0]
        if Path(path).parent != Path("visuals") or not path.endswith(".png"):
            raise ValueError("Invalid image reference")
        title = first["name"] or ""
        if title.startswith(("@", "<")) or not title:
            title = first["class_name"]
        flag = any(r["skipped"] for r in rows)
        note = '<small class="warn"> · Check parts</small>' if flag else ""
        names = "".join(
            "<code>"
            + escape(r["class_name"])
            + (" · " + str(r["skipped"]) + " skipped" if r["skipped"] else "")
            + "</code>"
            for r in rows
        )
        result.append(f"""<article><a href="{escape(path)}"><img alt="{escape(title)}" width="480" height="451" loading="lazy" src="{escape(path)}"></a>
        <section><h2>{escape(title)}</h2><small>{escape(first["role"] or "Ship")}</small>{note}
        <details><summary>Class records ({len(rows)})</summary>{names}</details></section></article>""")
    result.append(
        f"</main><footer><details><summary>Missing hulls ({len(missing)})</summary>"
    )
    for r in missing:
        result.append(
            "<code>"
            + escape(r["class_name"])
            + " · "
            + escape(r["issue"] or "")
            + "</code>"
        )
    result.append("</details></footer><script>" + SCRIPT + "</script></html>")
    output = folder / "gallery.html"
    output.write_text("\n".join(result), encoding="utf8")
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--channel", choices=(*build.CHANNELS, "all"), default="all")
    args = parser.parse_args()
    for channel in build.CHANNELS:
        if args.channel not in ("all", channel):
            continue
        snapshot = build.active(build.app_dir() / "catalogs" / channel)
        if snapshot:
            print(sheet(snapshot))
