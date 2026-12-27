#!/usr/bin/env python3
"""Writes the licences of the apps and of every library built into them.

Most libraries ask that their licence text comes with the program. The texts are
taken from the sources cargo has downloaded, so this runs after a build.
Usage: licenses.py <file to write>
"""
import collections
import json
import pathlib
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
metadata = json.loads(
    subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "wasm32-unknown-unknown"],
        cwd=root,
    )
)
packages = {p["id"]: p for p in metadata["packages"]}
nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}

# Everything the apps are built from; what only the tests use is not part of the site.
used, waiting = set(), list(metadata["workspace_members"])
while waiting:
    current = waiting.pop()
    if current in used:
        continue
    used.add(current)
    for dependency in nodes[current]["deps"]:
        if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
            waiting.append(dependency["pkg"])

texts = collections.defaultdict(list)
without = []
for package in sorted((packages[i] for i in used if packages[i]["source"]), key=lambda p: p["name"]):
    label = f"{package['name']} {package['version']} ({package['license'] or 'see its files'})"
    folder = pathlib.Path(package["manifest_path"]).parent
    files = [f for f in sorted(folder.iterdir()) if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE"))]
    for file in files:
        texts[file.read_text(errors="replace").strip()].append(label)
    if not files:
        authors = ', '.join(a.split(' <')[0] for a in package['authors']) or 'its authors'
        without.append(f"{label} by {authors}, {package['repository'] or ''}")

line = "\n\n" + "=" * 80 + "\n\n"
parts = ["The apps on this site\n\n" + (root / "LICENSE").read_text().strip()]
parts.append(
    "They contain the libraries below, and the standard library of Rust (MIT OR Apache-2.0,\n"
    "https://github.com/rust-lang/rust). The flow diagram in Budget is laid out like the one of\n"
    "Recharts (MIT, Copyright (c) 2015-present recharts, https://github.com/recharts/recharts)."
)
parts += ["\n".join(labels) + "\n\n" + text for text, labels in sorted(texts.items(), key=lambda t: t[1][0])]
if without:
    parts.append("These libraries come without a licence text of their own:\n\n" + "\n".join(without))
pathlib.Path(sys.argv[1]).write_text(line.join(parts) + "\n")
print(f"licences of {len(used) - len(metadata['workspace_members'])} libraries, {len(without)} without a text")
