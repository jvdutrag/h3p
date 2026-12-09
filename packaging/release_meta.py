#!/usr/bin/env python3
"""Version and third-party notices for the release archives.

`version` prints the Cargo.toml package version.
`notices <target-triple>` prints the runtime crates linked for that target.
"""

import json
import subprocess
import sys
from pathlib import Path


def package_version() -> str:
    text = Path("Cargo.toml").read_text(encoding="utf-8")
    table = text.split("[package]", 1)[1].split("\n[", 1)[0]
    for line in table.splitlines():
        stripped = line.strip()
        if stripped.startswith("version") and "=" in stripped:
            return stripped.split("=", 1)[1].strip().strip('"')
    raise SystemExit("package version not found in Cargo.toml")


def runtime_packages(triple: str) -> list[dict]:
    raw = subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--filter-platform",
            triple,
        ]
    )
    data = json.loads(raw)
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    packages = {package["id"]: package for package in data["packages"]}
    seen: set[str] = set()
    stack = [data["resolve"]["root"]]
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(kind.get("kind") is None for kind in dep.get("dep_kinds", [])):
                stack.append(dep["pkg"])
    root_name = packages[data["resolve"]["root"]]["name"]
    selected = [
        packages[package_id]
        for package_id in seen
        if packages[package_id]["name"] != root_name
    ]
    return sorted(selected, key=lambda package: (package["name"], package["version"]))


def print_notices(triple: str) -> None:
    print("Third-party components (generated from cargo metadata)\n")
    for package in runtime_packages(triple):
        license_name = package.get("license") or "see package"
        source = package.get("repository") or package.get("homepage") or "crates.io"
        print(package["name"], package["version"])
        print("  License:", license_name)
        print("  Source:", source)
        print()


def main() -> None:
    if len(sys.argv) == 2 and sys.argv[1] == "version":
        print(package_version())
        return
    if len(sys.argv) == 3 and sys.argv[1] == "notices":
        print_notices(sys.argv[2])
        return
    raise SystemExit("usage: release_meta.py version | release_meta.py notices <target-triple>")


if __name__ == "__main__":
    main()
