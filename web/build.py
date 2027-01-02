#!/usr/bin/env python3
"""The data of triveni.asva.dev, from the library of the desktop app.

    build.py [--texts SITE] [--words WORDS] [file...]
    build.py --tibetan [--words WORDS]       only the Tibetan dictionaries

Writes into SITE (~/Development/triveni-web, github.com/kyrenaios/triveni-web,
which also has the pages of the site) the catalogue and the texts, and into WORDS
(~/Development/triveni-words, github.com/kyrenaios/triveni-words) the analysis of
the words and the dictionary. With names of files, only those texts are written,
for a trial: give other folders.

    SITE/data/catalogue.json, shelves.json
    SITE/data/texts/<id>.json        what the text is, its versions, its pages
    SITE/data/pages/<id>/<n>.gz      the rows of a page
    WORDS/w/<id>/<n>.gz              the words of each row of it
    WORDS/d/<n>.gz, WORDS/d/index.json   Monier-Williams, in the order of the folded words
    WORDS/t/<n>.gz, WORDS/t/words.gz     the Tibetan dictionaries, and which words they have

Only the texts and translations listed in credits/ are written, with the credits
given there. The databases in ~/.local/share/triveni are only read. Rows, grammar
and dictionary entries must be as in the app, so a small Rust program (HELPER
below) gets them from the app's own crate; it needs GTK 4 and libadwaita. The
browser makes the Devanagari itself: check.mjs compares that with the app's. It
finds the Tibetan words itself too, which check_tibetan.mjs compares.

The library has the Ṛgveda of four translators under Griffith's name. They are
told apart here by the dataset that it was made from, in ~/.cache/triveni/mitra.

Passages in which an AI translation repeats itself without end are left out, and
listed in ~/.cache/triveni-web/left-out.tsv.
"""

import argparse
import gzip
import json
import multiprocessing
import os
import pathlib
import re
import shutil
import sqlite3
import subprocess
import sys
import unicodedata
import zlib

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent
LIBRARY = pathlib.Path(os.environ.get("XDG_DATA_HOME") or "~/.local/share").expanduser() / "triveni"
CACHE = pathlib.Path("~/.cache/triveni-web").expanduser()
CREDITS = HERE / "credits"
RGVEDA = "SA_GV01_rvh1-10u"
DATASET = pathlib.Path("~/.cache/triveni/mitra/mitrasamgraha-dataset/data").expanduser()
# The lines of GV01rvh_train.tsv from which on another translator follows
# Griffith, each starting again at the first hymn of his book, and the number of
# the version that he gets here. The other files of the dataset are Griffith's.
FOLLOWING = [(9553, 11, "A. A. Macdonell"), (9969, 12, "F. Max Müller"), (10504, 13, "H. Oldenberg")]
WHOLE = 0.95
KINDS = {"ai-ours": "ours", "human": "human", "ai-nexus": "ai", "edition": "edition"}

# The texts to begin with, and their addresses, which are to stay
FIRST = {
    "SA_K06_bsu051_u": "vajracchedika",
    "SA_K10_vimkn_u": "vimalakirtinirdesa",
    "SA_K10_sukhvysu": "sukhavativyuha",
    "SA_T04_santbcpu": "bodhicaryavatara",
    "SA_GSP33_ramgbhpu": "bhagavadgita",
    "SA_GK19_meghdk_u": "meghaduta",
    "SA_GE09_ram_01_u": "ramayana-1",
    "SA_GV01_rvh1-10u": "rgveda",
    "SA_GV_syajurvedu": "vajasaneyi-samhita",
}

HELPER = r"""
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use triveni::{dictionary, markup, script, store::{Cell, Kind, Store, data_dir, default_path}, tibetan};

fn main() {
    let out = std::io::stdout();
    let mut out = std::io::BufWriter::new(out.lock());
    if std::env::args().nth(1).as_deref() == Some("dictionary") {
        let words = dictionary::Dictionary::open(&dictionary::path()).unwrap();
        for fold in std::io::stdin().lock().lines() {
            let fold = fold.unwrap();
            let found = words.find(&fold).unwrap();
            assert!(found.under.is_none(), "{fold}");
            let entries: Vec<Value> = found.entries.iter().map(|e| json!([e.head, e.senses.iter().map(|s| markup::plain(s)).collect::<Vec<_>>()])).collect();
            writeln!(out, "{}", json!([fold, entries])).unwrap();
        }
        return;
    }
    // For check_tibetan.mjs: the words that each syllable of a line is in, and how they are said
    if std::env::args().nth(1).as_deref() == Some("tibetan") {
        let all = tibetan::Tibetan::open(&data_dir()).unwrap();
        for line in std::io::stdin().lock().lines() {
            let text = tibetan::syllables(&line.unwrap());
            let words: Vec<Value> = (0..text.len()).map(|i| all.words(&text, i..i + 1).unwrap().iter().map(|m| json!([m.at.start, m.at.end, m.key, all.phonetics(&text, m.at.clone()).unwrap()])).collect()).collect();
            writeln!(out, "{}", json!(words)).unwrap();
        }
        return;
    }
    let store = Store::open(&default_path()).unwrap();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (file, count) = line.split_once('\t').unwrap();
        for n in 0..count.parse().unwrap() {
            let page = store.page(file, n).unwrap().unwrap();
            let rows: Vec<Value> = page.rows.iter().map(|r| json!({
                "n": r.reference,
                "sa": r.text,
                "deva": script::written(&r.text, true).0,
                "words": r.words.iter().map(|w| json!([w.form, w.lemma, dictionary::grammar(&w.tag)])).collect::<Vec<_>>(),
            })).collect();
            let versions: Vec<Value> = page.versions.iter().zip(&page.cells).map(|(v, cells)| json!({
                "n": v.n, "lang": v.lang, "name": v.name, "by": v.by,
                "kind": match v.kind { Kind::Ours => "ai-ours", Kind::Human => "human", Kind::Nexus => "ai-nexus", Kind::Edition => "edition" },
                // "" is part of what stands above, and DharmaNexus's English in ours is left to its own version
                "cells": cells.iter().map(|c| match c {
                    Cell::Unaligned | Cell::Nexus(_) => Value::Null,
                    Cell::Above => json!(""),
                    Cell::Text(t) => json!({"text": t}),
                    Cell::Tibetan { wylie, unicode } => json!({"text": unicode, "wylie": wylie}),
                }).collect::<Vec<_>>(),
            })).collect();
            let title: String = script::title(&page.work.title).into_iter().map(|p| p.0).collect();
            writeln!(out, "{}", json!({"file": file, "page": page.n, "label": page.label, "titleDeva": title, "rows": rows, "versions": versions})).unwrap();
        }
        out.flush().unwrap();
    }
}
"""
CHUNK = 40_000
LOOP = re.compile(r"(.{2,160}?)\1{7,}", re.S)


def connect(name):
    return sqlite3.connect(f"{(LIBRARY / name).as_uri()}?mode=ro", uri=True)


def table(name):
    head, *lines = [line.split("\t") for line in (CREDITS / name).read_text().splitlines()]
    return [dict(zip(head, line, strict=True)) for line in lines]


def printed():
    """The translations by people that may be shown, by text."""
    out = {}
    for row in table("translations.tsv"):
        out.setdefault(row["file"], []).append(row)
    return out


def credit(version, id_, books):
    """The terms, the attribution and the link of a version, by layers.md."""
    kind, by = version["kind"], version["by"]
    if kind in ("ai-ours", "ai-nexus"):
        row = next(r for r in table("layers.tsv") if r["layer"] == "AI English" and ("own" in r["name"] if kind == "ai-ours" else r["name"].endswith(by)))
        return {"terms": "CC0 1.0" if kind == "ai-ours" else "no licence stated", "attribution": row["attribution"], "link": row["link"]}
    if kind == "human":
        book = next(b for b in books if b["translator"].split(" (")[0] in by or len(books) == 1)
        year = book["year"] if book["year"][0].isdigit() else "year of the first edition not established"
        free = book["terms"]
        return {
            "terms": free,
            "attribution": f"{book['translator']}, {book['publication']} ({year}), {free}. Aligned text: Mitrasaṃgraha (Nehrdich et al., 2026), CC BY-SA 4.0; realigned to this edition by Triveṇī.",
            "link": "https://github.com/dharmamitra/mitrasamgraha-dataset",
        }
    both = "aligned in MITRA-parallel v3 (Dharmamitra), CC BY-NC-SA 4.0."
    if version["lang"] == "zh":
        number, letter = re.fullmatch(r"ZH_T\d+_(\d+)(\w*)", id_).groups()
        title, who = (by.split(" · ") + [""])[:2]
        return {
            "terms": "CC BY-NC-SA 4.0; non-profit use only",
            "attribution": f"{title}, {who}, Taishō no. {int(number)}{letter}. E-text: CBETA, CC BY-NC-SA 4.0; {both} Cut into rows and closing punctuation moved by Triveṇī.",
            "link": f"https://cbetaonline.dila.edu.tw/zh/T{number}",
        }
    tohoku = re.fullmatch(r"BO_([KT])\d+_D0*(\w+)(?:-(\d+))?", id_)
    if tohoku:
        canon, number, part = tohoku.groups()
        which = f"Degé {'Kangyur' if canon == 'K' else 'Tengyur'}, Tōh. {number}{f', part {part}' if part else ''}"
    else:
        which = f"Tibetan text {id_.removeprefix('BO_')} of DharmaNexus, whose edition is not recorded"
    return {
        "terms": "CC BY-NC-SA 4.0",
        "attribution": f"{which}. E-text from ACIP according to DharmaNexus; {both} Wylie converted to Tibetan script by Triveṇī.",
        "link": f"https://dharmamitra.org/nexus/db/bo/{id_}/text",
    }


def translators():
    """Each English sentence that the dataset has for the Ṛgveda, and the number
    of the version it belongs to here; None if it is of two translators."""
    out = {}
    for file in sorted(DATASET.glob("**/GV01rvh_*.tsv")):
        for at, line in enumerate(file.read_text().split("\n"), 1):
            text = " ".join(line.partition("\t")[2].split())
            after = [n for start, n, _ in FOLLOWING if "_train" in file.name and at >= start]
            n = after[-1] if after else 1
            if text:
                out[text] = n if out.get(text, n) == n else None
    return out or sys.exit(f"no Ṛgveda in {DATASET}")


def apart(text, known):
    """The pieces of a cell that was joined from sentences of the dataset, by
    the number of the version."""
    words = text.split()
    ways = {len(words): []}
    for i in reversed(range(len(words))):
        for k in range(len(words), i, -1):
            piece = " ".join(words[i:k])
            if k in ways and known.get(piece):
                ways[i] = [(known[piece], piece), *ways[k]]
                break
    if 0 not in ways:
        sys.exit(f"whose translation is this? {text}")
    out = {}
    for n, piece in ways[0]:
        out[n] = f"{out[n]} {piece}" if n in out else piece
    return out


def four(pages):
    """The Ṛgveda's pages with a version for each of its translators."""
    known = translators()
    for page in pages:
        griffith = page["versions"][0]
        whole, parts = griffith["cells"], {n: [None] * len(griffith["cells"]) for n in (1, *(f[1] for f in FOLLOWING))}
        of = {}
        for i, cell in enumerate(whole):
            if cell:
                of = apart(cell["text"], known)
                for n, text in of.items():
                    parts[n][i] = {"text": text}
            elif cell == "":
                for n in of:
                    parts[n][i] = ""
            else:
                of = {}
        griffith["cells"] = parts[1]
        page["versions"][1:1] = [{**griffith, "n": n, "name": f"English, {who}", "by": who, "cells": parts[n]} for _, n, who in FOLLOWING]


def slug(text):
    plain = unicodedata.normalize("NFD", text.lower()).encode("ascii", "ignore").decode()
    return re.sub(r"[^a-z0-9]+", "-", plain).strip("-")


def plain(text):
    """Without the stars of Markdown, which the AI puts around Sanskrit words."""
    return re.sub(r"(\*{1,2})(?=\S)([^*\n]+?)(?<=\S)\1", r"\2", text)


def placed(cells):
    """The cells that have something, each with the rows that it covers."""
    out, last = {}, None
    for i, cell in enumerate(cells):
        if cell:
            last = out[i] = {**cell, "text": plain(cell["text"])}
        elif cell == "" and last:
            last["span"] = last.get("span", 1) + 1
        else:
            last = None
    return out


def write(path, value, lines=False):
    dump = lambda v: json.dumps(v, ensure_ascii=False, separators=(",", ":"))
    path.write_text("[\n" + ",\n".join(map(dump, value)) + "\n]\n" if lines else dump(value) + "\n")


def catalogue(db, cleared, whole, books):
    """A record for each work that may be passed on, and its name in the library."""
    versions = {}
    for work, file, lang, kind in db.execute("SELECT work, file, lang, kind FROM versions JOIN works ON works.id = work ORDER BY work, n"):
        if kind != "human" or file in books:
            versions.setdefault(work, []).append((lang, KINDS[kind]))
    used, out = set(FIRST.values()), []
    for work, file, shelf, category, author, title, rows in db.execute("SELECT id, file, shelf, category, author, title, rows FROM works ORDER BY shelf, id"):
        if file not in cleared:
            continue
        name = FIRST.get(file)
        if not name:
            name = slug(title)[:70].strip("-") or slug(file)
            if name in used:
                name += "-" + slug(file.removeprefix("SA_"))
            base, n = name, 1
            while name in used:
                n += 1
                name = f"{base}-{n}"
            used.add(name)
        has = versions.get(work, [])
        english = {kind for lang, kind in has if lang == "en"} | ({"ours"} if file in whole else set())
        langs = {lang for lang, _ in has} | ({"en"} if english else set())
        text = cleared[file]
        out.append((file, {
            "id": name, "title": title, "author": author or "", "shelf": shelf, "category": category or "", "rows": rows, "source": text["source"], "terms": text["terms"],
            "langs": [lang for lang in ("en", "bo", "zh") if lang in langs],
            "english": next((kind for kind in ("ours", "human", "ai") if kind in english), None),
            **({"first": True} if file in FIRST else {}),
        }))
    return out


def helper():
    """Builds the program that reads the library as the app does."""
    crate = CACHE / "library"
    (crate / "src").mkdir(parents=True, exist_ok=True)
    (crate / "Cargo.toml").write_text(
        '[package]\nname = "library"\nversion = "0.0.0"\nedition = "2024"\n\n'
        f'[dependencies]\ntriveni = {{ path = {json.dumps(str(REPO))} }}\nserde_json = "1"\n\n[profile.dev]\nopt-level = 2\n'
    )
    shutil.copy(REPO / "Cargo.lock", crate / "Cargo.lock")
    (crate / "src/main.rs").write_text(HELPER)
    subprocess.run(["cargo", "build", "--quiet", "--manifest-path", crate / "Cargo.toml"], env=os.environ | {"CARGO_TARGET_DIR": str(CACHE / "target-build")}, check=True)
    return CACHE / "target-build/debug/library"


def packed(path, value):
    data = gzip.compress(json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode(), 9, mtime=0)
    path.write_bytes(data)
    return len(data)


def loops(text, sanskrit):
    """Whether an AI got stuck in this: the same words eight times running over
    300 letters, or next to nothing new in a passage far longer than its
    Sanskrit, and not because the Sanskrit does so too."""
    if len(text) < 300:
        return False
    fresh = lambda t: len(zlib.compress(t.encode(), 9)) / len(t.encode())
    if fresh(text) > 0.3:
        return False
    if any(len(m[0]) >= 300 for m in LOOP.finditer(sanskrit)):
        return False
    return any(len(m[0]) >= 300 for m in LOOP.finditer(text)) or (len(text) > 1500 and len(text) > 5 * len(sanskrit) and fresh(text) < 0.15)


def one(job):
    """Writes a text. Gives what was left out of it, and the sizes."""
    (program, site, words, file, record, count, work, verse, about, ids, labels, cleared, books) = job
    env = os.environ | {"TRIVENI_TRANSLATIONS": str(CACHE / f"translations-{os.getpid()}.sqlite"), "TRIVENI_LIBRARY": str(LIBRARY / "library.sqlite")}
    name = record["id"]
    pages, analysis = site / "data/pages" / name, words / "w" / name
    check = CACHE / "devanagari" / name
    check.mkdir(parents=True)
    pages.mkdir(parents=True)
    analysis.mkdir(parents=True)
    left, size, size_words, title, versions, parsed = [], 0, 0, "", {}, False
    with subprocess.Popen([program], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as run:
        run.stdin.write(f"{file}\t{count}\n")
        run.stdin.close()
        done = 0
        for line in run.stdout:
            page = json.loads(line)
            page["versions"] = [v for v in page["versions"] if v["kind"] != "human" or books]
            if file == RGVEDA:
                four([page])
            title = page["titleDeva"]
            shown = {}
            for v in page["versions"]:
                versions.setdefault(v["n"], {**v, "cells": None})
                cells = placed(v["cells"])
                if v["kind"].startswith("ai"):
                    for i, cell in cells.items():
                        sanskrit = " ".join(r["sa"] for r in page["rows"][i:i + cell.get("span", 1)])
                        if loops(cell["text"], sanskrit):
                            left.append((file, page["page"], page["rows"][i]["n"], v["name"], len(cell["text"]), len(sanskrit), cell["text"][:60].replace("\n", " "), cell["text"][-90:].replace("\n", " ")))
                            cells[i] = {"text": "", "loops": 1, **({"span": cell["span"]} if "span" in cell else {})}
                shown[str(v["n"])] = cells
            rows = [{"n": r["n"], "sa": r["sa"], "v": {n: cells[i] for n, cells in shown.items() if i in cells}} for i, r in enumerate(page["rows"])]
            size += packed(pages / f"{page['page']}.gz", {"label": page["label"], "rows": rows})
            # What the browser must make of it: compared by check.mjs
            packed(check / f"{page['page']}.gz", [r["deva"] for r in page["rows"]])
            each = [r["words"] for r in page["rows"]]
            if any(each):
                parsed = True
                size_words += packed(analysis / f"{page['page']}.gz", each)
            done += 1
    if run.returncode or done != count:
        raise RuntimeError(f"{file}: {done} of {count} pages, exit {run.returncode}")
    listed = []
    for v in versions.values():
        about_it = credit(v, ids.get(v["n"]), books)
        if v["kind"] == "human" and file == RGVEDA:
            v["by"] = next(f"{b['translator']}, {b['year'].replace('-', '–')}" for b in books if b["translator"] in v["by"])
        listed.append({"n": v["n"], "lang": v["lang"], "name": v["name"], "by": v["by"], "kind": KINDS[v["kind"]], **about_it})
    write(site / f"data/texts/{name}.json", {
        "id": name, "title": record["title"], "titleDeva": title, "author": record["author"], "shelf": record["shelf"], "category": record["category"],
        **{key: about.get(key) or "" for key in ("summary", "coverage", "edition", "etext", "source", "link", "scan")},
        "terms": record["terms"], "attribution": cleared["attribution"], "verse": bool(verse), "rows": record["rows"], "parsed": parsed,
        "versions": listed, "pages": labels,
    })
    return file, left, size, size_words


def start():
    """A copy of our translations for each process: the app opens it for writing."""
    with connect("translations.sqlite") as db, sqlite3.connect(CACHE / f"translations-{os.getpid()}.sqlite") as to:
        db.backup(to)


def dictionary(program, folder):
    """Monier-Williams in files of some 40 kB, and the first word of each."""
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    with connect("dictionary.sqlite") as db:
        folds = sorted(f for f, in db.execute("SELECT DISTINCT fold FROM entries") if f)
    done = subprocess.run([program, "dictionary"], input="\n".join(folds) + "\n", stdout=subprocess.PIPE, text=True, check=True)
    lines = done.stdout.splitlines()
    assert len(lines) == len(folds)
    firsts, part, weight, size = [], {}, 0, 0
    for line in [*lines, None]:
        if part and (line is None or weight > CHUNK * 3):
            size += packed(folder / f"{len(firsts)}.gz", part)
            firsts.append(next(iter(part)))
            part, weight = {}, 0
        if line:
            fold, entries = json.loads(line)
            part[fold] = entries
            weight += len(line.encode())
    write(folder / "index.json", firsts)
    return len(folds), len(firsts), size


def tibetan(folder):
    """The Tibetan dictionaries in files such as those of Monier-Williams: for a
    word, [which dictionary, [[head, senses], ...]] of each that has it. What they
    have is in words.gz: the first word of each file, the words that Hopkins or the
    Mahavyutpatti have, and those that only 84000 has."""
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    found, common = {}, set()
    # In the order in which the app shows them: SOURCES in src/tibetan.rs
    for book, name in enumerate(("hopkins", "84000", "mahavyutpatti")):
        with connect(f"{name}.sqlite") as db:
            for key, head, senses in db.execute("SELECT key, head, senses FROM entries ORDER BY id"):
                books = found.setdefault(key, [])
                if not books or books[-1][0] != book:
                    books.append([book, []])
                books[-1][1].append([head, zlib.decompress(senses).decode().splitlines()])
                if name != "84000":
                    common.add(key)
    keys = sorted(found)
    firsts, part, weight, size = [], {}, 0, 0
    for key in [*keys, None]:
        if part and (key is None or weight > CHUNK * 3):
            size += packed(folder / f"{len(firsts)}.gz", part)
            firsts.append(next(iter(part)))
            part, weight = {}, 0
        if key is not None:
            part[key] = found[key]
            weight += len(json.dumps(found[key], ensure_ascii=False).encode())
    size += packed(folder / "words.gz", {"firsts": firsts, "words": "\n".join(k for k in keys if k in common), "names": "\n".join(k for k in keys if k not in common)})
    return len(keys), len(firsts), size


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--tibetan", action="store_true")
    args.add_argument("--texts", type=pathlib.Path, default=pathlib.Path("~/Development/triveni-web").expanduser())
    args.add_argument("--words", type=pathlib.Path, default=pathlib.Path("~/Development/triveni-words").expanduser())
    args.add_argument("files", nargs="*")
    args = args.parse_args()
    if args.tibetan:
        print("Tibetan dictionaries: %d words in %d files, %.1f MB" % ((*(d := tibetan(args.words / "t"))[:2], d[2] / 1e6)))
        return
    program = helper()
    cleared = {text["file"]: text for text in table("texts.tsv")}
    books = printed()
    db = connect("library.sqlite")
    with connect("translations.sqlite") as ours:
        whole = {file for file, in ours.execute("SELECT file FROM texts WHERE filled >= ?", [WHOLE])}
        if unfinished := [file for file, in ours.execute("SELECT file FROM texts") if file not in whole]:
            sys.exit(f"translations of ours that are not finished would be shown: {unfinished}")
    records = dict(catalogue(db, cleared, whole, books))
    jobs = []
    for file, record in records.items():
        if args.files and file not in args.files:
            continue
        work, verse, about = db.execute("SELECT id, verse, about FROM works WHERE file = ?", [file]).fetchone()
        ids = {n: json.loads(info).get("id") for n, info in db.execute("SELECT n, about FROM versions WHERE work = ?", [work])}
        labels = [label for label, in db.execute("SELECT label FROM pages WHERE work = ? ORDER BY n", [work])]
        jobs.append((program, args.texts, args.words, file, record, len(labels), work, verse, json.loads(about), ids, labels, cleared[file], books.get(file, [])))
    for folder in (args.texts / "data", args.words / "w", CACHE / "devanagari"):
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
    (args.texts / "data/texts").mkdir()
    write(args.texts / "data/shelves.json", [{"id": i, "name": name} for i, name in db.execute("SELECT id, name FROM shelves ORDER BY id")], lines=True)
    write(args.texts / "data/catalogue.json", list(records.values()), lines=True)

    # The longest first, so that none is left alone at the end
    jobs.sort(key=lambda j: -j[4]["rows"])
    left, size, size_words, failed = [], 0, 0, []
    with multiprocessing.Pool(5, start) as pool:
        waiting = [(job[3], pool.apply_async(one, [job])) for job in jobs]
        for at, (file, result) in enumerate(waiting, 1):
            try:
                _, out, a, b = result.get()
            except Exception as error:
                failed.append(f"{file}: {error!r}")
                continue
            left += out
            size += a
            size_words += b
            if at % 200 == 0:
                print(f"{at} texts, {size / 1e6:.0f} MB and {size_words / 1e6:.0f} MB of words", flush=True)
    for copy in CACHE.glob("translations-*.sqlite*"):
        copy.unlink()
    (CACHE / "left-out.tsv").write_text("".join("\t".join(map(str, row)) + "\n" for row in left))
    print(f"{len(jobs) - len(failed)} texts, {size / 1e6:.1f} MB; words {size_words / 1e6:.1f} MB; {len(left)} passages left out")
    print("dictionary: %d words in %d files, %.1f MB" % ((*(d := dictionary(program, args.words / "d"))[:2], d[2] / 1e6)))
    print("Tibetan dictionaries: %d words in %d files, %.1f MB" % ((*(d := tibetan(args.words / "t"))[:2], d[2] / 1e6)))
    if failed:
        sys.exit("\n".join(["failed:", *failed]))


if __name__ == "__main__":
    main()
