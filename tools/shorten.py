#!/usr/bin/env python3
"""Shorten the translations that stand partly for lines that are gone.

DharmaNexus translated the e-texts with the notes of their editors. Where a unit
covers lines of the work and lines that tools/clean.py takes out, Gemini says
which of its English is of the latter. It can only take words out: an answer
that names words which are not there is not used.

    shorten.py [--limit N] [--dry]
    shorten.py --write                 into translations/english/

A file there has, for each model and the first segment of a unit, the sum of its
English and where the words to take out stand in it: [[start, length]]. Run it after notes.py --write.
"""

import argparse
import collections
import concurrent.futures
import difflib
import itertools
import json
import pathlib
import re
import subprocess
import sys

import clean
import library
import readings
from notes import CACHE, by_lines, names, segments_of
from translate import ask

HERE = pathlib.Path(__file__).resolve().parent
KEPT = CACHE / "clean/shortened.jsonl"
MOST = 36000
COMMON = set("the of and to in is an that this it by for with as on be or not from he his are was".split())
SYSTEM = """An English translation was made of digitised Sanskrit works together with the notes, readings and headings that their editors had added. Those additions have now been removed from the Sanskrit. Remove what translates or repeats them from the English too.

For each numbered unit you get the Sanskrit that is left (KEPT), what was removed (GONE), and the English of both. Say which parts of the English belong to what was removed:

=       none of it: all of the English belongs to what was kept
0       all of it
<<the exact words to take out, copied letter by letter>>    use << >> again for each further part; for a long part give its first and last five words or so with .... between them

When in doubt, leave the words in. Answer with one line for each unit and nothing else, such as:
[1] =
[2] <<[*581] Text: śṛtvā.>> <<(MS. B omits)>>
[3] 0
[4] <<The first edition was printed .... in the library at Madras.>>
Do not use any tools."""


def mixed(name):
    """The units of a text to be shortened: [model, first segment, sum, kept, gone, English]."""
    try:
        segments = segments_of(name)
    except (OSError, ValueError):
        return name, []
    file = HERE.parent / f"translations/clean/{name}.json"
    judged = library.load(file) if file.exists() else {}
    before = {s["segmentnr"]: s["original"].strip() for s in segments}
    left, gone = clean.without_notes(segments, judged)
    after = {s["segmentnr"]: s["original"].strip() for s in left}
    out = []
    for path in sorted((CACHE / "nexus/translations").glob(f"*~{name}.json.gz")) if gone else []:
        try:
            units = library.load(path)
        except (OSError, ValueError):
            continue
        for u in units:
            here = [s for s in u["segs"] if s in before]
            if u["en"] and gone & set(here) and not gone >= set(here):
                out.append([path.name.partition("~")[0], u["segs"][0].partition(":")[2], clean.total(u["en"]), " ".join(after[s] for s in here if s in after), " / ".join(before[s] for s in here if s in gone), u["en"].strip()])
    return name, out


def words(text):
    return {w for w in re.findall(r"\w+", text.lower()) if len(w) > 1 and w not in COMMON}


def shows(unit):
    """Whether the English has any word of the lines that are gone."""
    return bool((words(unit[4]) - words(unit[3])) & words(unit[5]))


def without(english, answer):
    """The English without the parts that the answer names; None if they are not there."""
    if answer in ("=", "0"):
        return english if answer == "=" else ""
    parts = re.findall(r"<<(.+?)>>(?!>)", answer)
    for part in parts:
        first, dots, last = part.strip().partition("....")
        at = english.find(first.strip())
        end = english.find(last.strip(), at + len(first.strip())) if dots else at
        if at < 0 or end < 0:
            return None
        english = english[:at] + " " + english[end + len((last if dots else first).strip()) :]
    return " ".join(english.split()) if parts else None


def places(english, short):
    """Where the words stand that are taken out, [[start, length]], so that the
    files have nothing of the translations in them; None if it cannot be said."""
    english = " ".join(english.split())
    for pattern in (r"\w+|\s+|[^\w\s]", r"(?s)."):
        a, b = re.findall(pattern, english), re.findall(pattern, short)
        starts = [0, *itertools.accumulate(map(len, a))]
        ops = difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes()
        out = [[starts[i], starts[j] - starts[i]] for _, i, j, _, _ in (o for o in ops if o[0] != "equal") if j > i]
        if clean.taken_out(english, out) == short:
            return out
    out = fewest(english, short)
    return out if out is not None and clean.taken_out(english, out) == short else None


def fewest(a, b):
    """The same where words that come again make it uncertain: the fewest
    places that give `b`, each of which leaves a space."""
    first = (0, 0, False)
    before, todo = {first: None}, collections.deque([first])
    done = set()
    while todo and len(done) < 3_000_000:
        at = todo.popleft()
        if at in done:
            continue
        done.add(at)
        i, j, cut = at
        if i == len(a) and j == len(b):
            out, end = [], None
            while at:
                was = before[at]
                if at[2] and end is None:
                    end = at[0]
                if at[2] and (was is None or not was[2]):
                    out.append([was[0], end - was[0]])
                    end = None
                at = was
            return out[::-1]
        # A space counts once, and not at the ends
        space = j + 1 if 0 < j < len(b) and b[j] == " " else j if j in (0, len(b)) or b[j - 1] == " " else None
        steps = []
        if i < len(a):
            if a[i] == " ":
                steps.append(((i + 1, space, False), 0) if space is not None else None)
            elif j < len(b) and a[i] == b[j]:
                steps.append(((i + 1, j + 1, False), 0))
            steps.append(((i + 1, j, True), 0) if cut else ((i + 1, space, True), 1) if space is not None else None)
        for step in steps:
            if step and step[0] not in done:
                (todo.append if step[1] else todo.appendleft)(step[0])
                before[step[0]] = at
    return None


def placed(job):
    """What is kept of a text's answers: {model: {segment: [sum, places]}}."""
    name, models = job
    out = {}
    for model, answers in models.items():
        for u in library.load(CACHE / f"nexus/translations/{model}~{name}.json.gz"):
            segment = u["segs"][0].partition(":")[2]
            total, short = answers.get(segment, (None, None))
            if u["en"] and total == clean.total(u["en"]):
                where = places(u["en"], short)
                if where is None:
                    print("not to be said by places:", name, segment, flush=True)
                else:
                    out.setdefault(model, {})[segment] = [total, where]
    return name, out


def shorten(model, part):
    found, todo = {}, part
    for _ in range(2):
        shown = [f"[{n}]\nKEPT: {kept}\nGONE: {gone}\nENGLISH: {' '.join(en.split())}" for n, (_, _, _, _, kept, gone, en) in enumerate(todo, 1)]
        try:
            answer, _ = ask(model, SYSTEM + "\n\n" + "\n\n".join(shown))
        except (RuntimeError, subprocess.TimeoutExpired, json.JSONDecodeError) as e:
            print("asked again:", str(e)[:200], flush=True)
            continue
        for n, said in re.findall(r"^\s*\[(\d+)\]\s*(.+?)\s*$", answer, re.M):
            if not 1 <= int(n) <= len(todo):
                continue
            unit = todo[int(n) - 1]
            short = without(" ".join(unit[6].split()), said)
            if short is not None:
                found[tuple(unit[:4])] = short
        todo = [u for u in todo if tuple(u[:4]) not in found]
        if len(todo) < 0.05 * len(part):
            break
    return found


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--model", default="gemini-4-neon-medium")
    p.add_argument("--limit", type=int)
    p.add_argument("--jobs", type=int, default=10, help="requests at a time")
    p.add_argument("--dry", action="store_true")
    p.add_argument("--write", action="store_true")
    a = p.parse_args()
    done = {}
    for line in KEPT.read_text().split("\n") if KEPT.exists() else []:
        if not line:
            continue
        *key, short = json.loads(line)
        done[tuple(key)] = short
    folder = HERE.parent / "translations/english"
    if a.write:
        texts = collections.defaultdict(lambda: collections.defaultdict(dict))
        for (name, model, segment, total), short in done.items():
            texts[name][model][segment] = [total, short]
        folder.mkdir(exist_ok=True)
        for old in folder.glob("SA_*.json"):
            old.unlink()
        with concurrent.futures.ProcessPoolExecutor(5) as pool:
            placed_ = [x for x in pool.map(placed, [(n, {m: dict(u) for m, u in t.items()}) for n, t in texts.items()], chunksize=4) if x[1]]
        for name, models in placed_:
            (folder / f"{name}.json").write_text("{\n" + ",\n".join(f'"{model}":{by_lines(units).strip()}' for model, units in models.items()) + "\n}\n")
        print(sum(len(u) for _, m in placed_ for u in m.values()), "of", len(done), "answers kept, for", len(placed_), "texts")
        return
    todo = [n for n in names() if n not in readings.TEXTS]
    with concurrent.futures.ProcessPoolExecutor(5) as pool:
        units = [(name, *u) for name, list_ in pool.map(mixed, todo, chunksize=8) for u in list_ if (name, *u[:3]) not in done and shows(u)]
    parts, size = [[]], 0
    for u in units:
        size += sum(len(x) for x in u[4:])
        if size > MOST and parts[-1]:
            parts.append([])
            size = sum(len(x) for x in u[4:])
        parts[-1].append(u)
    parts = [p for p in parts if p]
    print(len(units), "translations to shorten in", len(parts), "requests,", sum(len(u[6]) for u in units) // 1000, "thousand letters of English,", len({u[0] for u in units}), "texts", flush=True)
    if a.dry:
        return
    failures, parts = 0, parts[: a.limit]
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for n, job in enumerate(concurrent.futures.as_completed([pool.submit(shorten, a.model, part) for part in parts]), 1):
            found = job.result()
            failures = 0 if found else failures + 1
            with open(KEPT, "a") as f:
                f.writelines(json.dumps([*key, short], ensure_ascii=False) + "\n" for key, short in found.items())
            if n % 10 == 0 or n == len(parts):
                print(n, "of", len(parts), flush=True)
            if failures >= 8:
                pool.shutdown(wait=False, cancel_futures=True)
                sys.exit("Gemini does not answer; what was done is kept")


if __name__ == "__main__":
    main()
