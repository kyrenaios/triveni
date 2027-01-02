#!/usr/bin/env python3
"""Make what a release has besides the program: the library without the texts
that may not be passed on, the dictionaries, and the parallels for the texts that
each user fetches.

    publish.py LIBRARY.sqlite DICTIONARY.sqlite TIBETAN_DIR OUT_DIR TAG [--cache DIR]

It writes data/downloads.json as well, with the sizes and sums of the files, by
which tools/get.py knows them.
"""

import argparse
import hashlib
import json
import os
import pathlib
import shutil
import sqlite3
import subprocess
import sys
import zipfile

import library
import tibetan

HERE = pathlib.Path(__file__).resolve().parent
RELEASES = "https://github.com/kyrenaios/triveni/releases/download"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("library", type=pathlib.Path)
    p.add_argument("dictionary", type=pathlib.Path)
    p.add_argument("tibetan", type=pathlib.Path, help="the folder with what tools/tibetan.py made")
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("tag")
    p.add_argument("--cache", type=pathlib.Path, default=pathlib.Path("~/.cache/triveni").expanduser())
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    terms = library.terms()
    free = {name for name, row in terms.items() if row[1] == "1"} | {"itihasa_ramayana"}

    whole = a.out / "whole.part"
    shutil.copyfile(a.library, whole)
    db = sqlite3.connect(whole)
    db.execute("PRAGMA journal_mode=DELETE")
    there = {f: i for i, f in db.execute("SELECT id, file FROM works")}
    for name, work in there.items():
        if name not in free:
            for table in ("versions", "pages", "bodies"):
                db.execute(f"DELETE FROM {table} WHERE work = ?", (work,))
            db.execute("DELETE FROM works WHERE id = ?", (work,))
    db.execute("DROP TABLE IF EXISTS made")
    db.commit()
    # The English of the Ramayana is a later revision, and not in HUMAN: see tools/ramayana.py
    for name, work in there.items():
        if name == "itihasa_ramayana":
            db.execute("DELETE FROM versions WHERE work = ?", (work,))
            db.execute("DELETE FROM bodies WHERE work = ?", (work,))
    db.commit()
    # Without the newer printed translations
    newer = sorted({f for f, by in db.execute("SELECT file, by FROM versions v JOIN works w ON w.id = v.work WHERE kind = 'human'") if f in terms and not library.is_old(by)})
    db.close()
    subprocess.run([sys.executable, str(HERE / "library.py"), str(whole), "--cache", str(a.cache), "--old-only", "--update", ",".join(newer)], check=True)
    db = sqlite3.connect(whole)
    for name, work, about in db.execute("SELECT file, id, about FROM works").fetchall():
        about = json.loads(about)
        about["terms"] = terms[name][2] if name in terms else "public domain: an ancient text, in an edition that the source does not name"
        db.execute("UPDATE works SET about = ? WHERE id = ?", (json.dumps(about, ensure_ascii=False), work))
        db.execute("INSERT OR REPLACE INTO made VALUES (?,?)", (name, library.fixes(name)))
    db.execute("INSERT OR REPLACE INTO meta VALUES ('release', ?)", (a.tag,))
    db.commit()
    left = {f for f, in db.execute("SELECT file FROM works")}
    assert left <= free, "a text that may not be passed on"
    assert all(library.is_old(by) for by, in db.execute("SELECT by FROM versions WHERE kind = 'human'")), "a newer translation"
    out = a.out / "library.sqlite"
    out.unlink(missing_ok=True)
    db.execute("VACUUM INTO ?", (str(out),))
    db.close()
    whole.unlink()
    shutil.copyfile(a.dictionary, a.out / "dictionary.sqlite")
    for name in tibetan.FILES:
        shutil.copyfile(a.tibetan / name, a.out / name)

    # Only for the texts to fetch, and those with newer translations
    needed = (set(terms) - free) | set(newer)
    with zipfile.ZipFile(a.out / "parallels.zip", "w", zipfile.ZIP_STORED) as z:
        for file in sorted((a.cache / "matches").glob("*.json.gz")):
            if file.name.partition(".sa-")[0] in needed:
                z.write(file, f"matches/{file.name}")
        z.writestr("zh/names.json", json.dumps(library.chinese_names(a.cache), ensure_ascii=False))

    folder = a.cache / "mitra/mitrasamgraha-dataset/data"
    printed = {}
    for stem, texts, _ in library.HUMAN:
        files = [*folder.glob(f"train/*/{stem}.tsv"), *folder.glob(f"*/{stem}_*.tsv"), *folder.glob(f"train/*/{stem}_train.tsv")]
        for text in texts:
            if text in needed:
                printed[text] = sorted({*printed.get(text, []), *(str(f.relative_to(folder)) for f in files)})
    files = {}
    for name in ("library.sqlite", "dictionary.sqlite", *tibetan.FILES, "parallels.zip"):
        with open(a.out / name, "rb") as f:
            files[name] = {"size": os.fstat(f.fileno()).st_size, "sha256": hashlib.file_digest(f, "sha256").hexdigest()}
    commit = (a.cache / "nexus/COMMIT").read_text().strip()
    human = (a.cache / "mitra/MITRASAMGRAHA_COMMIT").read_text().strip()
    known = {"nexus": commit, "mitrasamgraha": human, "release": {"tag": a.tag, "at": f"{RELEASES}/{a.tag}/", "files": files}, "newer": newer, "printed": printed}
    (HERE.parent / "data/downloads.json").write_text(json.dumps(known, indent=1, ensure_ascii=False) + "\n")
    print(len(left), "texts;", {n: f"{f['size'] / 1e6:.0f} MB" for n, f in files.items()})


if __name__ == "__main__":
    main()
