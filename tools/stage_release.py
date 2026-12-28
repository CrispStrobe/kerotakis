"""Stage the versioned desktop packages and verified Android outputs of a tag run."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil

CONFIG = Path(__file__).resolve().parents[1] / "web/app/src-tauri/tauri.conf.json"
DESKTOP = {
    "universal-apple-darwin": ("universal.dmg",),
    "x86_64-pc-windows-msvc": ("x64-setup.exe", "x64_en-US.msi"),
    "x86_64-unknown-linux-gnu": ("amd64.AppImage", "amd64.deb"),
}


def stage(tag: str, artifacts: Path, destination: Path, config: Path = CONFIG) -> None:
    version = json.loads(config.read_text(encoding="utf-8"))["version"]
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != f"v{version}":
        raise ValueError(f"{tag!r} does not match app version {version!r}")
    prefix = f"Kerotakis_{version}_"
    files = {}
    for platform, suffixes in DESKTOP.items():
        for suffix in suffixes:
            name = prefix + suffix
            files[name] = artifacts / f"kerotakis-{platform}" / name
    # Signing and certificate checks run in the Android job, before upload.
    for ext in ("apk", "aab"):
        files[prefix + "universal." + ext] = artifacts / "kerotakis-android" / f"app-universal-release.{ext}"

    found = {f for f in artifacts.rglob("*") if not f.is_dir() or f.is_symlink()}
    expected = set(files.values())
    if found != expected:
        raise ValueError(f"missing {expected - found}, unexpected {found - expected}")
    for source in expected:
        if source.is_symlink() or not source.is_file() or source.stat().st_size == 0:
            raise ValueError(f"invalid artifact {source}")

    destination.mkdir(exist_ok=False)
    checksums = []
    for name, source in sorted(files.items()):
        output = destination / name
        shutil.copyfile(source, output)
        with output.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        checksums.append(f"{digest}  {name}\n")
    (destination / "SHA256SUMS").write_text("".join(checksums), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("artifacts", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    stage(args.tag, args.artifacts, args.destination)
