#!/usr/bin/env python3
"""The titles that are partly in English, wholly in Sanskrit, by Gemini.

    titles.py LEFT.txt src/titles.tsv [--model M]

LEFT.txt has a title a line: what the test `titles_left` in src/script.rs prints.
Those that are in the table already are left alone.
"""

import argparse
import concurrent.futures
import json
import pathlib
import re
import subprocess
import unicodedata

from translate import ask

SYSTEM = """You turn the titles of a catalogue of Sanskrit texts into Sanskrit, in IAST, as a learned Indian librarian would write them. They will be shown in Devanagari, so no English word may be left.

- Keep each Sanskrit name of a work, commentary, part or person exactly as it is spelled, in its stem form, capital letters too: do not translate, correct, inflect or leave out any. Where a name is joined in a compound, keep its spelling and use a hyphen, without sandhi: "Nyāyasūtra, Nyāyabhāṣya-sahita".
- "X with Y": "X, Y-sahita". "X with Y and Z": "X, Y-Z-sahita". "X with the commentary of N": "X, N-kṛta-vyākhyā-sahita"; with several commentators: "X, M-N-kṛta-vyākhyā-sahita". "X with commentary": "X, savyākhya".
- "X and Y" as two works: "X tathā Y".
- "edition" of an editor or a place: "Kumbhakonam edition": "Kumbhaghoṇa-saṃskaraṇa". Western names go into Indian spelling: Kirfel "Kirphela", Cambridge "Kembrija", Oxford "Āksapharḍa".
- In brackets: chapter 6 "adhyāyaḥ 6"; chapters 1–2 "adhyāyāḥ 1–2" (3 or more, or a range) ; book "parva", "kāṇḍa", "skandhaḥ" as fits the work, else "khaṇḍaḥ"; canto "sargaḥ"; act 2 "aṅkaḥ 2"; part "bhāgaḥ"; volume "khaṇḍaḥ"; section "prakaraṇam"; verses "ślokāḥ"; line "paṅktiḥ"; page "pṛṣṭham"; folio "patram"; column "stambhaḥ"; incomplete "apūrṇa"; fragment "khaṇḍita"; fragments "khaṇḍitāṃśāḥ"; selected "cita"; manuscript "hastalekhaḥ"; excerpt "uddharaṇa"; missing "lupta"; beginning "ādiḥ"; end "antaḥ"; conclusion "samāptiḥ"; recension "pāṭha"; appendix "pariśiṣṭa".
- Keep the numbers in Western digits, with their marks. Signatures of manuscripts keep their numbers; their letters become the names of the letters in Indian spelling: "Add. 1680.8" is "eḍ 1680.8".
- Letters: only those of IAST, with spaces, digits and - – , : ; . ( ) /. Never f, q, w, x, z.

Answer with one line for each title, exactly `[number] title`, in order, and nothing else. Do not use any tools."""
ENGLISH = set("a an and of the with by from in on to edition commentary commentaries chapter chapters verse verses part book section volume "
              "incomplete fragment fragments manuscript text translation selected only end beginning conclusion library university missing".split())


def bare(text):
    return re.sub(r"[^a-zāīūṛṝḷḹṃḥṅñṭḍṇśṣ]", "", unicodedata.normalize("NFC", text.lower()))


def wrong(title, new):
    """What is not right in an answer, if anything."""
    letters = unicodedata.normalize("NFC", new.lower())
    strange = set(re.findall(r"[^\saāiīuūṛṝḷḹeokgṅcjñṭḍṇtdnpbmyrlvśṣshṃḥm̐0-9\-–,:;.()/'’]", letters))
    if strange:
        return "strange letters " + "".join(sorted(strange))
    if ENGLISH & set(re.findall(r"[^\W\d]+", letters)) - {"a", "an", "to"}:
        return "English left"
    have = bare(new)
    for name in re.findall(r"[^\W\d_]{5,}", title):
        # Names with letters of Sanskrit in them; the last may be joined on
        if re.search(r"[āīūṛṝḷṃḥṅñṭḍṇśṣ]", name) and bare(name)[:-1] not in have:
            return f"{name} is gone"
    if sorted(re.findall(r"\d+", title)) != sorted(re.findall(r"\d+", new)):
        return "other numbers"
    return None


def one(model, titles):
    found, bad = {}, {}
    todo = titles
    for _ in range(3):
        if not todo:
            break
        notes = "".join(f"\n(Your last answer for [{n}] was “{bad[t][0]}”: {bad[t][1]}.)" for n, t in enumerate(todo, 1) if t in bad)
        try:
            answer, _ = ask(model, SYSTEM + "\n\nTITLES\n" + "\n".join(f"[{n}] {t}" for n, t in enumerate(todo, 1)) + notes)
        except (RuntimeError, subprocess.TimeoutExpired, json.JSONDecodeError) as e:
            print("asked again:", str(e)[:200], flush=True)
            continue
        for n, new in re.findall(r"^\s*\[(\d+)\]\s*(.+?)\s*$", answer, re.M):
            if int(n) <= len(todo):
                title = todo[int(n) - 1]
                error = wrong(title, new)
                if error:
                    bad[title] = (new, error)
                else:
                    found[title] = unicodedata.normalize("NFC", new)
        todo = [t for t in todo if t not in found]
    return found, {t: bad.get(t, ("", "no answer")) for t in todo}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("left")
    p.add_argument("out", type=pathlib.Path)
    p.add_argument("--model", default="gemini-4-neon-high")
    a = p.parse_args()
    table = dict(line.split("\t") for line in a.out.read_text().splitlines()) if a.out.exists() else {}
    left = [t for t in pathlib.Path(a.left).read_text().splitlines() if t and t not in table]
    parts = [left[i : i + 55] for i in range(0, len(left), 55)]
    failed = {}
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        for found, bad in pool.map(lambda part: one(a.model, part), parts):
            table.update(found)
            failed.update(bad)
            a.out.write_text("".join(f"{k}\t{v}\n" for k, v in sorted(table.items())))
            print(f"{len(table)} titles", flush=True)
    for title, (new, error) in failed.items():
        print(f"not done: {title} | {new} | {error}")


if __name__ == "__main__":
    main()
