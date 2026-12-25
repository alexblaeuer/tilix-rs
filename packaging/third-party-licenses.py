#!/usr/bin/env python3
"""Prints the licenses of the Rust libraries in the program.

Takes them from the sources that cargo has downloaded, for the versions in
Cargo.lock. Fails if a library comes without a license text.
Usage: packaging/third-party-licenses.py > FILE
"""

import json
import re
import subprocess
import sys
from pathlib import Path

NAMES = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense)([-_.].*)?", re.IGNORECASE)


def cargo(*args):
    return subprocess.run(["cargo", *args], check=True, capture_output=True, text=True).stdout


def main():
    # Without build and test dependencies, which are not in the program.
    tree = cargo("tree", "--locked", "--edges", "normal", "--prefix", "none", "--format", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    packages = json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]
    # The app itself has no source.
    packages = [p for p in packages if p["source"] and (p["name"], "v" + p["version"]) in used]
    packages.sort(key=lambda p: (p["name"], p["version"]))
    if len(packages) != len(used) - 1:
        sys.exit("cargo tree and cargo metadata list different libraries")

    texts = {}
    for package in packages:
        folder = Path(package["manifest_path"]).parent
        files = sorted(f for f in folder.rglob("*") if f.is_file() and NAMES.fullmatch(f.name))
        if not files:
            sys.exit(f"{package['name']} {package['version']} has no license text")
        for file in files:
            text = file.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip("\n")
            users = texts.setdefault(text, [])
            label = f"{package['name']} {package['version']}"
            if label not in users:
                users.append(label)

    line = "=" * 80
    print("Tilix-rs contains these Rust libraries. Their license texts follow.\n")
    for package in packages:
        source = package["repository"] or f"https://crates.io/crates/{package['name']}"
        print(f"{package['name']} {package['version']}: {package['license'] or 'see below'}\n    {source}")
    for text, users in texts.items():
        print(f"\n{line}\nUsed by: {', '.join(users)}\n{line}\n\n{text}")


main()
