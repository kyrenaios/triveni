#!/usr/bin/env python3
"""Translate a Sanskrit text into English with Gemini, through agy.

    translate.py SEGMENTS.json MATCHES.json|- OUT.json [--model M] [--rows N] [--limit N]

Only the Sanskrit goes to the model. The lines of the source, which break in
the middle of sentences, are first joined into rows; MATCHES (from
beads.py) keeps together the lines that one Tibetan or Chinese passage
covers. OUT is written after every request: run again to go on.
"""

import argparse
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
PROMPT = "sanskrit-only-1"
END = re.compile(r"(/|\?|!|\|)\s*(\d+\s*(/+|\|+))?\s*#?\s*$")
REF = re.compile(r"^\s*Vkn\s*[\x15§]\s*(\d+\.\d+)\s*")
SYSTEM = """You translate Sanskrit into English for a scholarly reader's edition, where each English row faces its Sanskrit row.

- Translate exactly what this Sanskrit text says, in this edition. You may remember Tibetan, Chinese or earlier English versions of the sutra: where they differ from the Sanskrit here, follow the Sanskrit. Add nothing that is only in them.
- Do not smooth over, abridge or explain. Keep repetitions as repetitions, and epithets in their order.
- Clear, natural modern English, faithful to the syntax where English allows.
- Render the terms of the glossary as given there, every time the sense is that one.
- A row can be a part of a sentence: translate that part, so that the rows read on from one to the next. Never move matter from one row to another.
- Keep names in IAST spelling. No notes, no brackets with the Sanskrit, no comments.
- Where a word is corrupt or its sense uncertain, translate the likeliest sense and end the row with {?}.

Answer with one line per row, exactly `[number] translation`, for every row given under ROWS, in order, and nothing else. Do not use any tools."""


def clean(text):
    """The text without the page numbers and signs of the e-text."""
    text = re.sub(r"\s*\((?:\w+,\s*)?Vaidya\s*\d+\)", "", text)
    text = re.sub(r"\bVkn\s*[\x15§]\s*\d+\.\d+\s*", "", text)
    text = re.sub(r"\bASP_\d+:\s*", "", text)
    text = re.sub(r"[\x00-\x1f]", " ", text).replace("#", " ")
    return re.sub(r"\s+", " ", text).strip()


def rows_of(segments, matches, most=1500):
    """The rows of a text: whole sentences, and what is aligned as one. A row
    past `most` letters ends where it can."""
    ids = [s["segmentnr"] for s in segments]
    place = {name: i for i, name in enumerate(ids)}
    joined = set()
    for match in matches:
        at = sorted(place[s] for s in match if s in place)
        if at and at[-1] - at[0] < 10:
            joined.update(range(at[0], at[-1]))
    rows, row = [], []
    for i, segment in enumerate(segments):
        if row and REF.match(segment["original"]) and i - 1 not in joined:
            rows.append(row)
            row = []
        row.append(i)
        text = clean(" ".join(segments[k]["original"] for k in row))
        whole = END.search(segment["original"]) or (segment["original"].rstrip().endswith(",") and len(text) > 160)
        if len(text) > most or (i not in joined and whole and text.count("(") == text.count(")")):
            rows.append(row)
            row = []
    if row:
        rows.append(row)
    out = []
    for row in rows:
        text = clean(" ".join(segments[k]["original"] for k in row))
        if re.search(r"\w", text):
            out.append({"segs": [ids[k] for k in row], "sa": text})
        elif out:
            out[-1]["segs"] += [ids[k] for k in row]
    return out


def ask(model, prompt):
    with tempfile.TemporaryDirectory(prefix="triveni-") as empty:
        done = subprocess.run(
            ["agy", "--model", model, "--output-format", "json", "--mode", "plan", "--print-timeout", "8m", "-p", prompt],
            cwd=empty, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=540,
        )
        reply = json.loads(done.stdout.strip() or "{}")
        if reply.get("conversation_id"):
            subprocess.run(["agy", "conversations", "clean", "-y", reply["conversation_id"]], cwd=empty, capture_output=True, stdin=subprocess.DEVNULL)
    if reply.get("status") != "SUCCESS":
        raise RuntimeError(f"{reply.get('status')}: {str(reply.get('response') or done.stderr)[-400:]}")
    return reply["response"], reply.get("usage", {})


def read(answer, numbers):
    got = [(int(n), t.strip()) for n, t in re.findall(r"^\s*\[(\d+)\]\s*(.+)$", answer, re.M)]
    if [n for n, _ in got] != numbers:
        raise ValueError(f"asked for rows {numbers[0]}-{numbers[-1]}, got {len(got)} of {len(numbers)}")
    return [t for _, t in got]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("segments")
    p.add_argument("matches")
    p.add_argument("out")
    p.add_argument("--model", default="gemini-4-neon-high")
    p.add_argument("--rows", type=int, default=40)
    p.add_argument("--limit", type=int, help="stop after so many requests")
    a = p.parse_args()
    matches = [] if a.matches == "-" else json.loads(pathlib.Path(a.matches).read_text())
    rows = rows_of(json.loads(pathlib.Path(a.segments).read_text()), matches)
    glossary = json.loads((HERE.parent / "translations/glossary.json").read_text())
    terms = "\n".join(f"{k} = {v}" for k, v in glossary.items())
    out = pathlib.Path(a.out)
    done = json.loads(out.read_text()) if out.exists() else []
    if [d["segs"] for d in done] != [r["segs"] for r in rows[: len(done)]]:
        sys.exit(f"{out}: its rows are not those of the text now")
    print(f"{len(rows)} rows, {len(done)} done", flush=True)
    asked = 0
    while len(done) < len(rows) and (a.limit is None or asked < a.limit):
        at = len(done)
        part = rows[at : at + a.rows]
        numbers = list(range(at + 1, at + 1 + len(part)))
        before = "\n".join(f"{r['sa']}\n= {d['en']}" for r, d in list(zip(rows, done))[-12:])
        prompt = f"{SYSTEM}\n\nGLOSSARY\n{terms}\n\nBEFORE (already translated: for context and consistency)\n{before or '(the text begins here)'}\n\nROWS\n"
        prompt += "\n".join(f"[{n}] {r['sa']}" for n, r in zip(numbers, part))
        for attempt in range(4):
            try:
                answer, usage = ask(a.model, prompt)
                english = read(answer, numbers)
                break
            except (RuntimeError, ValueError, subprocess.TimeoutExpired, json.JSONDecodeError) as e:
                print(f"rows {numbers[0]}-{numbers[-1]}: {e}", flush=True)
                if attempt == 3:
                    sys.exit(1)
                time.sleep(15 * (attempt + 1))
        now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        done += [{"segs": r["segs"], "en": t, "model": a.model, "prompt": PROMPT, "translated_at": now} for r, t in zip(part, english)]
        part_file = out.with_suffix(".part")
        part_file.write_text("[\n" + ",\n".join(json.dumps(d, ensure_ascii=False) for d in done) + "\n]\n")
        part_file.replace(out)
        asked += 1
        print(f"{len(done)}/{len(rows)} {usage}", flush=True)


if __name__ == "__main__":
    main()
