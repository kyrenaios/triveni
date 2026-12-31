#!/usr/bin/env python3
"""A second look by Gemini, through agy, at what it made before.

    review.py english SEGMENTS.json translations/TEXT.json
    review.py words SEGMENTS.json translations/words/TEXT.json

`english` corrects definite errors of a translation against its Sanskrit, and
`words` drops the corrections of the word analysis that do not hold. What was
changed, and why, is kept in FILE.review.json: with that there, run again to go
on with what is new.
"""

import argparse
import concurrent.futures
import json
import pathlib
import re
import subprocess
import sys
import time

from translate import ask, clean

ENGLISH = """You proofread an English translation of a Sanskrit text, row by row, against this Sanskrit alone (not against Tibetan, Chinese or earlier versions that you may remember).

Report only definite errors: a word or phrase left out or added, a wrong sense, case, number, person or subject, matter moved from one row to another, a term of the glossary not rendered as given there, or English that cannot be understood. Do not improve the style, and leave alone what is one of several possible readings. Most rows are right.

For each row with an error answer with two lines:
[row] the whole row in corrected English
[row] ! the error, in a few words
If a row ends with {?}, keep that unless the sense is certain. If there are no errors at all, answer only: none. Do not use any tools."""

WORDS = """Below are corrections that were proposed to a machine's word-by-word analysis of a Sanskrit text, each with the lines around it. Judge each on the Sanskrit. It holds if what was there was definitely wrong, and what takes its place is right in division, lemma and every part of the tag, as this sentence needs it. The tag Imperativef means the imperfect, and an empty tag an indeclinable. A form may be written as it should be where the text has a misprint.

Answer with one line for each, in order: `number yes` or `number no reason in a few words`. Do not use any tools."""


def write(path, items):
    part = path.with_suffix(".part")
    part.write_text("[\n" + ",\n".join(json.dumps(i, ensure_ascii=False) for i in items) + "\n]\n")
    part.replace(path)


def tried(model, prompt, read):
    """The answer as `read` takes it; None if it cannot be had."""
    for attempt in range(4):
        try:
            return read(ask(model, prompt)[0])
        except (RuntimeError, ValueError, subprocess.TimeoutExpired, json.JSONDecodeError) as e:
            print(f"  {str(e)[:200]}", flush=True)
            time.sleep(20 * (attempt + 1))
    return None


def main():
    p = argparse.ArgumentParser()
    p.add_argument("what", choices=["english", "words"])
    p.add_argument("segments")
    p.add_argument("file")
    p.add_argument("--model", default="gemini-4-neon-high")
    p.add_argument("--at-once", type=int, default=4)
    p.add_argument("--size", type=int, help="items in a request")
    a = p.parse_args()
    segments = json.loads(pathlib.Path(a.segments).read_text())
    sanskrit = {s["segmentnr"]: clean(s["original"]) for s in segments}
    order = {s["segmentnr"]: i for i, s in enumerate(segments)}
    file = pathlib.Path(a.file)
    log_file = file.with_suffix(".review.json")
    log = json.loads(log_file.read_text()) if log_file.exists() else []
    seen = {tuple(k) for b in log for k in b["keys"]}
    items = json.loads(file.read_text())
    key = (lambda i: (i["segs"][0], i["en"])) if a.what == "english" else (lambda i: (i["seg"], i["at"], *i["was"]))
    todo = [n for n, i in enumerate(items) if key(i) not in seen]
    # Longer ones do not end within the time that agy gives them
    size = a.size or (16 if a.what == "english" else 8)
    parts = [todo[i : i + size] for i in range(0, len(todo), size)]
    glossary = json.loads((pathlib.Path(__file__).resolve().parent.parent / "translations/glossary.json").read_text())

    def english(part):
        rows = "\n".join(f"[{n + 1}] {' '.join(sanskrit[s] for s in items[n]['segs'])}\n= {items[n]['en']}" for n in part)

        def read(answer):
            new = {int(n): t.strip() for n, t in re.findall(r"^\s*\[(\d+)\]\s*(?!!)(\S.*)$", answer, re.M)}
            why = {int(n): t.strip() for n, t in re.findall(r"^\s*\[(\d+)\]\s*!\s*(.+)$", answer, re.M)}
            if set(new) != set(why) or not set(new) <= {n + 1 for n in part} or (not new and "none" not in answer.lower()):
                raise ValueError("the answer is not in the form asked for")
            return [{"n": n - 1, "was": items[n - 1]["en"], "now": t, "why": why[n]} for n, t in new.items() if t != items[n - 1]["en"]]

        terms = "\n".join(f"{k} = {v}" for k, v in glossary.items())
        return tried(a.model, f"{ENGLISH}\n\nGLOSSARY\n{terms}\n\nROWS\n{rows}", read)

    def words(part):
        shown = []
        names = list(order)
        for k, n in enumerate(part, 1):
            c = items[n]
            at = order[c["seg"]]
            lines = " ".join(sanskrit[s] for s in names[max(0, at - 2) : at + 3])
            shown.append(f"{k}. In: {lines}\n   Line: {sanskrit[c['seg']]}\n   Was: {' + '.join(c['was'])}\n   Now: {' ; '.join(' | '.join(w) for w in c['words'])}")

        def read(answer):
            said = {int(k): (yes.lower() == "yes", why.strip()) for k, yes, why in re.findall(r"^\s*`?(\d+)[.:]?\s+(yes|no)\b[ \t:,–-]*(.*?)`?[ \t]*$", answer, re.M | re.I)}
            if set(said) != set(range(1, len(part) + 1)):
                raise ValueError(f"judged {len(said)} of {len(part)} corrections: {answer[-150:]!r}")
            return [{"n": n, "dropped": items[n], "why": said[k][1]} for k, n in enumerate(part, 1) if not said[k][0]]

        return tried(a.model, f"{WORDS}\n\n" + "\n\n".join(shown), read)

    print(f"{len(items)} items, {len(todo)} to review in {len(parts)} requests", flush=True)
    changed, failed = [], 0
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        jobs = {pool.submit(english if a.what == "english" else words, part): part for part in parts}
        for job in concurrent.futures.as_completed(jobs):
            part, found = jobs[job], job.result()
            if found is None:
                failed += 1
                continue
            now = {f["n"]: f["now"] for f in found if "now" in f}
            keys = [key(items[n]) for n in part] + [(items[n]["segs"][0], t) for n, t in now.items()]
            log.append({"keys": keys, "model": a.model, "found": found})
            changed += found
            write(log_file, log)
            for n, t in now.items():
                items[n] = {**items[n], "en": t}
            if now:
                write(file, items)
            print(f"{len(part)} reviewed, {len(found)} changed", flush=True)
    if a.what == "words":
        # Also those of a run that was stopped before it came to this
        gone = {key(f["dropped"]) for b in log for f in b["found"]}
        write(file, [i for i in items if key(i) not in gone])
    print(f"{len(changed)} of {len(todo)} changed, {failed} requests failed", flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
