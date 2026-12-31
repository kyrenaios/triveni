#!/usr/bin/env python3
"""Monier-Williams for Triveni, from the text of the Cologne Digital Sanskrit
Dictionaries.

    dictionary.py mw.txt OUT.sqlite
"""

import html
import pathlib
import re
import sqlite3
import sys
import zlib

SLP = dict(zip("aAiIuUfFxXeEoOMHkKgGNcCjJYwWqQRtTdDnpPbBmyrlvSzshL~", "a ā i ī u ū ṛ ṝ ḷ ḹ e ai o au ṃ ḥ k kh g gh ṅ c ch j jh ñ ṭ ṭh ḍ ḍh ṇ t th d dh n p ph b bh m y r l v ś ṣ s h ḻ m̐".split()))


def iast(slp):
    return "".join(SLP.get(c, c) for c in re.sub(r"[/\\^]", "", slp))


def fold(word):
    """One spelling for those that differ only by convention. The same as
    `fold` in src/dictionary.rs."""
    word = re.sub(r"[^a-zāīūṛṝḷḹṃḥṅñṭḍṇśṣ]", "", word.lower().replace("ṁ", "ṃ"))
    word = re.sub(r"[ṅñṇnm](?=[kgcjṭḍtdpb])", "ṃ", word)
    return word.replace("ttv", "tv").replace("cch", "ch")


def markup(body):
    """Pango markup of the body of a record."""
    body = re.sub(r"<(info|listinfo|srs|pcol|shc|shortlong)\b[^>]*/?>", "", body)
    body = body.replace("¦", "").replace("<lex>", "\1").replace("</lex>", "\2")
    out, at = [], 0
    for m in re.finditer(r"<(s|s1|ls|bot|etym|lang|ab|hom|\w+)\b[^>]*>|</(\w+)>|\x01|\x02", body):
        out.append(("text", body[at : m.start()]))
        out.append(("tag", m[0]))
        at = m.end()
    out.append(("text", body[at:]))
    done, inside = [], ""
    for kind, part in out:
        if kind == "text":
            part = html.escape(html.unescape(iast(part) if inside == "s" else part), quote=False)
            if part:
                done.append({"s": f"<i>{part}</i>", "ls": f"<small>{part}</small>", "\1": f"<i>{part}</i>"}.get(inside, part))
        elif part in "\1\2":
            inside = "\1" if part == "\1" else ""
        elif part.startswith("</"):
            inside = ""
        else:
            name = re.match(r"<(\w+)", part)[1]
            inside = name if name in ("s", "ls") else inside
    return re.sub(r"\s+", " ", "".join(done)).strip(" ,;")


def main():
    source, out = sys.argv[1:]
    part = pathlib.Path(out + ".part")
    part.unlink(missing_ok=True)
    db = sqlite3.connect(part)
    db.execute("CREATE TABLE entries(id INTEGER PRIMARY KEY, key TEXT, fold TEXT, head TEXT, senses BLOB)")
    entry, count = None, 0

    def store():
        nonlocal count
        if entry and entry["senses"]:
            count += 1
            db.execute("INSERT INTO entries VALUES (?,?,?,?,?)", (count, entry["key"], fold(entry["key"]), entry["head"], zlib.compress("\n".join(entry["senses"]).encode())))

    for record in pathlib.Path(source).read_text().split("<LEND>"):
        m = re.search(r"<L>[^<]*<pc>[^<]*<k1>([^<]*)<k2>([^<]*)(?:<h>([^<]*))?<e>(\w+)\s*\n(.*)", record, re.S)
        if not m:
            continue
        key, head, homonym, rank, body = m.groups()
        # The letter says a record goes on with the one before
        if entry is None or entry["key"] != iast(key) or not rank[-1].isalpha():
            store()
            entry = {"key": iast(key), "head": iast(head).replace("—", "") + (f" ({homonym})" if homonym else ""), "senses": []}
        sense = markup(body)
        if sense:
            entry["senses"].append(sense)
    store()
    db.execute("CREATE INDEX entries_fold ON entries(fold)")
    db.commit()
    db.close()
    part.replace(out)
    print(count, "entries")


if __name__ == "__main__":
    main()
