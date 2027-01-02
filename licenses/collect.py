#!/usr/bin/env python3
"""Collect the licences of the libraries that Triveni links, with their texts
and notices: of the desktop into third-party.txt, and of the Android app, with
its typefaces, into the app. Run it again as dependencies change."""

import json
import re
import subprocess
from pathlib import Path

here = Path(__file__).resolve().parent


def linked_by(manifest, platform, name):
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--manifest-path", manifest, "--format-version", "1", "--filter-platform", platform],
        cwd=here.parent, check=True, capture_output=True, text=True).stdout)
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    packages = {p["id"]: p for p in meta["packages"]}
    root = next(i for i, p in packages.items() if p["name"] == name)
    ours = {i for i, p in packages.items() if p["name"] in ("triveni", "triveni-android")}
    seen, todo = set(), [root]
    while todo:
        i = todo.pop()
        if i not in seen:
            seen.add(i)
            todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return sorted((packages[i] for i in seen - ours), key=lambda p: (p["name"], p["version"]))


NAME = re.compile(r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)")
# Without a text of their own: that of the same project's other library
SAME = {"alloc-stdlib": "alloc-no-stdlib", "selectors": "cssparser"}


def texts(package):
    folder = Path(package["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and NAME.match(f.name))
    return [f.read_text(errors="replace").strip() for f in files]


def collect(linked):
    by_name = {p["name"]: p for p in linked}
    found = {}
    listing = []
    for p in linked:
        label = f'{p["name"]} {p["version"]}'
        own = texts(p)
        if not own and p["name"] in SAME:
            own = texts(by_name[SAME[p["name"]]])
        elif not own and p["license"] == "MPL-2.0":
            own = [(here / "MPL-2.0.txt").read_text().strip()]
        assert own, f"{label} has no text"
        listing.append(f'{label} — {p["license"] or "see its text below"}\n    {p["repository"] or ""}')
        for text in own:
            key = " ".join(text.split())
            found.setdefault(key, (text, []))[1].append(label)
    print(len(linked), "libraries,", len(found), "texts")
    return listing, list(found.values())


def write(path, listing, found, after=""):
    rule = "=" * 72
    out = ["Triveni is built with these libraries.", "", *listing]
    for text, labels in found:
        out += ["", rule, ", ".join(labels), rule, "", text]
    path.write_text("\n".join(out) + "\n" + after)


write(here / "third-party.txt", *collect(linked_by("Cargo.toml", "x86_64-unknown-linux-gnu", "triveni")))

listing, found = collect(linked_by("android/bridge/Cargo.toml", "aarch64-linux-android", "triveni-android"))
listing += [
    "AndroidX, with Jetpack Compose — Apache-2.0\n    https://developer.android.com/jetpack/androidx",
    "Kotlin and its coroutines — Apache-2.0\n    https://kotlinlang.org",
    "JNA — LGPL-2.1-or-later OR Apache-2.0\n    https://github.com/java-native-access/jna",
]
# The plain text of the licence, which many of the libraries bring
apache = next(labels for text, labels in found if "Apache License" in text[:200] and "END OF TERMS AND CONDITIONS" in text)
apache += ["AndroidX", "Kotlin", "JNA"]
fonts = "\n" + "=" * 72 + "\n" + (here / "fonts.txt").read_text()
write(here.parent / "android/app/src/main/assets/licences.txt", listing, found, fonts)
