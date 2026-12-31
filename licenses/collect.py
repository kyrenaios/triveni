#!/usr/bin/env python3
"""Collect the licences of the Rust libraries that Triveni links, with their
texts and notices, into third-party.txt. Run it again as dependencies change."""

import json
import re
import subprocess
from pathlib import Path

here = Path(__file__).resolve().parent
meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-unknown-linux-gnu"],
    cwd=here.parent, check=True, capture_output=True, text=True).stdout)
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
packages = {p["id"]: p for p in meta["packages"]}
root = meta["resolve"]["root"]
seen, todo = set(), [root]
while todo:
    i = todo.pop()
    if i not in seen:
        seen.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
seen.discard(root)
linked = sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"]))

NAME = re.compile(r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)")
# Without a text of their own: that of the same project's other library
SAME = {"alloc-stdlib": "alloc-no-stdlib", "selectors": "cssparser"}


def texts(package):
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and NAME.match(f.name))
    return [f.read_text(errors="replace").strip() for f in files]


by_name = {p["name"]: p for p in linked}
found = {}
listing = []
for p in linked:
    label = f'{p["name"]} {p["version"]}'
    own = texts(p) or texts(by_name[SAME[p["name"]]])
    listing.append(f'{label} — {p["license"] or "see its text below"}\n    {p["repository"] or ""}')
    for text in own:
        key = " ".join(text.split())
        found.setdefault(key, (text, []))[1].append(label)

rule = "=" * 72
out = ["Triveni is built with these libraries.", "", *listing]
for text, labels in found.values():
    out += ["", rule, ", ".join(labels), rule, "", text]
(here / "third-party.txt").write_text("\n".join(out) + "\n")
print(len(linked), "libraries,", len(found), "texts")
