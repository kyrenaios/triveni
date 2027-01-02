#!/usr/bin/env python3
"""Build the library of Triveni: one SQLite file with every text, its
versions and its words.

    library.py OUT.sqlite [--cache DIR] [--only TEXT[,TEXT...]] [--jobs N]
    library.py LIBRARY.sqlite --update TEXT[,TEXT...]

DIR (~/.cache/triveni) holds what was downloaded; see README.md. A text is a
list of rows, made of the segments of DharmaNexus; each version fills the rows
it has something for. --update makes some texts anew in a library that is
there, as after a translation.
"""

import argparse
import collections
import difflib
import gzip
import hashlib
import json
import multiprocessing
import os
import pathlib
import re
import sqlite3
import sys
import unicodedata
import zlib

import chinese
import clean
import headers
import readings
import shelves
from translate import END, rows_of

HERE = pathlib.Path(__file__).resolve().parent
MOST_ROWS = 90
# To be raised when this program makes the texts otherwise than before
BUILDER = 2
# Mitrasamgraha's file, the texts it translates, and who translated them
HUMAN = [
    ("GE07mbh-ganguly", ["SA_GE07_mbh_%02d_u" % n for n in range(1, 19)], "K. M. Ganguli, 1883–1896"),
    ("GE07bhg", ["SA_GE07_bhg"], ""),
    ("GE07hv_conpu", ["SA_GE07_hv_conpu"], "M. N. Dutt, 1897"),
    ("GK16dkavy", ["SA_GK16_dkavy"], "S. K. Belvalkar, 1924"),
    ("GK19kaku", ["SA_GK19_kakumspu"], "M. R. Kale"),
    ("GK19meghd", ["SA_GK19_meghdk_u"], "M. R. Kale"),
    ("GK19ragh", ["SA_GK19_ragh"], "M. R. Kale"),
    ("GK19asvbc", ["SA_GK19_asvbc_1u"], "E. B. Cowell, 1894"),
    ("GK21sokss", ["SA_GK21_sokss"], "C. H. Tawney, 1880–1884"),
    ("GP10bhp", ["SA_GP10_bhp"], ""),
    ("GP12agp_bi_u", ["SA_GP12_agp_bi_u"], "N. Gangadharan"),
    ("GP12sivap", ["SA_GP12_sivap"], "J. L. Shastri"),
    ("GP12visnup", ["SA_GP12_visnup_u"], "H. H. Wilson, 1840"),
    ("GP12skp", ["SA_GP12_skp%s" % s for s in ("01u", "02u", "03u", "04u", "05u", "06u", "07u")], "G. V. Tagare"),
    ("GS38kautil", ["SA_GS38_kautil"], "R. Shamasastry, 1915"),
    ("GS40susruta", ["SA_GS40_susruta"], "K. L. Bhishagratna, 1907–1916"),
    ("GSD36manu", ["SA_GSD36_manu2p_u", "SA_GSD36_manu"], "G. Bühler, 1886"),
    ("GSD36manubhau", ["SA_GSD36_manubhau"], "G. Jha"),
    ("GSD36visnu", ["SA_GSD36_visnu", "SA_GSD36_visnu__u"], "J. Jolly, 1880"),
    ("GSD37apastd_u", ["SA_GSD37_apastd_u"], "uncertain translator, Bühler in the dataset but in later wording"),
    ("GSD37gautdh_u", ["SA_GSD37_gautdh_u"], "G. Bühler, 1879"),
    ("GSP27yogva", ["SA_GSP27_yogva"], "V. L. Mitra, 1891–1899"),
    ("GSP28tantrava", ["SA_GSP28_tantrava"], "G. Jha, 1924"),
    ("GSP29nyamanu", ["SA_GSP29_nyamanu"], "J. V. Bhattacharyya"),
    ("GSP30tantralu2", ["SA_GSP30_tantralu2"], "Singh"),
    ("GSP31iskamatu", ["SA_GSP31_iskamatu"], "H. H. Wilson"),
    ("GSP33jimuvi", ["SA_GSP33_jimuvi"], "Swamy"),
    ("GSP33vacbhamu", ["SA_GSP33_vacbhamu"], "Sastri and Raja, 1933"),
    ("GSP36sadha", ["SA_GSP36_sadha"], "E. B. Cowell and A. E. Gough, 1882"),
    ("GV00avs", ["SA_GV00_avs"], "R. T. H. Griffith, 1895"),
    ("GV00samavedu", ["SA_GV00_samavedu"], "R. T. H. Griffith, 1893"),
    ("GV01rvh", ["SA_GV01_rvh", "SA_GV01_rvh1-10u"], "R. T. H. Griffith, 1889–1892; in some verses also A. A. Macdonell, 1922, F. Max Müller, 1891, or H. Oldenberg, 1897"),
    ("GV03sb", ["SA_GV03_sb"], "J. Eggeling, 1882–1900"),
    ("GV05chupsau", ["SA_GV05_chupsau"], "G. Jha, 1942"),
    ("GVKyajurvedu", ["SA_GV_kyajurvedu"], "A. B. Keith, 1914"),
    ("GVsyajurvedu", ["SA_GV_syajurvedu"], "R. T. H. Griffith, 1899"),
    ("T04bsa047", ["SA_T04_bsa047"], "Sharma"),
    ("T04tat", ["SA_T04_tatpa"], "G. Jha, 1937"),
    ("T04tatpa", ["SA_T04_tatpa"], "G. Jha, 1937"),
    ("T06bsa018", ["SA_T06_bsa018"], "S. Anacker"),
    ("T06sthmavt1", ["SA_T06_sthmavt1"], "T. Stcherbatsky, 1936"),
    ("T06sthtvbh", ["SA_T06_sthtvbh"], "translator not known, after H. Jacobi’s German"),
    ("T06vasvvmsu", ["SA_T06_vasvvmsu"], "S. Anacker"),
    ("T06vmvkbh_u", ["SA_T06_vmvkbh_u"], "S. Anacker"),
    ("T07vakobhau", ["SA_T07_vakobhau"], "L. Pruden, after L. de La Vallée Poussin"),
    ("T07vakobhku", ["SA_T07_vakobhk"], "L. Pruden, after L. de La Vallée Poussin"),
    ("T09hjatm", ["SA_T09_hjatm"], "Speyer"),
    ("K10vimkn_u", ["SA_K10_vimkn_u"], "Robert A. F. Thurman, for 84000"),
]


# Texts whose translator was given wrongly before texts-3: a library that has them
# from before takes them in anew
CREDITED = {"SA_GK19_asvbc_1u", "SA_GV01_rvh1-10u", "SA_GV05_chupsau", "SA_T06_sthtvbh", "SA_K10_vimkn_u", "itihasa_ramayana"}

# Those translators whose books are old, though the list has no year
OLD = {"H. H. Wilson", "Speyer"}


def is_old(who):
    """Whether a printed translation is of 1930 or before, and may be passed
    on with the library."""
    years = [int(y) for y in re.findall(r"\b1[89]\d\d\b", who)]
    return who in OLD or bool(years) and max(years) <= 1930


def fixes(name):
    """What of ours goes into a text, in short: it changes with every
    correction, and tells whether a text in a library is behind."""
    all_ = hashlib.sha256(str(BUILDER).encode())
    for kind in ("aligned", "clean", "english", "sandhi", "stray", "words"):
        file = HERE.parent / f"translations/{kind}/{name}.json"
        if file.exists():
            all_.update(kind.encode() + file.read_bytes())
    if name in CREDITED:
        all_.update(b"credits of texts-3")
    return all_.hexdigest()[:16]


def terms():
    """The source of each text and the terms it may be passed on under."""
    rows = [line.split("\t") for line in (HERE.parent / "data/sources.tsv").read_text().splitlines()]
    return {r[0]: r[1:] for r in rows}


def letters(s):
    s = unicodedata.normalize("NFC", s.lower()).replace("ṁ", "ṃ")
    return re.sub(r"[^a-zāīūṛṝḷḹṃḥṅñṭḍṇśṣ]", "", s).replace("ṃ", "m")


# --- The parallels, sorted by text once and kept


def split_matches(job):
    """The matches of one MITRA-parallel file, by text: the segments, the
    text they are matched with, its place there, and its words."""
    source, folder = job
    by_text = collections.defaultdict(list)
    fixed = {}
    if pathlib.Path(source).stem == "sa-zh":
        with gzip.open(source, "rt") as f:
            fixed = {n: t for line in f for m in [json.loads(line)] for n, t in zip(m["par_segnr"], m["par_segtext"])}
        fixed, counts = chinese.mended(fixed)
        print("closing marks of the Chinese:", counts, flush=True)
    with gzip.open(source, "rt") as f:
        for line in f:
            m = json.loads(line)
            words = "".join(fixed[n] for n in m["par_segnr"]) if fixed else m["par_string"]
            first = m["par_segnr"][0]
            text, _, place = first.partition(":")
            text = re.sub(r"_\d+$", "", text) if text.startswith("ZH_") else text
            by_text[m["filename"]].append((m["root_segnr"], text, place, words))
    for text, matches in by_text.items():
        with gzip.open(folder / f"{text}.{pathlib.Path(source).stem}.json.gz", "wt") as f:
            json.dump(matches, f, ensure_ascii=False)
    return len(by_text)


# --- A text: its lines, rows and pages

# Texts of DharmaNexus that have no place here: a German translation of the
# Kathāratnākara without its Sanskrit
DROPPED = {"SA_GK21_karaka"}

NUMBERED = re.compile(r"^\s*(\d+[.,]\d+(?:[.,]\d+)*)([a-z]{0,2})([*@]\S*)?\s+(?=\S)")
# The number in a code in brackets: (AVŚ_10,8.33a), (KauśS_2,1[10].1)
BRACKETED = re.compile(r"^\s*[(\[]_?[^\W\d_a-z][^\W\d_]{0,10}_(\d+(?:[.,]\d+)+)([a-z]{0,2})(?:\[[\d.]+\](\.\d+)?[a-z]{0,2})?_?[)\]]\s*")
AFTER = re.compile(r"(?://|\|\||॥)\s*(?:[^\s/|\d]*[_ ])?\(?(\d+(?:[.,]\d+)*)[a-z*]{0,2}\)?\s*(?://|\|\||॥)?\s*$")
HEADED = re.compile(r"^\s*[A-Z]\w{1,12}(?:_|\s*[\x15§]\s*)(\d+(?:\.\d+)*):?\s+")
LEGEND = re.compile(r"^\s*(\{\w+\}|.*\*{6,}|The four padas|4: //)")


SEEN = re.compile(r"[^\W_]|…")


def tidy(text):
    text = clean.line(text)
    text = re.sub(r"[$&%#\x00-\x1f]", " ", text)
    text = re.sub(r"\s*\((?:\w+,\s*)?Vaidya\s*\d+\)", "", text)
    text = re.sub(r"\s+", " ", text).strip()
    return re.sub(r"^(?:/|\|)\s+(?=\w)", "", text)


def plain(ref):
    return ".".join(str(int(p)) for p in re.split("[.,]", ref))


def layout(segments, matches):
    """The rows: {ref, lines, segs}, the first of the segments' indexes."""
    texts = [s["original"] for s in segments]
    n = max(1, len(texts))
    coded = sum(bool(BRACKETED.match(t)) for t in texts) > 0.3 * n
    if coded:
        texts = [BRACKETED.sub(lambda m: f"{m[1]}{m[3] or ''}{m[2]} ", t) for t in texts]
    numbered = [NUMBERED.match(t) for t in texts]
    after = [AFTER.search(t) for t in texts]
    rows = []
    if coded or sum(map(bool, numbered)) > 0.4 * n:
        last = None
        for i, (text, m) in enumerate(zip(texts, numbered)):
            if m and m[3]:
                continue  # A passage the edition rejects, from its apparatus
            ref = plain(m[1]) if m else None
            line = tidy(text[m.end() :] if m else text)
            if not SEEN.search(line):
                continue
            if rows and ref is not None and ref == last or (rows and not m and last):
                rows[-1]["lines"].append(line)
                rows[-1]["segs"].append(i)
            else:
                rows.append({"ref": ref or "", "lines": [line], "segs": [i]})
            last = ref or last
        return rows, True
    if sum(map(bool, after)) > 0.2 * n:
        row = None
        for i, (text, m) in enumerate(zip(texts, after)):
            if i < 40 and LEGEND.match(text):
                continue
            line = tidy(text[: m.start()] + "//" if m else text)
            if not SEEN.search(line) and not (row and m):
                continue
            if row is None:
                row = {"ref": "", "lines": [], "segs": []}
                rows.append(row)
            if SEEN.search(line):
                row["lines"].append(line)
            row["segs"].append(i)
            if m:
                row["ref"] = plain(m[1])
            if m or re.search(r"(//|\|\||॥)\s*$", text) or len(row["lines"]) >= 12:
                row = None
        return [r for r in rows if r["lines"]], True
    ended = sum(bool(END.search(t)) for t in texts) / n
    place = {s["segmentnr"]: i for i, s in enumerate(segments)}
    chapter = ""
    for r in rows_of(segments, [m[0] for m in matches if len(m[0]) > 1], 1500 if ended > 0.02 else 500):
        at = [place[s] for s in r["segs"]]
        head = next((h[1] for h in (HEADED.match(texts[i]) for i in at) if h), None)
        text = tidy(re.sub(HEADED, "", r["sa"]))
        m = AFTER.search(text)
        if SEEN.search(text):
            rows.append({"ref": head or "", "lines": [text], "segs": at, "after": plain(m[1]) if m else ""})
        chapter = head or chapter
    return rows, False


def paginate(rows, verse):
    """Where the pages start and end, with their names: the chapters, in parts
    where they are long."""
    chapters = []
    for i, row in enumerate(rows):
        ref = row["ref"]
        here = ref.rpartition(".")[0] if "." in ref else (ref if not verse else "")
        if i == 0:
            chapters.append([0, here])
        elif here and here != chapters[-1][1]:
            if not chapters[-1][1] and i - chapters[-1][0] < 4:
                chapters[-1][1] = here
            else:
                chapters.append([i, here])
    out = []
    ends = [c[0] for c in chapters[1:]] + [len(rows)]
    for (start, name), end in zip(chapters, ends):
        parts = 1 if end - start <= MOST_ROWS * 1.5 else -(-(end - start) // MOST_ROWS)
        cuts = [start + (end - start) * k // parts for k in range(parts + 1)]
        for k, (a, b) in enumerate(zip(cuts, cuts[1:]), 1):
            if name:
                out.append((a, b, name if parts == 1 else f"{name} · part {k}"))
            else:
                out.append((a, b, f"{a + 1}–{b}"))
    return out


def with_sandhi(segments, places):
    """Write words with the sandhi that they lack, by tools/sandhi.py, and keep
    what the edition has as another reading."""
    of = collections.defaultdict(list)
    for d in places:
        if d["now"]:
            of[d["seg"]].append(d)
    for s in segments:
        words = s["original"].split(" ")
        # A word may change at both ends, so what is together is one reading
        full = [k for k, w in enumerate(words) if w.strip()]
        runs = []
        for d in sorted(of.get(s["segmentnr"], []), key=lambda d: d["at"]):
            if " ".join(words[k] for k in full[d["at"] : d["at"] + 2]) != d["was"]:
                continue
            if runs and runs[-1][-1]["at"] + 1 == d["at"]:
                runs[-1].append(d)
            else:
                runs.append([d])
        found = []
        for run in reversed(runs):
            now = run[0]["now"].split()
            for d in run[1:]:
                # The word that both have: its start as the one before made it,
                # its end as this one does
                shared, (x, *rest) = d["was"].split()[0], d["now"].split()
                head = now.pop()
                k = min(4, len(shared) // 2)
                at = head.rfind(shared[1:1 + k])
                now += [head[:at] + x[x.find(shared[1:1 + k]) :] if at >= 0 and shared[1:1 + k] in x else head, *(rest or [])]
            places_ = full[run[0]["at"] : run[-1]["at"] + 2]
            was = " ".join(words[k] for k in places_)
            words[places_[0] : places_[-1] + 1] = now
            found.append((" ".join(now).strip(",;/ "), was.strip(",;/ ")))
        if found:
            s["original"] = " ".join(words)
            s["readings"] = [*s.get("readings", []), *reversed(found)]


def cells(units, rows, of_segment, joined=" "):
    """What a version has for each row. A unit goes to the row of its first
    segment; the other rows it covers get "", for "as above"."""
    out = [None] * len(rows)
    for segs, text in units:
        at = sorted({of_segment[s] for s in segs if s in of_segment})
        if not at or not text or not text.strip():
            continue
        first = at[0]
        out[first] = f"{out[first]}{joined}{text.strip()}" if out[first] else text.strip()
        for i in at[1:]:
            if out[i] is None and i - first < 12:
                out[i] = ""
    return out


def human(pairs, segments):
    """Match pairs of Sanskrit and English to the segments, by the letters
    the Sanskrit starts with, as written or with its sandhi undone."""
    written = [letters(NUMBERED.sub("", s["original"])) for s in segments]
    undone = [letters("".join(w["unsandhied"] for w in s["full_analysis"])) for s in segments]
    starts = collections.defaultdict(list)
    for i, forms in enumerate(zip(written, undone)):
        for form in set(forms):
            if len(form) >= 8:
                starts[form[:12]].append(i)
    units, last, missed = [], 0, 0
    for sanskrit, english in pairs:
        want = letters(sanskrit)
        found = starts.get(want[:12], [])
        if not found or not english.strip():
            missed += bool(english.strip())
            continue
        ahead = [i for i in found if i >= last]
        at = ahead[0] if ahead and ahead[0] - last < 3000 else min(found, key=lambda i: abs(i - last))
        segs, length = [], 0
        while at + len(segs) < len(segments) and (not segs or length < 0.85 * len(want)) and len(segs) < 24:
            k = at + len(segs)
            segs.append(segments[k]["segmentnr"])
            length += len(undone[k] or written[k])
        # The same start is not enough: many verses open alike
        k = at + len(segs)
        size = min(len(want), 80)
        alike = max(difflib.SequenceMatcher(None, want[:size], "".join(form[at:k])[:size], autojunk=False).ratio() for form in (written, undone))
        if alike < 0.75:
            missed += 1
            continue
        last = k
        units.append((segs, english))
    return units, missed


def pack(value):
    return zlib.compress(json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode(), 6)


def load(path):
    with open(path, "rb") as f:
        data = f.read()
    return json.loads(gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data)


def tibetan(wylie):
    global CONVERTER
    try:
        return CONVERTER.toUnicode(wylie)
    except NameError:
        sys.path.append(str(HERE / "vendor"))
        import pyewts

        CONVERTER = pyewts.pyewts()
        return CONVERTER.toUnicode(wylie)


def build(job):
    """Everything of one text, ready to store."""
    name, cache, pairs, corrections = job
    aligned = collections.defaultdict(list)
    if (HERE.parent / f"translations/aligned/{name}.json").exists():
        for unit in load(HERE.parent / f"translations/aligned/{name}.json"):
            aligned[unit["text"]].append(unit)
    try:
        segments = load(cache / f"nexus/segments/{name}.json.gz")
    except (OSError, ValueError) as e:
        return name, None, f"{type(e).__name__}: {e}"
    segments = [s for s in segments if s.get("original")]
    stray = HERE.parent / f"translations/stray/{name}.json"
    if stray.exists():
        added = {(d["seg"], d["line"]) for d in load(stray)}
        segments = [s for s in segments if (s["segmentnr"], s["original"].strip()) not in added]
    # The catalogue card of Muktabodha is no part of the work
    card = headers.length([s["original"] for s in segments])
    carded, segments = {s["segmentnr"] for s in segments[:card]}, segments[card:]
    if name in readings.TEXTS:
        segments = readings.clean(segments)
    else:
        notes = HERE.parent / f"translations/clean/{name}.json"
        segments, gone = clean.without_notes(segments, load(notes) if notes.exists() else {})
        carded |= gone
    regular = HERE.parent / f"translations/sandhi/{name}.json"
    if regular.exists():
        with_sandhi(segments, load(regular))
    matches = []
    for file in sorted((cache / "matches").glob(f"{name}.sa-*.json.gz")):
        matches += load(file)
    rows, verse = layout(segments, matches)
    readings.lines(rows) if name in readings.TEXTS else None
    if not rows:
        return name, None, "no rows"
    of_segment = {segments[i]["segmentnr"]: n for n, r in enumerate(rows) for i in r["segs"]}
    pages = paginate(rows, verse)

    versions = []
    for who, list_ in pairs:
        units, missed = human(list_, segments)
        body = cells(units, rows, of_segment)
        if len(units) >= 10 and sum(c is not None for c in body) > 0.1 * len(rows):
            versions.append(("en", "English, " + (who.split(",")[0] or "translator not named"), who, body, {"kind": "human", "missed": missed}))
    for file in sorted((cache / "nexus/translations").glob(f"*~{name}.json.gz")):
        model = file.name.partition("~")[0]
        try:
            units = load(file)
        except (OSError, ValueError):
            continue
        ours = HERE.parent / f"translations/english/{name}.json"
        shorter = load(ours).get(model, {}) if ours.exists() else {}
        for u in units if carded else []:
            if carded & set(u["segs"]) and not carded >= set(u["segs"]):
                # What stands for the lines that are left, by tools/notes.py
                was = shorter.get(u["segs"][0].partition(":")[2])
                u["en"] = clean.taken_out(u["en"], was[1]) if was and was[0] == clean.total(u["en"]) else headers.without(u["en"])
        versions.append(("en", "English, DharmaNexus", model, cells([(u["segs"], clean.english(u["en"]) if u["en"] else u["en"]) for u in units], rows, of_segment), {"kind": "ai-nexus"}))
    parallel = collections.defaultdict(list)
    for segs, text, place, words in matches:
        parallel[text].append((segs, place, words))
    for text, units in sorted(parallel.items(), key=lambda p: -len(p[1])):
        covered = len({s for u in units for s in u[0]}) / len(segments)
        if covered < 0.08 or sum(v[0] == text[:2].lower() for v in versions) >= 10:
            continue
        lang = "bo" if text.startswith("BO_") else "zh"
        number = re.match(r"ZH_T\d+_0*(\d+)", text)
        if name.startswith("SA_K") and number and 1505 <= int(number[1]) <= 1850:
            continue  # A commentary that quotes the sutra
        body = cells([(u[0], u[2]) for u in units], rows, of_segment, " " if lang == "bo" else "")
        for unit in aligned.get(text, []):
            # By tools/realign.py: a part of its own for each row
            at = of_segment.get(unit["segs"][0])
            if at is not None:
                body[at] = unit["zh"] or None
        if lang == "bo":
            body = [c and [c, tibetan(c)] for c in body]
        versions.append((lang, text, "", body, {"kind": "edition"}))

    def other(row):
        """What another edition reads, if there is anything."""
        found = [pair for i in row["segs"] for pair in segments[i].get("readings", [])]
        return [readings.brief(found)] if found else []

    fixed = {}
    for c in corrections:
        fixed.setdefault(c["seg"], []).append(c)
    first = segments[0].get("archive_page_link")
    pages_out = []
    for start, end, label in pages:
        part = rows[start:end]
        shown = [[r["ref"], "\n".join(r["lines"]), segments[r["segs"][0]]["segmentnr"].partition(":")[2], *other(r)] for r in part]
        words = []
        for r in part:
            row = []
            for i in r["segs"]:
                analysis = [[w["unsandhied"], w["lemma"], w["tag"]] for w in segments[i]["full_analysis"] if w["unsandhied"]]
                for c in fixed.get(segments[i]["segmentnr"], []):
                    k = c["at"]
                    if [w[0] for w in analysis[k : k + len(c["was"])]] == c["was"]:
                        analysis[k : k + len(c["was"])] = [w + ["checked"] for w in c["words"]]
                row += analysis
            words.append(row)
        pages_out.append((label, len(part), pack(shown), pack(words), [pack(v[3][start:end]) if any(c is not None for c in v[3][start:end]) else None for v in versions]))
    versions = [(lang, title, by, sum(c is not None for c in body) / len(rows), info) for lang, title, by, body, info in versions]
    return name, {"rows": len(rows), "verse": verse, "scan": first, "versions": versions, "pages": pages_out}, ""


# --- The catalogue


def field(name, meta):
    m = re.search(rf"\*\*{re.escape(name)}[^*]*:\*\* *([^\n]+)", meta)
    return re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", m[1]).replace("\\_", "_").strip() if m else ""


def describe(entry):
    meta = entry.get("raw_metadata", "")
    contents = meta.partition("## Contents")[2].partition("\n## ")[0]
    prose = [p for p in contents.split("\n\n") if p.strip() and not p.strip().startswith(("**", "_", "-"))]
    title = entry.get("uniformtitle") or entry["displayName"]
    author = entry.get("author") or ""
    return {
        "title": title,
        "author": author if isinstance(author, str) else ", ".join(author),
        "summary": re.sub(r"[*_\\]", "", " ".join(prose)).strip(),
        "coverage": field("Coverage", contents),
        "edition": field("Edition used", meta),
        "etext": field("E-text", meta),
        "source": field("Source", meta),
        "link": field("Link", meta),
        "from": entry.get("not_before"),
        "to": entry.get("not_after"),
    }


SCHEMA = """
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
CREATE TABLE works(id INTEGER PRIMARY KEY, file TEXT UNIQUE, shelf INTEGER, category TEXT, author TEXT, title TEXT, rows INTEGER, verse INTEGER, parsed INTEGER, about TEXT);
CREATE TABLE versions(work INTEGER, n INTEGER, lang TEXT, name TEXT, by TEXT, kind TEXT, filled REAL, about TEXT, PRIMARY KEY(work, n)) WITHOUT ROWID;
CREATE TABLE pages(work INTEGER, n INTEGER, label TEXT, rows INTEGER, sanskrit BLOB, words BLOB, PRIMARY KEY(work, n));
CREATE TABLE bodies(work INTEGER, page INTEGER, version INTEGER, body BLOB, PRIMARY KEY(work, page, version));
"""


def chinese_names(cache):
    """Taisho number to title and translator."""
    names = {}
    # The part of it that is needed, which tools/publish.py makes
    if (cache / "zh/names.json").exists():
        return load(cache / "zh/names.json")
    for e in load(cache / "zh/ZH_files.json"):
        text = re.sub(r"_\d+$", "", e["filename"])
        if text not in names:
            names[text] = (e["displayName"], field("Byline", e.get("raw_metadata", "")), e.get("not_before"), e.get("not_after"))
    return names


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out")
    p.add_argument("--cache", default=os.path.expanduser("~/.cache/triveni"))
    p.add_argument("--only")
    p.add_argument("--update")
    p.add_argument("--old-only", action="store_true", help="no printed translation of after 1930")
    p.add_argument("--jobs", type=int, default=min(6, os.cpu_count() or 2))
    a = p.parse_args()
    cache = pathlib.Path(a.cache)
    folder = cache / "matches"
    if not folder.exists():
        part = cache / "matches.part"
        part.mkdir(exist_ok=True)
        with multiprocessing.Pool(2) as pool:
            print("matches of", pool.map(split_matches, [(str(cache / f"mitra/{f}.gz"), part) for f in ("sa-bo", "sa-zh")]), "texts", flush=True)
        part.rename(folder)
    entries = load(cache / "SA_files.json")
    if a.only:
        wanted = a.only.split(",")
        entries = [e for e in entries if e["filename"] in wanted]
    order = {e["filename"]: (i, e) for i, e in enumerate(entries, 1)}
    if a.update:
        wanted = a.update.split(",")
        entries = [order[name][1] for name in wanted]
    taisho = chinese_names(cache)
    pairs = collections.defaultdict(list)
    data = cache / "mitra/mitrasamgraha-dataset/data"
    for stem, texts, who in HUMAN:
        if a.old_only and not is_old(who):
            continue
        list_ = []
        for file in sorted(data.glob(f"train/*/{stem}.tsv")) + sorted(data.glob(f"*/{stem}_*.tsv")) + sorted(data.glob(f"train/*/{stem}_train.tsv")):
            for line in open(file):
                s, _, e = line.rstrip("\n").partition("\t")
                list_.append((s, e))
        for text in texts:
            if list_:
                pairs[text].append((who, list_))
    corrections = {f.stem: load(f) for f in (HERE.parent / "translations/words").glob("*.json")}

    out = pathlib.Path(a.out)
    if a.update:
        # In one transaction: the library stays whole if this stops
        db = sqlite3.connect(f"file:{out}?mode=rw", uri=True)
        # Nothing is written before the end, so that the app can read meanwhile
        db.execute("PRAGMA cache_spill=OFF")
        for name in wanted:
            was = db.execute("SELECT id FROM works WHERE file = ?", (name,)).fetchone()
            if was:
                order[name] = (was[0], order[name][1])
            db.execute("DELETE FROM works WHERE file = ?", (name,))
            for table in ("versions", "pages", "bodies"):
                db.execute(f"DELETE FROM {table} WHERE work = ?", (order[name][0],))
    else:
        part = out.with_suffix(".part")
        part.unlink(missing_ok=True)
        db = sqlite3.connect(part)
        db.executescript("PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF;" + SCHEMA)
    shelves.write(db)
    db.execute("CREATE TABLE IF NOT EXISTS made(file TEXT PRIMARY KEY, fixes TEXT)")
    allowed = terms()
    failed, stats = [], collections.Counter()
    entries = [e for e in entries if e["filename"] not in DROPPED]
    jobs = [(e["filename"], cache, pairs.get(e["filename"], []), corrections.get(e["filename"], [])) for e in entries]
    with multiprocessing.Pool(a.jobs, maxtasksperchild=40) as pool:
        for name, text, error in pool.imap_unordered(build, jobs, chunksize=1):
            if text is None:
                failed.append(f"{name}: {error}")
                continue
            work, entry = order[name]
            about = describe(entry)
            about["scan"] = text["scan"]
            about["terms"] = allowed.get(name, ["", "0", ""])[2]
            db.execute("INSERT OR REPLACE INTO made VALUES (?,?)", (name, fixes(name)))
            if name in readings.TEXTS:
                about["other"] = readings.TEXTS[name]
            elif (HERE.parent / f"translations/sandhi/{name}.json").exists():
                about["other"] = "The edition"
            db.execute(
                "INSERT INTO works VALUES (?,?,?,?,?,?,?,?,?,?)",
                (work, name, *shelves.place(name, about["title"]), about["author"], about["title"], text["rows"], text["verse"], 1, json.dumps(about, ensure_ascii=False)),
            )
            for n, (lang, title, by, filled, info) in enumerate(text["versions"], 1):
                if lang == "zh":
                    known = taisho.get(title)
                    number = re.sub(r"^ZH_T\d+_0*", "T", title)
                    info["id"], title = title, f"Chinese, {number}"
                    if known:
                        by = " · ".join(x for x in (known[0], known[1], str(known[2] or "")) if x)
                elif lang == "bo":
                    info["id"], title = title, "Tibetan, " + re.sub(r"^BO_\w+?_D0*", "D", title)
                db.execute("INSERT INTO versions VALUES (?,?,?,?,?,?,?,?)", (work, n, lang, title, by, info["kind"], filled, json.dumps(info, ensure_ascii=False)))
                stats[info["kind"] if lang == "en" else lang] += 1
            for n, (label, rows, sanskrit, words, bodies) in enumerate(text["pages"]):
                db.execute("INSERT INTO pages VALUES (?,?,?,?,?,?)", (work, n, label, rows, sanskrit, words))
                db.executemany("INSERT INTO bodies VALUES (?,?,?,?)", [(work, n, v, b) for v, b in enumerate(bodies, 1) if b])
            stats["texts"] += 1
            stats["rows"] += text["rows"]
            if stats["texts"] % 250 == 0:
                print(dict(stats), flush=True)
    if a.update and failed:
        db.rollback()
        sys.exit("nothing was changed: " + "; ".join(failed))
    if not a.only and not a.update:
        import ramayana

        stats["rows"] += ramayana.add(db, cache, len(order) + 1, shelves.place("itihasa_ramayana")[0], pack)
    if not a.update:
        db.execute("INSERT INTO meta VALUES ('nexus', ?)", ((cache / "nexus/COMMIT").read_text().strip(),))
        db.execute("CREATE INDEX works_shelf ON works(shelf, category, id)")
    db.commit()
    db.close()
    if not a.update:
        part.replace(out)
    print(dict(stats))
    print(len(failed), "left out", *failed[:20], sep="\n  ")


if __name__ == "__main__":
    main()
