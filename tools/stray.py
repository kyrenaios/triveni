#!/usr/bin/env python3
"""Find lines of an e-text that are no part of the work (titles, headings, the
typist's remarks), and have Gemini, through agy, judge them.

    stray.py SA_GK22_bharst_u

The result is in translations/stray/, whose lines tools/library.py leaves out.
"""

import argparse
import json
import os
import pathlib
import re
import sys

import library
from review import tried, write

HERE = pathlib.Path(__file__).resolve().parent
ASK = """Lines of a Sanskrit e-text, each with those about it. Say for each whether it is part of the work itself (a verse or a part of one, prose, a speaker's name, a colophon that manuscripts have), or was added by the editor or typist: the title, the author's name, a heading, a table of contents, a remark, a siglum.

Answer with one line for each, in order, and nothing else: `number text` or `number added`. Do not use any tools."""


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name")
    p.add_argument("--model", default="gemini-4-neon-medium")
    p.add_argument("--dry", action="store_true")
    a = p.parse_args()
    cache = pathlib.Path(os.path.expanduser("~/.cache/triveni"))
    segments = [s for s in library.load(cache / f"nexus/segments/{a.name}.json.gz") if s.get("original")]
    lines = [s["original"].strip() for s in segments]
    bare = [re.split(r"//|\|\|", x)[0] for x in lines]  # Without the verse number
    syllables = [len(re.findall("ai|au|[aāiīuūṛṝḷeo]", x.lower())) for x in bare]
    odd = [i for i, (x, n) in enumerate(zip(bare, syllables)) if n < 8 or re.search(r"[A-Z(){}\[\]:=*]|śatakam|\batha\b|\biti\b.*(?:samāpt|sampūrṇ)", x)]
    print(len(odd), "of", len(lines), "lines to judge", flush=True)
    if a.dry:
        print(" ; ".join(lines[i][:40] for i in odd[:25]))
        return
    found = []
    for part in (odd[i : i + 80] for i in range(0, len(odd), 80)):
        shown = "\n\n".join(f"{k}. {lines[i]}\n   before: {lines[i - 1] if i else '-'}\n   after: {lines[i + 1] if i + 1 < len(lines) else '-'}" for k, i in enumerate(part, 1))

        def read(answer):
            said = {int(k): v for k, v in re.findall(r"^\s*`?(\d+)[.:]?\s+(text|added)\b", answer, re.M)}
            if set(said) != set(range(1, len(part) + 1)):
                raise ValueError(f"judged {len(said)} of {len(part)}")
            return [{"seg": segments[i]["segmentnr"], "line": lines[i]} for k, i in enumerate(part, 1) if said[k] == "added"]

        got = tried(a.model, f"{ASK}\n\n{shown}", read)
        if got is None:
            sys.exit(1)
        found += got
    out = HERE.parent / f"translations/stray/{a.name}.json"
    out.parent.mkdir(exist_ok=True)
    write(out, found)
    print(len(found), "added lines")


if __name__ == "__main__":
    main()
