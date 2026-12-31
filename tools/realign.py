#!/usr/bin/env python3
"""Give each row of a text its own part of a Chinese version, by Gemini
through agy, where the alignment of MITRA-parallel has a whole paragraph for
many rows, or nothing.

    realign.py SA_K10_vimkn_u [--only ZH_T14_0475] [--rows 1670-1700]

The Chinese is cut into clauses, and Gemini answers with their numbers only, so
that it cannot change the text. The result is in translations/aligned/, which
tools/library.py takes instead of the matches; run again to go on.
"""

import argparse
import bisect
import collections
import concurrent.futures
import json
import os
import pathlib
import pickle
import re
import sys

import library
from chinese import where
from review import tried, write

HERE = pathlib.Path(__file__).resolve().parent
CLAUSE = re.compile(r"[^，；。：？！、]*[，；。：？！、]+[」』）〉》】〕]*|[^，；。：？！、]+$")

ASK = """Rows of a Sanskrit text, and the clauses of an old Chinese translation of the same passage. Say which clauses translate each row.

The Chinese may be shorter, freer, or in another order: a list of similes or of qualities is often in a different sequence, so match by sense, item by item, and not by position. A clause goes to the row whose sense it has. A refrain that the Sanskrit repeats and the Chinese has once goes to the row it stands next to in the Chinese. Introductions such as "X said" go to the row that has them. If one clause translates several rows, give it to each of them. If the Chinese has nothing for a row, say none; do not force a match. Leave out clauses that translate no row here: those at the start and the end may belong to other rows.

Answer with one line for each row, in order, and nothing else: `row: clauses`, such as `12: 5-7, 9` or `13: none`. Do not use any tools."""


def clauses(text):
    """Pieces of the text, not too short, that make it up again."""
    out = []
    for piece in CLAUSE.findall(text):
        # An enumeration by 、 stays together, unless it is long
        if out and (len(out[-1]) < 4 or (out[-1].endswith("、") and len(out[-1]) < 12)):
            out[-1] += piece
        else:
            out.append(piece)
    return out if "".join(out) == text else [text]


def steady(pairs):
    """The longest run of (row, place) pairs in which both go up: where a text
    is cited out of order, that is left out."""
    ends, last, before = [], [], {}
    for k, (_, place) in enumerate(pairs):
        at = bisect.bisect_right(ends, place)
        ends[at:at + 1] = [place]
        last[at:at + 1] = [k]
        before[k] = last[at - 1] if at else None
    out, k = [], last[-1] if last else None
    while k is not None:
        out.append(pairs[k])
        k = before[k]
    return out[::-1]


def coarse(body, most):
    """Runs of rows that share a unit or have none, with the rows about them."""
    runs = []
    for i, c in enumerate(body):
        if c:
            continue
        start, end = max(0, i - 1), min(len(body), i + 2)
        if runs and start <= runs[-1][1]:
            runs[-1][1] = end
        else:
            runs.append([start, end])
    # Near ones together, and long ones in parts
    out = []
    for start, end in runs:
        if out and end - out[-1][0] <= most and start - out[-1][1] <= 3:
            out[-1][1] = end
        else:
            out += [[s, min(end, s + most)] for s in range(start, end, most)]
    return out


def numbers(text):
    out = []
    for a, b in re.findall(r"(\d+)(?:\s*[-–]\s*(\d+))?", text):
        out += range(int(a), int(b or a) + 1)
    return out


def restored(done, matches, rows, of_segment, ids):
    """Put back, beside what it stood next to, each clause that came to no row:
    a part of a version must not be missing without a sign."""
    bare = lambda t: re.sub(r"\W", "", t)
    for text in sorted({d["text"] for d in done}):
        units = [(m[0], m[3]) for m in matches if m[1] == text]
        old = library.cells(units, rows, of_segment, "")
        new = list(old)
        for d in done:
            if d["text"] == text:
                new[of_segment[d["segs"][0]]] = d["zh"]
        changed = {}
        for n, cell in enumerate(old):
            parts = clauses(cell or "")
            for k, part in enumerate(parts):
                if not bare(part) or bare("".join(c or "" for c in new)).count(bare(part)) >= bare("".join(c or "" for c in old)).count(bare(part)):
                    continue
                near = sorted(range(len(new)), key=lambda i: abs(i - n))[:60]
                before = next((i for i in near if k and parts[k - 1] in (new[i] or "")), None)
                after = next((i for i in near if k + 1 < len(parts) and parts[k + 1] in (new[i] or "")), None)
                if before is not None:
                    at = before
                    new[at] = new[at].replace(parts[k - 1], parts[k - 1] + part, 1)
                elif after is not None:
                    at = after
                    new[at] = new[at].replace(parts[k + 1], part + parts[k + 1], 1)
                else:
                    at = n
                    new[at] = (new[at] or "") + part
                changed[at] = changed.get(at, 0) + 1
        done = [d for d in done if d["text"] != text or of_segment[d["segs"][0]] not in changed]
        done += [{"text": text, "segs": ids[n], "zh": new[n]} for n in sorted(changed)]
        if changed:
            print(text, sum(changed.values()), "clauses put back", flush=True)
    return done


def main():
    p = argparse.ArgumentParser()
    p.add_argument("name")
    p.add_argument("--only")
    p.add_argument("--rows", help="only runs that have some of these rows, counted from 0")
    p.add_argument("--most", type=int, default=30, help="rows in a request")
    p.add_argument("--model", default="gemini-4-hydrogen-medium")
    p.add_argument("--at-once", type=int, default=3)
    p.add_argument("--dry", action="store_true")
    a = p.parse_args()
    cache = pathlib.Path(os.path.expanduser("~/.cache/triveni"))
    segments = [s for s in library.load(cache / f"nexus/segments/{a.name}.json.gz") if s.get("original")]
    matches = []
    for file in sorted((cache / "matches").glob(f"{a.name}.*.pickle")):
        with open(file, "rb") as f:
            matches += pickle.load(f)
    rows, _ = library.layout(segments, matches)
    of_segment = {segments[i]["segmentnr"]: n for n, r in enumerate(rows) for i in r["segs"]}
    ids = [[segments[i]["segmentnr"] for i in r["segs"]] for r in rows]
    out = HERE.parent / f"translations/aligned/{a.name}.json"
    out.parent.mkdir(exist_ok=True)
    done = json.loads(out.read_text()) if out.exists() else []
    have = {(d["text"], d["segs"][0]) for d in done}

    jobs = []
    for text in sorted({m[1] for m in matches if m[1].startswith("ZH_") and a.only in (None, m[1])}):
        units = [(m[0], m[3], where(f"{text}:{m[2]}")) for m in matches if m[1] == text]
        if len({s for u in units for s in u[0]}) < 0.3 * len(segments):
            continue
        body = library.cells([(u[0], u[1]) for u in units], rows, of_segment, "")
        # Every piece of the Chinese once, in its order
        pieces = sorted({(u[2], u[1]) for u in units if u[2]})
        order = {piece: k for k, piece in enumerate(pieces)}
        pairs = sorted({(of_segment[u[0][0]], order[u[2], u[1]]) for u in units if u[2] and u[0][0] in of_segment})
        path = steady(pairs)
        for start, end in coarse(body, a.most):
            if a.rows and not (start <= int(a.rows.split("-")[1]) and int(a.rows.split("-")[0]) < end):
                continue
            before = [q for r, q in path if r < start]
            after = [q for r, q in path if r >= end]
            first, last = (before[-1] if before else 0), (after[0] if after else len(pieces) - 1)
            window = [c for _, t in pieces[first:last + 1] for c in clauses(t)]
            wanted = [n for n in range(start, end) if (text, ids[n][0]) not in have]
            if wanted:
                jobs.append((text, wanted, window))
    # Several passages in one request: each costs some 15,000 tokens by itself
    packs = []
    for job in jobs:
        if packs and sum(len(j[1]) for j in packs[-1]) + len(job[1]) <= a.most + 10 and sum(len(j[2]) for j in packs[-1]) + len(job[2]) <= 150:
            packs[-1].append(job)
        else:
            packs.append([job])
    print(len(packs), "requests,", sum(len(j[1]) for j in jobs), "rows,", sum(len(j[2]) for j in jobs), "clauses", flush=True)
    if a.dry:
        return

    def ask_for(pack):
        shown, owner, chinese = [], {}, {}
        for text, wanted, window in pack:
            shown.append(f"PASSAGE {len(shown) + 1}\nSanskrit")
            low = len(chinese) + 1
            mine = range(low, low + len(window))
            for n in wanted:
                owner[len(owner) + 1] = (text, n, mine)
                shown[-1] += f"\n{len(owner)}: {' '.join(rows[n]['lines'])}"
            shown[-1] += "\nChinese"
            for c in window:
                chinese[len(chinese) + 1] = c
                shown[-1] += f"\n{len(chinese)}: {c}"

        def read(answer):
            said = {int(k): numbers(v) for k, v in re.findall(r"^\s*`?(\d+)\s*:\s*(.*)$", answer, re.M)}
            if set(said) != set(owner):
                raise ValueError(f"the answer is not in the form asked for: {answer[:120]!r}")
            wrong = [k for k, v in said.items() if any(c not in owner[k][2] for c in v)]
            if wrong:
                raise ValueError(f"clauses of another passage at {wrong}")
            # What has no Sanskrit stays with the clause before it
            for mine in {m for *_, m in owner.values()}:
                holder = {c: [k for k, v in said.items() if c in v] for c in mine}
                used = [c for c in mine if holder[c]]
                for c in range(used[0], used[-1]) if used else []:
                    if not holder[c]:
                        holder[c] = holder[c - 1][-1:]
                        said[holder[c][0]].append(c)
            return [{"text": t, "segs": ids[n], "zh": "".join(chinese[c] for c in sorted(set(said[k])))} for k, (t, n, _) in owner.items()]

        return tried(a.model, ASK + "\n\n" + "\n\n".join(shown), read)

    failed = 0
    with concurrent.futures.ThreadPoolExecutor(a.at_once) as pool:
        for found in pool.map(ask_for, packs):
            if found is None:
                failed += 1
                continue
            done += found
            write(out, done)
            print(len(found), "rows,", sum(not f["zh"] for f in found), "without Chinese", flush=True)
    done = restored(done, matches, rows, of_segment, ids)
    write(out, done)
    shared = collections.Counter((d["text"], d["zh"]) for d in done if d["zh"])
    print("failed:", failed, "; the same Chinese at more than 3 rows:", sum(n > 3 for n in shared.values()), flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
