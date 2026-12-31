#!/usr/bin/env python3
"""Look for errors in DharmaNexus's word analysis with Gemini, through agy.

    check_words.py SEGMENTS.json MATCHES.json|- OUT.json [--model M] [--rows N] [--limit N]

OUT is for translations/words/, where library.py finds it. What was asked is
kept beside it in OUT.log.json, with the reasons and what was refused: run
again to go on.
"""

import argparse
import difflib
import json
import pathlib
import re
import subprocess
import sys
import time
import unicodedata

from translate import ask, clean, rows_of

SYSTEM = """You check the word-by-word analysis of a Sanskrit text, made by a machine, for a reader who will trust it.

Under each line of the text are its words, numbered: `number form | lemma | tag`. The forms are without sandhi. A form that ends in - is a member of a compound.

Report only definite errors that would mislead the reader:
- a wrong division into words (one that the letters or the sense rule out)
- a wrong lemma: another word than the one meant
- a wrong case, number, gender, person, tense, mood or voice for this sentence

Do not report:
- other conventions of spelling a lemma (bhagavant or bhagavat, with or without a prefix written apart)
- a compound divided more finely or more coarsely than you would, or a word whose analysis is one of several possible
- the tag Imperativef, which means the imperfect, or an empty tag of an indeclinable
- readings of the text itself that you would emend
- anything of which you are not sure

Read the whole sentence, which may run over several lines, before you judge a case. Most lines have no error.

Answer with one line for each error, exactly:
line.first-last > form | lemma | tag ; form | lemma | tag > reason in a few words
`first-last` are the words to replace (the same number twice for one word), and between the > signs stand all the words that take their place. Write tags in the same words and order as those given. If there are no errors at all, answer only: none. Do not use any tools."""

LINE = re.compile(r"^\s*`?(\d+)\.(\d+)\s*[-–]\s*(\d+)\s*>\s*(.+?)\s*>\s*(.*?)`?\s*$")


def letters(text):
    text = unicodedata.normalize("NFC", text.lower())
    return re.sub(r"[^a-zāīūṛṝḷḹṃḥṅñṭḍṇśṣ]", "", text).replace("ṃ", "m")


def folded(words):
    """Their letters, near enough alike with and without sandhi."""
    text = "".join(letters(w[0]) for w in words).translate(str.maketrans("āīūṛṝḥṅñṇṃ", "aiurrsnnnm"))
    return re.sub(r"(.)\1+", r"\1", text)


def values(tag):
    return {x for x in tag.split(", ") if x}


def read(answer, lines, known):
    """The corrections in an answer, and what is refused with the reason."""
    good, refused = [], []
    found = [line for line in answer.splitlines() if line.strip()]
    if not found:
        raise ValueError("an empty answer")
    if [line.strip(" .`").lower() for line in found] == ["none"]:
        return good, refused
    fits = [LINE.match(line) for line in found]
    if not any(fits):
        raise ValueError(f"no line in the form asked for: {found[0][:120]}")
    taken = set()
    for line, m in zip(found, fits):
        if not m:
            refused.append([line, "form"])
            continue
        number, first, last = int(m[1]), int(m[2]), int(m[3])
        seg, analysis = lines.get(number, (None, []))
        new = [[part.strip() for part in word.split("|")] for word in m[4].split(";") if word.strip()]
        if not 1 <= first <= last <= len(analysis) or last - first > 5:
            refused.append([line, "no such words"])
            continue
        old = analysis[first - 1 : last]
        was, now = folded(old), folded(new)
        if not new or any(len(w) != 3 or not letters(w[0]) or not letters(w[1]) for w in new):
            refused.append([line, "form"])
        elif any(not values(w[2]) <= known for w in new):
            refused.append([line, "unknown tag"])
        elif difflib.SequenceMatcher(None, was, now, autojunk=False).ratio() < 0.75:
            refused.append([line, "other letters"])
        elif [(letters(w[0]), re.sub("nt$", "t", letters(w[1])), values(w[2])) for w in old] == [(letters(w[0]), re.sub("nt$", "t", letters(w[1])), values(w[2])) for w in new]:
            refused.append([line, "no change"])
        elif taken & {(number, k) for k in range(first, last + 1)}:
            refused.append([line, "twice"])
        else:
            taken |= {(number, k) for k in range(first, last + 1)}
            good.append({"seg": seg, "at": first - 1, "was": [w[0] for w in old], "words": new, "old": old, "why": m[5]})
    return good, refused


def write(path, items):
    part = path.with_suffix(".part")
    part.write_text("[\n" + ",\n".join(json.dumps(i, ensure_ascii=False) for i in items) + "\n]\n")
    part.replace(path)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("segments")
    p.add_argument("matches")
    p.add_argument("out")
    p.add_argument("--model", default="gemini-4-neon-high")
    p.add_argument("--rows", type=int, default=40)
    p.add_argument("--limit", type=int, help="stop after so many requests")
    a = p.parse_args()
    segments = json.loads(pathlib.Path(a.segments).read_text())
    matches = [] if a.matches == "-" else json.loads(pathlib.Path(a.matches).read_text())
    of = {s["segmentnr"]: s for s in segments}
    # As library.py counts them
    analysis = {k: [[w["unsandhied"], w["lemma"], w["tag"]] for w in s["full_analysis"] if w["unsandhied"]] for k, s in of.items()}
    known = {x for words in analysis.values() for w in words for x in values(w[2])}
    rows = rows_of(segments, matches)
    out = pathlib.Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    log_file = out.with_suffix(".log.json")
    log = json.loads(log_file.read_text()) if log_file.exists() else []
    batches = [rows[i : i + a.rows] for i in range(0, len(rows), a.rows)]
    if [b["rows"] for b in log] != [[r["segs"][0] for r in b] for b in batches[: len(log)]]:
        sys.exit(f"{log_file}: its rows are not those of the text now")
    print(f"{len(batches)} requests, {len(log)} done", flush=True)
    for batch in batches[len(log) :][: a.limit]:
        lines, shown = {}, []
        for row in batch:
            for seg in row["segs"]:
                if analysis[seg]:
                    lines[len(lines) + 1] = (seg, analysis[seg])
                    words = "\n".join(f"  {k} {w[0]} | {w[1]} | {w[2]}" for k, w in enumerate(analysis[seg], 1))
                    shown.append(f"LINE {len(lines)}: {clean(of[seg]['original'])}\n{words}")
        for attempt in range(4):
            try:
                answer, usage = ask(a.model, f"{SYSTEM}\n\n" + "\n".join(shown))
                good, refused = read(answer, lines, known)
                break
            except (RuntimeError, ValueError, subprocess.TimeoutExpired, json.JSONDecodeError) as e:
                print(f"request {len(log) + 1}: {e}", flush=True)
                if attempt == 3:
                    sys.exit(1)
                time.sleep(15 * (attempt + 1))
        log.append({"rows": [r["segs"][0] for r in batch], "model": a.model, "found": good, "refused": refused})
        write(log_file, log)
        # From the last word of a line to the first: a correction can change
        # the number of the words after it
        found = sorted((c for b in log for c in b["found"]), key=lambda c: -c["at"])
        write(out, [{k: c[k] for k in ("seg", "at", "was", "words")} for c in found])
        print(f"{len(log)}/{len(batches)} found {len(good)}, refused {len(refused)} {usage}", flush=True)


if __name__ == "__main__":
    main()
