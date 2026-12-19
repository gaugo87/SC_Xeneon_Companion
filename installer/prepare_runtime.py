"""Assemble the private, relocatable Windows x64 runtime at package time."""
import argparse
import hashlib
import json
import shutil
import tarfile
import urllib.request
import zipfile
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent


def fetch(entry, cache):
    url = entry["url"]
    target = cache / url.rsplit("/", 1)[1]
    if not target.is_file():
        with urllib.request.urlopen(url, timeout=120) as response, target.open("xb") as out:
            shutil.copyfileobj(response, out)
    with target.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != entry["sha256"]:
            raise ValueError(f"Unexpected SHA-256 for {target.name}")
    return target


def bundle(stage, cache):
    versions = json.loads((HERE / "runtime-lock.json").read_text(encoding="utf-8"))
    runtime = stage / "runtime"
    site = runtime / "Lib" / "site-packages"
    required = (stage / "tools" / "requirements.txt").read_text(encoding="utf-8-sig")
    packages = {line.strip() for line in required.splitlines() if line.strip() and not line.startswith("#")}
    packages.add("scdatatools==1.0.4")
    if set(versions) != packages | {"python", "node-license"}:
        raise ValueError("Update the runtime lock to match the catalogue dependencies")
    files = {key: fetch(source, cache) for key, source in versions.items()}
    runtime.mkdir()
    with zipfile.ZipFile(files["python"]) as archive:
        archive.extractall(runtime)
    # The embedded interpreter ignores system Python installations and user site packages.
    pth = runtime / "python314._pth"
    if not pth.is_file():
        raise ValueError("Missing embedded Python path configuration")
    pth.write_text("python314.zip\n.\nLib/site-packages\n../tools\n../tools/extractor\n", encoding="ascii")
    site.mkdir(parents=True)
    for name in sorted(packages):
        package = files[name]
        if name.startswith("scdatatools=="):
            # Only the reader source is consulted as data. Do not execute setup.py.
            folder = site / "scdatatools-1.0.4.dist-info"
            folder.mkdir()
            (site / "scdatatools").mkdir()
            with tarfile.open(package, "r:gz") as archive:
                for path, dest in [("scdatatools/p4k.py", site / "scdatatools" / "p4k.py"),
                                   ("LICENSE", folder / "LICENSE"), ("PKG-INFO", folder / "METADATA")]:
                    origin = archive.getmember("scdatatools-1.0.4/" + path)
                    if not origin.isfile():
                        raise ValueError(f"Invalid source file {path}")
                    with archive.extractfile(origin) as source, dest.open("xb") as output:
                        shutil.copyfileobj(source, output)
            continue
        with zipfile.ZipFile(package) as wheel:
            if name.startswith("nodejs-wheel-binaries=="):
                # The renderer uses only the Node executable and built-in modules.
                with wheel.open("nodejs_wheel/node.exe") as source, (runtime / "node.exe").open("xb") as out:
                    shutil.copyfileobj(source, out)
                license_path = next(n for n in wheel.namelist() if n.endswith(".dist-info/licenses/LICENSE"))
                (runtime / "node-wheel-LICENSE.txt").write_bytes(wheel.read(license_path))
            else:
                if any(".data/" in entry for entry in wheel.namelist()):
                    raise ValueError(f"{name} requires wheel installation rules")
                # Third-party test suites include sample credentials and are not used at runtime.
                members = [entry for entry in wheel.namelist()
                           if "tests" not in entry.split("/") and not entry.startswith("Crypto/SelfTest/")]
                wheel.extractall(site, members)
    shutil.copyfile(files["node-license"], runtime / "node-LICENSE.txt")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("--cache", type=Path, help="Reuse previously downloaded, hash-checked files")
    args = parser.parse_args()
    with TemporaryDirectory() as temp:
        cache = args.cache or Path(temp)
        cache.mkdir(parents=True, exist_ok=True)
        bundle(args.stage, cache)
