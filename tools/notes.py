#!/usr/bin/env python3
"""Find what editors and typists added to the e-texts: headings, footnotes,
readings of manuscripts, remarks in English or German. Lines that are plainly in
such a language are found by clean.foreign; those that may be are judged by
Gemini, through agy.

    notes.py [NAME ...] [--limit N]    N requests at most
    notes.py --between                 the lines between those that go, after --write
    notes.py --write                   what was judged, into translations/clean/

A file there has, for each segment, the sum of its line and what goes: 1 for all
of it, or the words to take out. tools/library.py leaves those out. What was
judged is kept, so that it goes on where it was.
"""

import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import subprocess
import sys
import zlib

import clean
import headers
import library
import readings
from translate import ask

HERE = pathlib.Path(__file__).resolve().parent
CACHE = pathlib.Path(os.path.expanduser("~/.cache/triveni"))
JUDGED = CACHE / "clean/judged.jsonl"
MOST, LONG = 220, 900
FOOT = re.compile(r"\s*(?:\[\*?\d{1,4}\]|\(\d{1,4}\)|\*\d+|\d{1,4}[.)]?)\s+\S.*(?:[:\]]|—)(?:\s|$)|\s*(?:%|@\w{1,2}:|\[k:)")
# Notes that begin with a star, and the signs by which editors name manuscripts
SIGLA = re.compile(r"^\s*\[\*\d+\]\s*\S|\b(?:om|ins|subst|add|v\.l|em|corr|conj|cf|eds?|MSS?|mss?)\.(?:\s|$)|\b[A-Z][a-z]?\d?(?:[ ,.]+[A-Z][a-z]?\d?){2,}\b")
SYSTEM = """These are lines of digitised editions of Sanskrit works, in Roman letters. The editions mix the work with what their editors and typists added. Judge each numbered line:

text    it belongs to the work, or to a commentary in Sanskrit (or Prakrit, Tibetan, Hindi) that the edition contains: verse, prose, mantras, speakers' names, stage directions, chapter names, colophons, Sanskrit sources named in brackets, broken lines of a manuscript
added   all of it is an addition: a footnote, readings of manuscripts or editions with their sigla, a remark, a heading, translation or introduction in English, German or another Western language, bibliography, a page header, the typist's notes, a part of such a passage
cut     the line belongs to the work, but has an addition inside it or at its end

A heading in Sanskrit is text. Variants alone, such as "[155] M G: 'pyaśiṣṭaḥ" or "5 bhāsvara : nā.", are added. When in doubt, say text: losing words of the work is worse than keeping a note.

Lines marked "-" are there only to show the context. Answer with one line for each numbered line, in order, and nothing else:
12 text
13 added
14 cut <<the exact words to take out, copied letter by letter>>
Use << >> again for each further part. Do not use any tools."""


def segments_of(name):
    # The lines alone, kept, for the files have much more in them
    kept = CACHE / f"clean/lines/{name}"
    if not kept.exists():
        kept.parent.mkdir(parents=True, exist_ok=True)
        lines = [[s["segmentnr"], s["original"]] for s in library.load(CACHE / f"nexus/segments/{name}.json.gz") if s.get("original")]
        kept.write_bytes(zlib.compress(json.dumps(lines, ensure_ascii=False).encode(), 1))
    segments = [{"segmentnr": n, "original": line} for n, line in json.loads(zlib.decompress(kept.read_bytes()))]
    return segments[headers.length([s["original"] for s in segments]) :]


def look(name):
    """The lines of a text to be judged, with a line before those that stand
    alone: [segment, line, whether to judge it]."""
    try:
        segments = segments_of(name)
    except (OSError, ValueError):
        return name, []
    lines = clean.tex([s["original"].strip() for s in segments])
    kinds = []
    for line in lines:
        kind = clean.foreign(clean.line(line))
        kinds.append(1 if kind == 0 and (FOOT.match(line) or SIGLA.search(line)) else kind)
    # Short pieces inside a passage in English
    for i, kind in enumerate(kinds):
        if kind == 0 and 2 in kinds[max(0, i - 2) : i] and 2 in kinds[i + 1 : i + 3]:
            kinds[i] = 1
    out, last, seen = [], -9, set()
    for i, kind in enumerate(kinds):
        # A line that comes again is judged once
        if kind != 1 or lines[i] in seen:
            continue
        if last < i - 1 and i:
            out.append([segments[i - 1]["segmentnr"], lines[i - 1][-110:], False])
        out.append([segments[i]["segmentnr"], lines[i], True])
        seen.add(lines[i])
        last = i
    return name, out


def between(job):
    """The lines not yet judged, `done` being those that are, that lie between
    lines that go: parts of a long note in which no word is plainly foreign."""
    name, done = job
    file = HERE.parent / f"translations/clean/{name}.json"
    try:
        segments = segments_of(name)
    except (OSError, ValueError):
        return name, []
    lines = clean.tex([s["original"].strip() for s in segments])
    gone = clean.without_notes(segments, library.load(file) if file.exists() else {})[1]
    gone = [s["segmentnr"] in gone for s in segments]
    out, last = [], -9
    for i, s in enumerate(segments):
        if gone[i] or not clean.LETTER.search(lines[i]) or not (any(gone[max(0, i - 2) : i]) and any(gone[i + 1 : i + 3])):
            continue
        if s["segmentnr"] in done or is_plain(lines[i]):
            continue
        if last < i - 1 and i:
            out.append([segments[i - 1]["segmentnr"], lines[i - 1][-110:], False])
        out.append([s["segmentnr"], lines[i], True])
        last = i
    return name, out


def understood(answer, lines):
    """What is said of each line; None for one that was not answered well."""
    said = {int(n): (word, rest) for n, word, rest in re.findall(r"^\s*`?(\d+)[.:]?\s+(text|added|cut)\b(.*)$", answer, re.M)}
    out = []
    for n, line in enumerate(lines, 1):
        word, rest = said.get(n, (None, ""))
        if word == "cut":
            parts = [p.strip() for p in re.findall(r"<<(.+?)>>(?!>)", rest)]
            if not parts or not all(p in line for p in parts):
                out.append(None)
                continue
            out.append(parts)
        else:
            out.append({"text": 0, "added": 1}.get(word))
    return out


def judge(model, part):
    """Judge [(name, segment, line, whether to)], and give {(name, segment): verdict}."""
    found, todo = {}, part
    for _ in range(2):
        shown, asked, name = [], [], None
        for p in todo:
            if p[0] != name:
                name = p[0]
                shown.append(f"\n=== {re.sub(r'^SA_[A-Z0-9]+_|ilx_[a-z]+_', '', name)}")
            line = p[2] if len(p[2]) <= LONG else p[2][: LONG - 200] + " … " + p[2][-200:]
            if p[3]:
                asked.append(p)
            shown.append(f"{len(asked)}. {line}" if p[3] else f"- {line}")
        try:
            answer, usage = ask(model, SYSTEM + "\n" + "\n".join(shown))
        except (RuntimeError, subprocess.TimeoutExpired, json.JSONDecodeError) as e:
            print("asked again:", str(e)[:200], flush=True)
            continue
        for p, verdict in zip(asked, understood(answer, [p[2] for p in asked])):
            if verdict is not None:
                found[p[0], p[1]] = verdict
        todo = [p for p in todo if p[3] and (p[0], p[1]) not in found]
        if len(todo) < 0.03 * len(part):
            break
    return found


def judged():
    out = {}
    if JUDGED.exists():
        for line in JUDGED.read_text().rstrip("\n").split("\n"):
            name, seg, verdict = json.loads(line)
            out[name, seg] = verdict
    return out


def names():
    return sorted(e["filename"] for e in library.load(CACHE / "SA_files.json") if e["filename"] not in readings.TEXTS and e["filename"] not in library.DROPPED)


def by_lines(table):
    """A table as JSON, one entry to a line."""
    return "{\n" + ",\n".join(f"{json.dumps(k, ensure_ascii=False)}:{json.dumps(v, ensure_ascii=False, separators=(',', ':'))}" for k, v in table.items()) + "\n}\n"


def is_plain(line):
    """Whether a line has nothing but Sanskrit: no sigla, numbers before it or foreign words."""
    line = line.strip()
    if re.match(r"[\[(*]?\d", line) or re.search(r"\b[A-Z][A-Z\d]*\b|[\]:%*#}]|—|\d+[a-z]? *\)|[\"”]|\bp\.|,.*,.*,", line) or clean.foreign(line):
        return False
    return len(line) > 25 and len(re.findall(r"[āīūṛṣṇṃḥśṭḍñṅ]", line)) >= 3


def write(name, verdicts):
    """The file of a text: {segment: [sum of its line, 1 or the parts]}."""
    segments = segments_of(name)
    lines = {s["segmentnr"]: s["original"] for s in segments}
    same = {lines[seg].strip(): v for seg, v in verdicts.items() if seg in lines}
    verdicts = {seg: same[x.strip()] for seg, x in lines.items() if x.strip() in same}
    # A line of plain Sanskrit goes only in the midst of others that go
    order = [x["segmentnr"] for x in segments]
    gone = {seg for seg in order if verdicts.get(seg) == 1 or clean.foreign(clean.line(lines[seg])) == 2}
    for i, seg in enumerate(order):
        if verdicts.get(seg) == 1 and is_plain(lines[seg]) and not ({*order[max(0, i - 2) : i]} & gone and {*order[i + 1 : i + 3]} & gone):
            verdicts[seg] = 0
    # The numbers of what is quoted stay: "āpastambaḥ [1.3.26]"
    verdicts = {seg: [p for p in v if not re.fullmatch(r"[\[(]\d[\d.,;:/ab–-]*[\])]", p)] if isinstance(v, list) else v for seg, v in verdicts.items()}
    out = {seg.partition(":")[2]: [clean.total(lines[seg]), v] for seg, v in verdicts.items() if v and seg in lines}
    path = HERE.parent / f"translations/clean/{name}.json"
    if out:
        path.write_text(by_lines(out))
    else:
        path.unlink(missing_ok=True)
    return sum(v[1] == 1 for v in out.values()), sum(v[1] != 1 for v in out.values())


def main():
    p = argparse.ArgumentParser()
    p.add_argument("names", nargs="*")
    p.add_argument("--model", default="gemini-4-neon-medium")
    p.add_argument("--limit", type=int)
    p.add_argument("--jobs", type=int, default=10, help="requests at a time")
    p.add_argument("--dry", action="store_true")
    p.add_argument("--write", action="store_true")
    p.add_argument("--between", action="store_true")
    a = p.parse_args()
    done = judged()
    if a.write:
        by_text = collections.defaultdict(dict)
        for (name, seg), verdict in done.items():
            by_text[name][seg] = verdict
        (HERE.parent / "translations/clean").mkdir(exist_ok=True)
        with concurrent.futures.ProcessPoolExecutor(5) as pool:
            counts = list(pool.map(write, by_text, by_text.values(), chunksize=4))
        print(sum(c[0] for c in counts), "lines and parts of", sum(c[1] for c in counts), "in", sum(any(c) for c in counts), "texts")
        return
    kept = CACHE / "clean/to-judge.json"
    if a.between:
        by_text = collections.defaultdict(set)
        for name, seg in done:
            by_text[name].add(seg)
        with concurrent.futures.ProcessPoolExecutor(5) as pool:
            looked = list(pool.map(between, ((n, by_text[n]) for n in names()), chunksize=8))
    elif a.names or not kept.exists():
        with concurrent.futures.ProcessPoolExecutor(5) as pool:
            looked = list(pool.map(look, a.names or names(), chunksize=4))
        if not a.names:
            kept.write_text(json.dumps(looked, ensure_ascii=False))
    else:
        looked = json.loads(kept.read_text())
    lines = [(name, *line) for name, list_ in looked for line in list_ if not line[2] or (name, line[0]) not in done]
    # No context without its line
    lines = [x for x, after in zip(lines, [*lines[1:], None]) if x[3] or after and after[3] and after[0] == x[0]]
    parts, size = [[]], 0
    for x in lines:
        size += x[3] + len(x[2]) / 400
        if size > MOST and not (parts[-1] and not parts[-1][-1][3]):
            parts.append([])
            size = 0
        parts[-1].append(x)
    parts = [p for p in parts if p]
    print(sum(x[3] for x in lines), "lines to judge in", len(parts), "requests,", sum(len(x[2]) for x in lines) // 1000, "thousand letters", flush=True)
    if a.dry:
        return
    failures, parts = 0, parts[: a.limit]
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        jobs = [pool.submit(judge, a.model, part) for part in parts]
        for n, job in enumerate(concurrent.futures.as_completed(jobs), 1):
            found = job.result()
            failures = 0 if found else failures + 1
            with open(JUDGED, "a") as f:
                f.writelines(json.dumps([*key, verdict], ensure_ascii=False) + "\n" for key, verdict in found.items())
            if n % 10 == 0 or n == len(parts):
                print(n, "of", len(parts), collections.Counter("cut" if isinstance(v, list) else ("text", "added")[v] for v in found.values()), flush=True)
            if failures >= 8:
                pool.shutdown(wait=False, cancel_futures=True)
                sys.exit("Gemini does not answer; what was judged is kept")


if __name__ == "__main__":
    main()
