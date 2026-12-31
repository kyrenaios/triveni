#!/usr/bin/env python3
"""How far DharmaNexus's word analysis agrees with the Digital Corpus of
Sanskrit, where both have the text.

    study_words.py NAME SEGMENTS.json CHAPTER.conllu [...]
"""

import collections
import difflib
import json
import random
import re
import sys
import unicodedata

CASES = {"Nom": "Nominative", "Acc": "Accusative", "Ins": "Instrumental", "Dat": "Dative", "Abl": "Ablative", "Gen": "Genitive", "Loc": "Locative", "Voc": "Vocative"}
NUMBERS = {"Sing": "Singular", "Dual": "Dual", "Plur": "Plural"}


def letters(s):
    s = unicodedata.normalize("NFC", s.lower())
    return re.sub(r"[^a-zāīūṛṝḷḹṃḥṅñṭḍṇśṣ]", "", s).replace("ṃ", "m")


def stem(s):
    s = letters(s)
    return re.sub(r"(ant|vant|mant)$", lambda m: m[0][:-2] + "t", s)


def read_dcs(path):
    for line in open(path):
        f = line.rstrip("\n").split("\t")
        if len(f) == 10 and f[0].isdigit():
            form = re.search(r"Unsandhied=([^|]*)", f[9])
            yield letters(form[1] if form else f[1]), stem(f[2]), dict(x.split("=") for x in f[5].split("|") if "=" in x), f[2]


def feats(tag):
    return dict(x.split("=") for x in tag.split(", ") if "=" in x)


def main():
    name, segments, *chapters = sys.argv[1:]
    ours = [
        (letters(w["unsandhied"]), stem(w["lemma"]), feats(w["tag"]), s["original"])
        for s in json.load(open(segments))
        for w in s["full_analysis"]
        if letters(w["unsandhied"])
    ]
    n = collections.Counter()
    shown = collections.defaultdict(list)
    for chapter in chapters:
        dcs = list(read_dcs(chapter))
        # Where the chapter is in the text: by its rare words
        at = collections.defaultdict(list)
        for i, w in enumerate(ours):
            at[w[0]].append(i)
        hits = sorted(at[w[0]][0] - k for k, w in enumerate(dcs) if len(at[w[0]]) == 1)
        if not hits:
            print("not found:", chapter)
            continue
        offset = hits[len(hits) // 2]
        lo, hi = max(0, offset - 400), offset + int(len(dcs) * 1.1) + 400
        part = ours[lo:hi]
        match = difflib.SequenceMatcher(None, [w[0] for w in dcs], [w[0] for w in part], autojunk=False)
        for op, a, b, c, d in match.get_opcodes():
            if op == "equal":
                for x, y in zip(dcs[a:b], part[c:d]):
                    n["words"] += 1
                    if x[1] != y[1]:
                        n["other lemma"] += 1
                        shown["lemma"].append((x[0], x[3], y[1]))
                    case = CASES.get(x[2].get("Case"))
                    if case and y[2].get("Case") and case != y[2]["Case"]:
                        n["other case"] += 1
                        shown["case"].append((x[0], case, y[2]["Case"], y[3][:70]))
                    number = NUMBERS.get(x[2].get("Number"))
                    if number and y[2].get("Number") and number != y[2]["Number"]:
                        n["other number"] += 1
            elif op == "replace" and b - a < 8 and d - c < 8:
                left, right = "".join(w[0] for w in dcs[a:b]), "".join(w[0] for w in part[c:d])
                alike = difflib.SequenceMatcher(None, left, right).ratio()
                kind = "cut finer or coarser" if left == right else "other split or form" if alike > 0.6 else "other text"
                n[kind] += b - a
                n["words"] += b - a if kind != "other text" else 0
                shown[kind].append((" ".join(w[0] for w in dcs[a:b]), " ".join(w[0] for w in part[c:d])))
    total = n["words"]
    print(f"## {name}: {total} words;", ", ".join(f"{k} {v} ({100 * v / total:.1f}%)" for k, v in n.items() if k != "words"))
    random.seed(4)
    for kind, list_ in shown.items():
        if kind != "other text":
            print(f"  {kind}:", random.sample(list_, min(9, len(list_))))


main()
