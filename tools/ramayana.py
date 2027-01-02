"""The Ramayana of the Itihasa corpus: another recension than the critical
edition, so a text of its own. Its English goes back to M. N. Dutt's, but it is
not in his words of 1891-1894: somebody revised it for the modern edition that
the corpus was scanned from, which it does not name."""

import json
import re

VOWELS = dict(zip("अआइईउऊऋॠऌएऐओऔ", "a ā i ī u ū ṛ ṝ ḷ e ai o au".split()))
SIGNS = dict(zip("ािीुूृॄॢेैोौ", "ā i ī u ū ṛ ṝ ḷ e ai o au".split()))
CONSONANTS = dict(zip("कखगघङचछजझञटठडढणतथदधनपफबभमयरलवशषसहळ", "k kh g gh ṅ c ch j jh ñ ṭ ṭh ḍ ḍh ṇ t th d dh n p ph b bh m y r l v ś ṣ s h ḷ".split()))
OTHERS = {"ं": "ṃ", "ः": "ḥ", "ँ": "m̐", "ऽ": "'", "।": "/", "॥": "//", "ॐ": "oṃ"} | dict(zip("०१२३४५६७८९", "0123456789"))
BOOKS = ["Bālakāṇḍa", "Ayodhyākāṇḍa", "Araṇyakāṇḍa", "Kiṣkindhākāṇḍa", "Sundarakāṇḍa", "Yuddhakāṇḍa", "Uttarakāṇḍa"]


def roman(text):
    out = []
    for i, c in enumerate(text):
        if c in CONSONANTS:
            after = text[i + 1 : i + 2]
            out.append(CONSONANTS[c] + ("" if after and (after in SIGNS or after == "्") else "a"))
        elif c != "्":
            out.append(VOWELS.get(c) or SIGNS.get(c) or OTHERS.get(c, c))
    return "".join(out)


def add(db, cache, work, shelf, pack):
    volumes = json.loads((cache / "ramayana.json").read_text())
    chapters = [c for v in volumes.values() for c in v]
    about = {
        "title": "Rāmāyaṇa (vulgate text)", "author": "Vālmīki", "source": "Itihāsa (Aralikatte et al., 2021)",
        "edition": "Not named by Itihāsa: a modern one in four volumes, Sanskrit and English side by side", "link": "https://github.com/rahular/itihasa",
        "summary": "The vulgate text verse by verse. Its verses are numbered otherwise than in the critical edition.",
    }
    book, last, n, rows = 0, 0, 0, 0
    for c in chapters:
        number = int(re.sub(r"\D", "", str(c["chapter"])) or last + 1)
        if number < last and number <= 2:
            book += 1
        last = number
        name = f"{min(book, 6) + 1}.{number}"
        shown = []
        for i, verse in enumerate(c["sn"], 1):
            text = roman(re.sub(r"[।॥]*\s*[०-९]*\s*[।॥]*\s*$", "॥", verse.strip()))
            shown.append([f"{name}.{i}", re.sub(r"\s*/\s*(?!/)(?<!//)", " /\n", text, count=1), str(i)])
        db.execute("INSERT INTO pages VALUES (?,?,?,?,?,?)", (work, n, name, len(shown), pack(shown), None))
        db.execute("INSERT INTO bodies VALUES (?,?,?,?)", (work, n, 1, pack([e or None for e in c["en"]])))
        n += 1
        rows += len(shown)
    db.execute("INSERT INTO works VALUES (?,?,?,?,?,?,?,?,?,?)", (work, "itihasa_ramayana", shelf, "Rāmāyaṇa", about["author"], about["title"], rows, 1, 0, json.dumps(about, ensure_ascii=False)))
    db.execute("INSERT INTO versions VALUES (?,?,?,?,?,?,?,?)", (work, 1, "en", "English, after M. N. Dutt", "after M. N. Dutt, in a later revision by a hand not named", "human", 1.0, '{"kind": "human"}'))
    return rows
