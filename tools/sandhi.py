#!/usr/bin/env python3
"""Find words that a text leaves without sandhi, and have Gemini, through agy,
say how they are written with it.

    sandhi.py SA_K10_vimkn_u

A program finds the places, leaving out the vowels that rightly stay apart by
the word analysis (śakraḥ eṣa is śakra eṣa), and Gemini judges each. The result
is in translations/sandhi/, which tools/library.py puts into the text with the
reading of the edition beside it.
"""

import argparse
import concurrent.futures
import json
import os
import pathlib
import re
import sys

import library
from review import tried, write

HERE = pathlib.Path(__file__).resolve().parent
VOWELS = "aāiīuūṛeo"
VOICED = "gjḍdbnmyrlvh"

ASK = """Places in a Buddhist Sanskrit text where two words that follow each other may lack their sandhi. For each, say how the two are written with regular external sandhi between them, changing nothing else: not the endings, the spelling or the Middle Indic forms of the text.

Answer `keep` where they are right as they are: the hiatus is regular (a from aḥ, e or o before a vowel; ā from āḥ; a dual in ī, ū or e; an interjection), the sense pauses there, one of them is no word but a fragment or a sign, or it is verse, whose metre needs the hiatus.

Write words apart in Roman letters where sandhi only changes a consonant or drops a visarga (mañjuśrīr vijñapuruṣa; bhagavaṃs tathāgatasya; puruṣa iti; so 'ham), and as one where vowels are fused (batāyam). Vocatives of the text join too.

Answer with one line for each, in order, and nothing else: `number keep` or `number = the words with sandhi`. Do not use any tools."""


def doubtful(a, b, forms):
    """Whether two words may lack sandhi. `forms` are those of the line with
    their sandhi undone."""
    p, q = a[-1], b[0].lower()
    if not p.isalpha() or not q.isalpha():
        return False
    if p in VOWELS and q in VOWELS:
        ends = [f for f in forms if len(f) > 1]
        if p in "aā" and any(f[-1] == "ḥ" and a.endswith(f[:-1][-6:]) for f in ends) and not (p == "a" and q == "a"):
            return False
        if p == "a" and any(f[-1] in "eo" and a.endswith((f[:-1] + "a")[-6:]) for f in ends) and q != "a":
            return False
        return True
    return (
        (p == "ḥ" and q in VOWELS + VOICED + "tcṭ")
        or (p == "m" and q not in VOWELS)
        or (p in "tkpṭ" and q in VOWELS + VOICED + ("cjśl" if p == "t" else ""))
        or (p == "n" and q in "cjtśl" and not (q == "ś" and p == "ñ"))
    )


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name")
    p.add_argument("--model", default="gemini-4-neon-medium")
    p.add_argument("--size", type=int, default=45)
    p.add_argument("--at-once", type=int, default=3)
    p.add_argument("--dry", action="store_true")
    a = p.parse_args()
    cache = pathlib.Path(os.path.expanduser("~/.cache/triveni"))
    segments = [s for s in library.load(cache / f"nexus/segments/{a.name}.json.gz") if s.get("original")]
    out = HERE.parent / f"translations/sandhi/{a.name}.json"
    out.parent.mkdir(exist_ok=True)
    done = json.loads(out.read_text()) if out.exists() else []
    seen = {(d["seg"], d["at"]) for d in done}
    found = []
    for n, s in enumerate(segments):
        words = s["original"].split()
        forms = [w["unsandhied"] for w in s["full_analysis"] if w["unsandhied"]]
        for at, (x, y) in enumerate(zip(words, words[1:])):
            if doubtful(x, y, forms) and (s["segmentnr"], at) not in seen:
                found.append({"seg": s["segmentnr"], "at": at, "was": f"{x} {y}", "line": " ".join(t["original"] for t in segments[max(0, n - 1) : n + 2])})
    parts = [found[i : i + a.size] for i in range(0, len(found), a.size)]
    print(len(found), "places,", len(parts), "requests", flush=True)
    if a.dry:
        print("; ".join(f["was"] for f in found[:: max(1, len(found) // 25)]))
        return

    def judge(part):
        shown = "\n\n".join(f"{k}. {f['was']}\n   in: {library.tidy(f['line'])[:500]}" for k, f in enumerate(part, 1))

        def read(answer):
            said = {int(k): v.strip().strip("`") for k, v in re.findall(r"^\s*`?(\d+)[.:]?\s*(?:=\s*)?(\S.*?)\s*$", answer, re.M)}
            if set(said) != set(range(1, len(part) + 1)):
                raise ValueError(f"judged {len(said)} of {len(part)}: {answer[-120:]!r}")
            return [{"seg": f["seg"], "at": f["at"], "was": f["was"], "now": None if said[k].lower().startswith("keep") else said[k]} for k, f in enumerate(part, 1)]

        return tried(a.model, f"{ASK}\n\n{shown}", read)

    # Letters that the end of one word and the start of the next may change;
    # more than those is no sandhi
    def sound(d):
        x, y = d["was"].split()
        now = d["now"].split()
        flat = "".join(now)
        kept = flat.startswith(x[:-2]) and flat.endswith(y[1:].lstrip("ḥ")) and abs(len(flat) - len(x + y)) <= 2
        return len(now) in (1, 2) and kept

    failed = refused = 0
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        for got in pool.map(judge, parts):
            if got is None:
                failed += 1
                continue
            for d in got:
                if d["now"] == d["was"]:
                    d["now"] = None
                if d["now"] and not sound(d):
                    print("refused:", d["was"], "=>", d["now"], flush=True)
                    d["now"], refused = None, refused + 1
            done += got
            write(out, done)
            print(len(got), "judged,", sum(bool(d["now"]) for d in got), "changed", flush=True)
    print("failed:", failed, "refused:", refused, flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
