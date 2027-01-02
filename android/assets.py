#!/usr/bin/env python3
"""Put into the Android app what comes with it besides the program: a few texts
to begin with, our translations, the dictionaries, and the licences.

    assets.py LIBRARY.sqlite DICTIONARIES_DIR

LIBRARY is that of a release, in which are only texts that may be passed on: a
library at hand may have others. The dictionaries are dictionary.sqlite and what
tools/tibetan.py makes. All goes to app/src/main/assets, which git leaves out.
"""

import argparse
import hashlib
import json
import pathlib
import shutil
import sqlite3
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools"))
sys.dont_write_bytecode = True

import tibetan  # noqa: E402

OUT = HERE / "app/src/main/assets"
# Short, famous, and one of each kind
TEXTS = [
    "SA_K06_bsu051_u",  # Vajracchedikā
    "SA_K06_bsu053_u",  # Heart Sūtra
    "SA_K10_vimkn_u",  # Vimalakīrtinirdeśa
    "SA_K10_sukhvysu",  # the shorter Sukhāvatīvyūha
    "SA_T04_nagmmk_u",  # Mūlamadhyamakakārikā
    "SA_T04_bsa003_u",  # Bodhicaryāvatāra
    "SA_GK19_kmeghdpu",  # Meghadūta
    "SA_GV05_kathop_u",  # Kaṭhopaniṣad
    "SA_GSP34_patyog_u",  # Yogasūtra
]


def starter(library, out):
    """A library of these texts alone."""
    release = json.loads((ROOT / "data/downloads.json").read_text())["release"]
    with open(library, "rb") as f:
        assert hashlib.file_digest(f, "sha256").hexdigest() == release["files"]["library.sqlite"]["sha256"], "not the library of the release"
    out.unlink(missing_ok=True)
    db = sqlite3.connect(out.as_uri(), uri=True)
    db.execute("ATTACH ? AS whole", (f"{library.as_uri()}?mode=ro",))
    for kind in ("table", "index"):
        for sql, in db.execute("SELECT sql FROM whole.sqlite_master WHERE type = ? AND sql IS NOT NULL", (kind,)).fetchall():
            db.execute(sql)
    marks = ",".join("?" * len(TEXTS))
    db.execute(f"INSERT INTO works SELECT * FROM whole.works WHERE file IN ({marks})", TEXTS)
    for table in ("versions", "pages", "bodies"):
        db.execute(f"INSERT INTO {table} SELECT * FROM whole.{table} WHERE work IN (SELECT id FROM works)")
    for table in ("shelves", "categories", "meta"):
        db.execute(f"INSERT INTO {table} SELECT * FROM whole.{table}")
    there = {f for f, in db.execute("SELECT file FROM works")}
    assert there == set(TEXTS), set(TEXTS) - there
    db.commit()
    db.execute("DETACH whole")
    db.execute("VACUUM")
    db.close()


def translations(out):
    """Those of ours that are finished, as the program keeps them: see src/ours.rs."""
    out.unlink(missing_ok=True)
    db = sqlite3.connect(out)
    db.executescript(
        """PRAGMA user_version = 1;
        CREATE TABLE texts(file TEXT PRIMARY KEY, filled REAL NOT NULL);
        CREATE TABLE units(file TEXT, n INTEGER, segs TEXT NOT NULL, en TEXT NOT NULL, model TEXT NOT NULL,
            prompt TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY(file, n));"""
    )
    for name, known in json.loads((ROOT / "translations/published.json").read_text()).items():
        body = (ROOT / f"translations/{name}.json").read_bytes()
        assert hashlib.sha256(body).hexdigest() == known["sha256"], f"{name}: run tools/ours.py"
        units = json.loads(body)
        # Only what is whole is published
        db.execute("INSERT INTO texts VALUES (?, 1.0)", (name,))
        rows = [(name, i, "\n".join(u["segs"]), u["en"], u["model"], u["prompt"], u["translated_at"]) for i, u in enumerate(units)]
        db.executemany("INSERT INTO units VALUES (?,?,?,?,?,?,?)", rows)
    db.commit()
    db.close()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("library", type=pathlib.Path)
    p.add_argument("dictionaries", type=pathlib.Path)
    a = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    starter(a.library.resolve(), OUT / "starter.sqlite")
    translations(OUT / "translations.sqlite")
    for name in ("dictionary.sqlite", *tibetan.FILES):
        shutil.copyfile(a.dictionaries / name, OUT / name)
    shutil.copyfile(ROOT / "data/downloads.json", OUT / "release.json")
    for path in sorted(OUT.iterdir()):
        print(f"{path.stat().st_size / 1e6:8.1f} MB  {path.name}")


if __name__ == "__main__":
    main()
