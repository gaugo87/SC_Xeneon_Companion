"""SC Flight Companion — offline catalog builder. No communication with the game."""

import argparse
import contextlib
import hashlib
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

SRC = Path(__file__).resolve().parent / "extractor"
CHANNELS = ("LIVE", "PTU")
SCHEMA = 1


def app_dir():
    base = os.environ.get("LOCALAPPDATA")
    if not base:
        raise RuntimeError("LOCALAPPDATA is not defined")
    return Path(base) / "SC Flight Companion"


def info(root, channel):
    folder = root / channel
    p = folder / "Data.p4k"
    data = json.loads((folder / "build_manifest.id").read_text(encoding="utf-8-sig"))[
        "Data"
    ]
    build = str(data["RequestedP4ChangeNum"])
    if not build.isascii() or not build.isdecimal():
        raise ValueError("Invalid build number")
    stat = p.stat()
    if not stat.st_size:
        raise ValueError("Empty Data.p4k")
    return dict(
        channel=channel,
        build=build,
        version=data.get("Version"),
        branch=data.get("Branch"),
        archive_size=stat.st_size,
        archive_mtime_ns=stat.st_mtime_ns,
        schema=SCHEMA,
    )


def preferences():
    path = app_dir() / "catalog-options.json"
    if path.is_file():
        return json.loads(path.read_text(encoding="utf-8-sig"))
    return {}


def discover(manual=None):
    """Only inspect explicit or standard installation folders. Never scan user documents."""
    location = manual or os.environ.get("SC_ROOT") or preferences().get("root")
    if location:
        p = Path(location).expanduser().resolve()
        is_install = (p / "Data.p4k").is_file() and (p / "build_manifest.id").is_file()
        return [p.parent if p.name.upper() in CHANNELS or is_install else p]
    candidates = []
    if os.name == "nt":
        import ctypes

        mask = ctypes.windll.kernel32.GetLogicalDrives()
        for i in range(26):
            if not (mask & 1 << i):
                continue
            base = Path(chr(65 + i) + ":/")
            if ctypes.windll.kernel32.GetDriveTypeW(str(base)) != 3:
                continue
            for sub in ("", "Games", "Program Files", "Jeux"):
                for path in ("Roberts Space Industries/StarCitizen", "StarCitizen"):
                    candidates.append(base / sub / path)
    return list(dict.fromkeys(p for p in candidates if p.is_dir()))


def additional_installations(roots):
    """Report other builds without binding them to a supported channel."""
    found = set()
    for root in roots:
        try:
            folders = list(root.iterdir())
        except OSError:
            continue
        for folder in folders:
            if folder.name.upper() in CHANNELS:
                continue
            try:
                if not (folder / "Data.p4k").is_file():
                    continue
                build = info(root, folder.name)["build"]
            except (OSError, ValueError, TypeError, KeyError):
                continue
            found.add((folder.name, build))
    return [dict(channel=name, build=build) for name, build in sorted(found)]


def installations(roots):
    result = {}
    for channel in CHANNELS:
        choices = [
            p
            for p in roots
            if (p / channel / "Data.p4k").is_file()
            and (p / channel / "build_manifest.id").is_file()
        ]
        if len(choices) > 1:
            raise RuntimeError(
                "Multiple installations of " + channel + ". Select one with --root."
            )
        if choices:
            result[channel] = choices[0]
    return result


def source_id():
    h = hashlib.sha256()
    for path in [Path(__file__)] + sorted(
        p for p in SRC.iterdir() if p.suffix in (".py", ".cjs", ".sql")
    ):
        h.update(path.name.encode())
        h.update(path.read_bytes())
    return h.hexdigest()


def active(parent):
    pointer = parent / "current.json"
    if not pointer.exists():
        return None
    d = json.loads(pointer.read_text(encoding="utf8"))
    path = (parent / d["generation"]).resolve()
    if not path.is_relative_to(parent.resolve()) or path == parent.resolve():
        raise ValueError("Invalid catalog pointer")
    return path


@contextlib.contextmanager
def locked(parent):
    """Windows releases the byte-range lock even if the build is interrupted."""
    with (parent / "build.lock").open("a+b") as handle:
        if not handle.tell():
            handle.write(b"0")
            handle.flush()
        handle.seek(0)
        if os.name == "nt":
            import msvcrt

            try:
                msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
            except OSError as e:
                raise RuntimeError(
                    "A build for this channel is already in progress"
                ) from e
        else:
            import fcntl

            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield


def validate(folder, identity=None):
    manifest = json.loads((folder / "manifest.json").read_text(encoding="utf8"))
    if identity and manifest["source"] != identity:
        raise ValueError("Build identity changed")
    uri = (folder / "catalog.sqlite").resolve().as_uri() + "?mode=ro"
    with contextlib.closing(sqlite3.connect(uri, uri=True)) as db:
        if db.execute("pragma integrity_check").fetchall() != [("ok",)]:
            raise ValueError("SQLite integrity check failed")
        if db.execute("pragma foreign_key_check").fetchone():
            raise ValueError("Unresolved foreign key")
        actual = json.loads(
            db.execute("select value from metadata where key='identity'").fetchone()[0]
        )
        if actual != manifest["source"]:
            raise ValueError("Database and manifest disagree")
        for table in (
            "records",
            "contracts",
            "recipes",
            "ingredients",
            "mining",
            "items",
            "ships",
            "ranks",
            "blueprint_rewards",
            "locations",
            "mining_locations",
        ):
            found = db.execute("SELECT count(*) FROM " + table).fetchone()[0]
            if not found or found != manifest["counts"].get(table):
                raise ValueError("Missing or inconsistent " + table)
        images = db.execute(
            "select distinct image,image_sha256 from ships where image is not null"
        ).fetchall()
        if not images:
            raise ValueError("No ship images generated")
        for name, digest in images:
            image = (folder / name).resolve()
            if not image.is_relative_to((folder / "visuals").resolve()):
                raise ValueError("Invalid image path")
            blob = image.read_bytes()
            if (
                not blob.startswith(b"\x89PNG\r\n\x1a\n")
                or hashlib.sha256(blob).hexdigest() != digest
            ):
                raise ValueError("Bad PNG: " + name)
        if len(images) != manifest["counts"]["images"]:
            raise ValueError("Missing images")
    return manifest


def publish(parent, folder, build):
    # The active pointer is the only mutable object. Older generations stay readable.
    generation = build + "/" + uuid.uuid4().hex
    target = parent / generation
    target.parent.mkdir(parents=True, exist_ok=True)
    folder.rename(target)
    ptr = parent / "next.json"
    with ptr.open("w", encoding="utf8") as fp:
        json.dump({"generation": generation, "database": "catalog.sqlite"}, fp)
        fp.flush()
        os.fsync(fp.fileno())
    os.replace(ptr, parent / "current.json")
    return target


def localization(root, channel):
    """Use only the loose localization file for this channel and language."""
    if preferences().get("translations") is False:
        return None, None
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
    path = (base / "data" / "Localization" / lang / "global.ini").resolve()
    if path.is_relative_to(base) and path.is_file():
        if path.stat().st_size > 128 * 1024 * 1024:
            raise ValueError("Localization too large")
        return lang, path
    return None, None


def overlay(stage, root, channel):
    _, path = localization(root, channel)
    if not path:
        return
    payload = path.read_bytes()
    try:
        text = payload.decode("utf-16" if payload[:2] in (b"\xff\xfe", b"\xfe\xff") else "utf-8-sig")
    except UnicodeDecodeError:
        text = payload.decode("cp1252", errors="replace")
    # Keep English fallback keys. DataCore can reference either the bare
    # key or the form with a comma and a numeric suffix.
    entries = {}
    for line in text.splitlines():
        key, sep, value = line.partition("=")
        key = key.strip()
        if not sep or not key or key.startswith((";", "#", "//", "--")) or not value.strip():
            continue
        entries[key] = value
        if "," in key:
            entries[key.split(",", 1)[0]] = value
    if not entries:
        raise ValueError("No readable localization entries")
    # The original archive export remains untouched and independently verified.
    output = stage / (channel + ".local.ini")
    with output.open("w", encoding="utf-8", newline="\n") as dest:
        for key, value in entries.items():
            dest.write("\n" + key + "=" + value)


def identity(root, channel):
    lang, path = localization(root, channel)
    source = dict(info(root, channel), extractor=source_id())
    if path:
        source["localization"] = dict(language=lang, sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    return source


def inspect_catalogs(roots):
    result = {}
    for channel in CHANNELS:
        row = result[channel] = {"state": "absent"}
        root = roots.get(channel)
        if not root:
            continue
        try:
            expected = identity(root, channel)
            row.update(build=expected["build"], version=expected["version"],
                       language=expected.get("localization", {}).get("language"), state="missing")
            current = active(app_dir() / "catalogs" / channel)
            if current:
                source = json.loads((current / "manifest.json").read_text(encoding="utf8"))["source"]
                row.update(catalog=source["build"], state="current" if source == expected and
                           (current / "catalog.sqlite").is_file() else "stale")
        except (OSError, ValueError, KeyError, TypeError):
            row["state"] = "stale" if "build" in row else "error"
    return result


def build_one(root, channel, options):
    source = identity(root, channel)
    parent = app_dir() / "catalogs" / channel
    parent.mkdir(parents=True, exist_ok=True)
    label = channel + " " + source["build"]
    with locked(parent):
        current = active(parent)
        if options.verify:
            if current is None:
                raise ValueError("No published catalog")
            validate(current, source)
            print(label, "verified", flush=True)
            return
        if current and not options.force:
            try:
                validate(current, source)
            except (OSError, ValueError, KeyError, TypeError, sqlite3.Error) as e:
                print(label, "needs update:", e, flush=True)
            else:
                print(label, "already up to date", flush=True)
                return
        if not shutil.which("node"):
            raise RuntimeError("Node.js 22+ is required for 3D rendering")
        if not __debug__:
            raise RuntimeError("Python optimization must be disabled")
        started = time.monotonic()
        with tempfile.TemporaryDirectory(prefix=".build-", dir=parent) as tmp:
            stage = Path(tmp)
            env = dict(
                os.environ,
                SC_ROOT=str(root),
                SC=channel,
                SC_WORKERS=str(options.jobs),
                PYTHONUTF8="1",
                PYTHONDONTWRITEBYTECODE="1",
                OPENBLAS_NUM_THREADS="1",
            )
            env.pop("PYTHONPATH", None)
            env.pop("PYTHONOPTIMIZE", None)
            (stage / "identity.json").write_text(json.dumps(source), encoding="utf8")
            for module in (
                "pak",
                "soc",
                "regions",
                "gear",
                "plans",
                "contracts",
                "mine",
                "shops",
                "mesh",
                "catalog",
                "crafting",
                "combat",
            ):
                print(label, module, flush=True)
                subprocess.run(
                    [sys.executable, "-B", "-u", str(SRC / (module + ".py"))],
                    cwd=stage,
                    env=env,
                    check=True,
                )
                if module == "pak":
                    overlay(stage, root, channel)
            folder = stage / "result"
            report = validate(folder, source)
            if identity(root, channel) != source:
                raise RuntimeError(
                    "Installation or sources changed during build. Run again."
                )
            if current:
                try:
                    old = validate(current)
                except (OSError, ValueError, KeyError, TypeError, sqlite3.Error):
                    old = None
                if (
                    old
                    and report["counts"]["illustrated"]
                    < old["counts"]["illustrated"] * 0.85
                ):
                    raise RuntimeError(
                        "Ship image coverage dropped more than 15%. Previous catalog retained."
                    )
            dst = publish(parent, folder, source["build"])
            print(
                label,
                "published",
                dst,
                round(time.monotonic() - started, 1),
                "s",
                flush=True,
            )
            print(json.dumps(report["counts"]), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root", type=Path, help="StarCitizen directory containing LIVE and/or PTU"
    )
    parser.add_argument("--channel", choices=(*CHANNELS, "all"), default="all")
    parser.add_argument("--jobs", type=int, choices=range(1, 9), default=3)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--force", action="store_true", help="Rebuild even when the data is current"
    )
    mode.add_argument(
        "--verify",
        action="store_true",
        help="Validate published catalogs without rebuilding",
    )
    mode.add_argument("--list", action="store_true", help="Show detected builds")
    mode.add_argument("--inspect", action="store_true", help="Compare installed versions with local catalogs")
    options = parser.parse_args()
    directories = discover(options.root)
    roots = installations(directories)
    if options.inspect:
        rows = inspect_catalogs(roots)
        rows["additional"] = additional_installations(directories)
        print(json.dumps(rows))
        return 0
    if options.list and options.channel == "all":
        extra = additional_installations(directories)
        for row in extra:
            print(json.dumps(dict(row, supported=False)), flush=True)
        if extra and not roots:
            return 0
    if options.channel != "all":
        roots = {k: v for k, v in roots.items() if k == options.channel}
    if not roots:
        parser.error(
            "No matching installation. Set --root to your StarCitizen directory."
        )
    errors = 0
    for channel, root in roots.items():
        try:
            if options.list:
                print(json.dumps(info(root, channel)), flush=True)
            else:
                build_one(root, channel, options)
        except Exception as error:
            print(channel, "failed:", error, file=sys.stderr, flush=True)
            errors += 1
    return int(bool(errors))


if __name__ == "__main__":
    raise SystemExit(main())
