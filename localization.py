"""Opt-in Star Citizen translation updates. No archive or user.cfg edits."""
import hashlib
import json
import os
import re
import sqlite3
import subprocess
from contextlib import closing
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import quote, urlsplit, urlunsplit
from http.client import HTTPException

import build

LIMIT = 128 * 1024 * 1024


class Problem(Exception):
    pass


def raw_url(source):
    """Normalize a web URL. The INI payload, not the filename, decides validity."""
    if len(source) > 4096 or re.search(r"[\x00-\x1f\x7f\\]", source):
        raise Problem("invalid")
    try:
        url = urlsplit(source)
        if (url.scheme not in ("https", "http") or not url.hostname or
                url.username is not None or any(c.isspace() for c in url.netloc)):
            raise Problem("invalid")
        host = url.hostname.encode("idna").decode("ascii")
        if ":" in host:
            host = "[" + host + "]"
        if url.port is not None:
            host += ":" + str(url.port)
    except ValueError as error:
        raise Problem("invalid") from error
    path = quote(url.path or "/", safe="/%:@!$&'()*+,;=-._~")
    # Keep supporting file previews saved by earlier releases.
    if host == "github.com" and re.fullmatch(r"/[^/]+/[^/]+/blob/[^/]+/.+\.ini", path, re.I):
        host = "raw.githubusercontent.com"
        parts = path.split("/")
        del parts[3]
        path = "/".join(parts)
    query = quote(url.query, safe="/%?:@!$&'()*+,;=-._~")
    return urlunsplit((url.scheme, host, path, query, ""))


class WebRedirect(urllib.request.HTTPRedirectHandler):
    max_redirections = 5

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        dest = raw_url(newurl)
        if req.type == "https" and urlsplit(dest).scheme != "https":
            raise Problem("invalid")
        return super().redirect_request(req, fp, code, msg, headers, dest)


def download(url, tag):
    headers = {"User-Agent": "SC-Xeneon-Companion", "Accept-Encoding": "identity"}
    if tag and re.fullmatch(r'(?:W/)?"[a-zA-Z0-9.:-]{1,128}"', tag):
        headers["If-None-Match"] = tag
    client = urllib.request.build_opener(WebRedirect())
    try:
        with client.open(urllib.request.Request(url, headers=headers), timeout=15) as result:
            size = int(result.headers.get("Content-Length", "-1"))
            if result.status != 200 or size > LIMIT:
                raise Problem("invalid")
            data = result.read(LIMIT + 1)
            if size >= 0 and size != len(data):
                raise Problem("offline")
            return data, result.headers.get("ETag")
    except urllib.error.HTTPError as error:
        if error.code == 304 and "If-None-Match" in headers:
            return None, tag
        raise Problem("offline") from error
    except (OSError, ValueError, HTTPException) as error:
        raise Problem("offline") from error


def validate(data):
    if not data or len(data) > LIMIT:
        raise Problem("invalid")
    try:
        text = data.decode("utf-16" if data[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8-sig")
    except UnicodeError as error:
        raise Problem("invalid") from error
    if "\0" in text or text.lstrip().startswith("<"):
        raise Problem("invalid")
    # Reject web/error pages, LFS pointers, binary data and tiny fragments.
    entries = set()
    for line in text.splitlines():
        if re.match(r"^[A-Za-z0-9_.-]+(?:,\d+)?=.+", line):
            entries.add(line.partition("=")[0])
            if len(entries) >= 100:
                return
    raise Problem("invalid")


def destination(root, channel):
    base = (root / channel).resolve()
    cfg = base / "user.cfg"
    lang = "english"
    if cfg.is_file() and cfg.resolve().is_relative_to(base):
        matches = re.findall(
            r"""(?im)^\s*g_language\s*=\s*['"]?([a-z0-9_-]{1,48})['"]?[ \t]*(?:(?:;|#|//|--).*)?$""",
            cfg.read_text(encoding="utf-8-sig", errors="replace"),
        )
        if matches:
            lang = matches[-1].lower()
    target = base / "Data" / "Localization" / lang / "global.ini"
    if target.resolve() != target or not target.resolve().is_relative_to(base):
        raise Problem("unsafe")
    return target


def game_open():
    tool = Path(os.environ["SystemRoot"]) / "System32" / "tasklist.exe"
    result = subprocess.run([tool, "/FI", "IMAGENAME eq StarCitizen.exe", "/FO", "CSV", "/NH"],
                            capture_output=True, timeout=8, creationflags=subprocess.CREATE_NO_WINDOW)
    return result.returncode != 0 or not result.stdout or b"starcitizen.exe" in result.stdout.lower()


def atomic(path, data, guard=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as handle:
        temp = Path(handle.name)
        try:
            handle.write(data)
            handle.flush()
            os.fsync(handle.fileno())
        except BaseException:
            handle.close()
            temp.unlink(missing_ok=True)
            raise
    try:
        if guard:
            guard()
        os.replace(temp, path)
    finally:
        temp.unlink(missing_ok=True)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read_file(path):
    if path.stat().st_size > LIMIT:
        raise Problem("invalid")
    return path.read_bytes()


def sync(root, channel, version, folder, item, target, restore=False):
    old = read_file(target) if target.exists() else None
    tag = None
    if restore:
        data = read_file(folder / "original.ini")
    else:
        known = old is not None and digest(old) == item.get("hash")
        data, tag = download(raw_url(item["source"]), item.get("tag") if known else None)
    if data is not None and not restore:
        validate(data)
    if data is not None and data != old:
        def guard():
            if game_open():
                raise Problem("game")
            if (build.info(root, channel)["build"] != version or
                    destination(root, channel) != target or
                    (read_file(target) if target.exists() else None) != old):
                raise Problem("changed")

        guard()
        if old is not None:
            if not (folder / "original.ini").exists():
                atomic(folder / "original.ini", old)
            atomic(folder / "previous.ini", old)
        atomic(target, data, guard)
        item["result"] = "restored" if restore else "updated"
    else:
        item["result"] = "current"
    if data is not None:
        item.update(hash=digest(data), tag=tag)


def brief_catalog(channel, version):
    active = build.active(build.app_dir() / "catalogs" / channel)
    if not active or active.parent.name != version or not (active / "catalog.sqlite").is_file():
        raise Problem("catalog")
    return active / "catalog.sqlite"


def objective_catalog(db):
    """Index objective strings and their contract templates in the current catalogue."""
    def references(node):
        if isinstance(node, dict):
            if node.get("_") == "ObjectiveDisplayInfo":
                for field in ("shortDescription", "longDescription"):
                    key = node.get(field)
                    if isinstance(key, str) and key.startswith("@"):
                        yield key[1:].lower()
            for value in node.values():
                yield from references(value)
        elif isinstance(node, list):
            for value in node:
                yield from references(value)

    scopes = {}
    for family, body in db.execute(
            "SELECT record, body FROM raw_records WHERE domain='contracts' "
            "AND record GLOB 'ContractTemplate.*' AND json_valid(body)"):
        keys = set(references(json.loads(body).get("data", {}).get("objectiveTokens", [])))
        keys.difference_update(("loc_empty", "loc_uninitialized"))
        if keys:
            scopes[family] = sorted(keys)
    families = dict(db.execute("SELECT id, template FROM contracts WHERE template IS NOT NULL"))
    referenced = {key for keys in scopes.values() for key in keys}
    # Mission scripts can also select HUD strings outside ObjectiveDisplayInfo.
    label = re.compile(r"objective|(?:^|_)(?:sub)?obj(?:\d|_|$)|_(?:short|long|hud)(?:\d|_|$)")
    sources = {}
    for key, value in db.execute("SELECT key,value FROM localizations WHERE length(value) BETWEEN 1 AND 1024"):
        name = re.sub(r",(?:\d+|p)$", "", key.lower().lstrip("@"))
        if name in referenced or label.search(name):
            sources[key.lower().lstrip("@")] = value
    return sources, families, scopes


def read_briefs(data, catalog):
    """Keep companion descriptions and objective pairs from this build only."""
    if not data or len(data) > LIMIT:
        raise Problem("invalid")
    try:
        text = data.decode("utf-16" if data[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8-sig")
    except UnicodeError as error:
        raise Problem("invalid") from error
    if "\0" in text or text.lstrip().startswith("<"):
        raise Problem("invalid")
    with closing(sqlite3.connect(catalog.as_uri() + "?mode=ro", uri=True)) as db:
        keys = {key.lower().lstrip("@") for (key,) in db.execute(
            "SELECT DISTINCT description_key FROM mission_briefs WHERE description_key IS NOT NULL")}
        # Some contracts choose a paired title/description from a contractor pool.
        generators = tuple(name.split(".", 1)[1] + "_" for (name,) in db.execute(
            "SELECT DISTINCT generator FROM mission_briefs WHERE generator GLOB 'ContractGenerator.*' "
            "AND description LIKE '~mission(Contractor|%'"))
        if generators:
            keys.update(key.lower() for (key,) in db.execute(
                "SELECT d.key FROM localizations d WHERE d.key GLOB '*_Desc_*' AND EXISTS ("
                "SELECT 1 FROM localizations t WHERE t.key=replace(d.key,'_Desc_','_Title_'))")
                if key.startswith(generators))
        sources, families, scopes = objective_catalog(db)
    wanted = keys | sources.keys()
    variants = {}
    for key in sources:
        base = re.sub(r",(?:\d+|p)$", "", key)
        if base != key:
            variants[base] = key if base not in variants else None
    result, ambiguous = {}, set()
    for line in text.splitlines():
        key, sep, value = line.partition("=")
        key = key.strip().lower().lstrip("@")
        if not sep or not key or key.startswith((";", "#", "//", "--")):
            continue
        if key not in wanted:
            base = re.sub(r",(?:\d+|p)$", "", key)
            key = base if base in wanted else variants.get(base)
        if not key:
            continue
        value = value.strip()
        if (not value or value.startswith("@") or len(value) > 160000
                or re.fullmatch(r"~mission\(Contractor\|[^)]*\)", value, re.I)):
            continue
        if key in result and result[key] != value:
            ambiguous.add(key)
        result[key] = value
    for key in ambiguous:
        result.pop(key, None)
    briefs = {key: value for key, value in result.items() if key in keys}
    pairs = [(key, sources[key], value) for key, value in result.items()
             if key in sources and len(value) <= 2048]
    if not briefs and not pairs:
        raise Problem("no_briefs")
    return briefs, dict(pairs=pairs, families=families, scopes=scopes)


def companion_briefs(request, channel, version):
    """Independent, build-scoped cache. This path never resolves a game INI destination."""
    action = request["action"]
    path = build.app_dir() / "briefs" / channel / version / "texts.sqlite"
    item = {}
    if path.is_file():
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            row = db.execute("SELECT data FROM settings WHERE id=1").fetchone()
            if row:
                item = json.loads(row[0])
    now = int(time.time())
    texts = objectives = None
    if action == "read":
        pass
    elif action in ("enable", "disable", "stop"):
        if not item.get("count"):
            raise Problem("no_briefs")
        if action == "stop":
            item["auto"] = False
        else:
            item["enabled"] = action == "enable"
        item.update(result="")
    elif action in ("apply", "import", "poll"):
        if action == "poll" and (not item.get("enabled") or not item.get("auto") or
                                 not item.get("source") or 0 <= now - item.get("checked", 0) < 3600):
            return {}
        catalog = brief_catalog(channel, version)
        try:
            if action == "import":
                file = Path(os.environ["SCFC_BRIEF_FILE"])
                if file.suffix.lower() != ".ini" or not file.is_file():
                    raise Problem("invalid")
                data, tag, source, filename = read_file(file), None, "", file.name
            else:
                source = item["source"] if action == "poll" else request["source"].strip()
                filename = ""
                known = item.get("source") == source and item.get("objective_index")
                data, tag = download(raw_url(source), item.get("tag") if known else None)
            if data is not None:
                texts, objectives = read_briefs(data, catalog)
                if brief_catalog(channel, version) != catalog:
                    raise Problem("changed")
                item = dict(source=source, filename=filename, tag=tag, objective_index=1,
                            count=len(texts) + len(objectives["pairs"]), result="updated")
            else:
                item["result"] = "current"
            item["enabled"] = True
            if action != "poll":
                item["auto"] = bool(source) and request.get("auto") is True
        except (Problem, OSError) as error:
            if action != "poll":
                raise
            item["result"] = str(error) if isinstance(error, Problem) else "access"
        item["checked"] = now
    else:
        raise Problem("invalid")
    if action != "read":
        path.parent.mkdir(parents=True, exist_ok=True)
        # One transaction publishes the settings and all texts together.
        with closing(sqlite3.connect(path)) as db, db:
            db.execute("BEGIN IMMEDIATE")
            db.execute("CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY, data TEXT NOT NULL)")
            db.execute("CREATE TABLE IF NOT EXISTS briefs(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            if texts is not None:
                db.execute("DELETE FROM briefs")
                db.executemany("INSERT INTO briefs VALUES (?, ?)", texts.items())
                db.execute("CREATE TABLE IF NOT EXISTS objectives(id INTEGER PRIMARY KEY, data TEXT NOT NULL)")
                db.execute("INSERT OR REPLACE INTO objectives VALUES(1, ?)",
                           (json.dumps(objectives, ensure_ascii=False, separators=(",", ":")),))
            db.execute("INSERT OR REPLACE INTO settings VALUES (1, ?)", (json.dumps(item),))
    return dict(source=item.get("source", ""), filename=item.get("filename", ""),
                enabled=bool(item.get("enabled")), auto=bool(item.get("auto")),
                count=item.get("count", 0), checked=item.get("checked"), result=item.get("result", ""))


def run(request):
    channel = request["channel"]
    version = request["build"]
    if channel not in build.CHANNELS or not re.fullmatch("[0-9]+", version):
        raise Problem("changed")
    if request.get("scope") == "briefs":
        return companion_briefs(request, channel, version)
    if request.get("scope", "game") != "game":
        raise Problem("invalid")
    root = build.installations(build.discover()).get(channel)
    if not root or build.info(root, channel)["build"] != version:
        raise Problem("changed")
    target = destination(root, channel)
    scope = target.parent.name + "-" + digest(str(target).casefold().encode())[:16]
    folder = build.app_dir() / "translations" / channel / version / scope
    cfg = folder / "source.json"
    item = json.loads(cfg.read_text(encoding="utf8")) if cfg.exists() else {}
    # A previous local path must never be treated as a URL.
    if item.pop("kind", None) == "local":
        item.update(auto=False, source="", result="paused")
    action = request["action"]
    if action == "disable":
        item.update(auto=False, result="paused")
    elif action in ("apply", "poll", "restore"):
        if action == "poll":
            if not item.get("auto") or item.get("target") != str(target):
                return {}
            if 0 <= time.time() - item.get("checked", 0) < 3600 and item.get("result") != "game":
                return {}
        if action == "apply":
            source = request["source"].strip()
            if source != item.get("source"):
                item = {}
            item.update(source=source, auto=request.get("auto") is True,
                        target=str(target))
        if action == "restore":
            if item.get("target") != str(target):
                raise Problem("changed")
            item["auto"] = False
        try:
            sync(root, channel, version, folder, item, target, action == "restore")
        except (Problem, OSError, subprocess.SubprocessError) as error:
            reason = str(error) if isinstance(error, Problem) else "access"
            if action != "poll":
                raise Problem(reason) from error
            item["result"] = reason
        item["checked"] = int(time.time())
    elif action != "read":
        raise Problem("invalid")
    if action != "read":
        atomic(cfg, json.dumps(item).encode("utf-8"))
    return dict(source=item.get("source", ""),
                auto=bool(item.get("auto")) and item.get("target") == str(target),
                checked=item.get("checked"), result=item.get("result", ""),
                backup=(folder / "original.ini").is_file() and item.get("target") == str(target),
                language=target.parent.name, exists=target.exists())


if __name__ == "__main__":
    try:
        print(json.dumps(run(json.loads(os.environ["SCFC_TRANSLATION"]))))
    except Problem as ex:
        print(json.dumps({"error": str(ex)}))
    except Exception:
        print(json.dumps({"error": "access"}))
