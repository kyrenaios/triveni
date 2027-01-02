#!/usr/bin/env python3
"""The Tibetan dictionaries for Triveni, each in a file of its own, for each has
terms of its own.

    tibetan.py hopkins HopkinsDict.xml OUT_DIR
    tibetan.py 84000 glossary-download.xml OUT_DIR
    tibetan.py mahavyutpatti mahavyutpatti.dila.tei.p5.xml OUT_DIR

The first and the last are the TEI of Dharma Drum Buddhist College (DILA); the
other is what 84000 had for download in February 2024, under CC BY.
"""

import html
import pathlib
import re
import sqlite3
import sys
import xml.etree.ElementTree as ET
import zlib

TEI = "{http://www.tei-c.org/ns/1.0}"
EFT = "{http://read.84000.co/ns/1.0}"
LANG = "{http://www.w3.org/XML/1998/namespace}lang"
CREDITS = {
    "hopkins": {
        "title": "Jeffrey Hopkins, Tibetan-Sanskrit-English Dictionary, 2011",
        "source": "https://glossaries.dila.edu.tw/glossaries/JHK?locale=en",
        "licence": "https://creativecommons.org/licenses/by-sa/3.0/",
        "changes": "Laid out anew for Triveni: entries under each of their headwords, notes of typesetting taken out.",
    },
    "84000": {
        "title": "84000: Translating the Words of the Buddha, combined glossary, 25 February 2024",
        "source": "https://84000.co/",
        "licence": "https://creativecommons.org/licenses/by/4.0/",
        "changes": "Laid out anew for Triveni: the same definition from several texts is given once, and of the texts only the numbers are kept.",
    },
    "mahavyutpatti": {
        "title": "Mahāvyutpatti, electronic text by Dharma Drum Buddhist College",
        "source": "https://glossaries.dila.edu.tw/glossaries/MVP?locale=en",
        "licence": "https://creativecommons.org/publicdomain/mark/1.0/",
        "changes": "Laid out anew for Triveni, with the corrections of DILA in place of what they correct.",
    },
}
# As a release has them
FILES = [f"{name}.sqlite" for name in CREDITS]


def fold(word):
    """A headword as it is looked up. The same as `fold` in src/tibetan.rs."""
    word = re.sub("[’‘ʼ`]", "'", word).replace("+", "")
    return " ".join(re.sub(r"[/|_]", " ", word).split())


def clean(text):
    """Without what the database it comes from left in it."""
    text = text.replace('""', '"').replace("#", "")
    text = re.sub(r"\s+", " ", text).strip()
    # A quotation mark at the end that nothing opens
    return text[:-1].rstrip() if text.count('"') % 2 and text.endswith('"') else text


def said(element, tag):
    found = element.find(TEI + tag)
    return clean("".join(found.itertext())) if found is not None else ""


def markup(text):
    """Escaped, with the sources that stand in braces in it made small."""
    return re.sub(r"\s*\{([^{}]+)\}\s*", r" <small>\1</small> ", html.escape(text, quote=False)).strip()


def quoted(cit):
    """What is quoted, and who has it where that is not Hopkins."""
    text, by = said(cit, "quote"), said(cit, "bibl")
    if by and not re.fullmatch(r"[A-Z][A-Za-z]*(, ?[A-Z][A-Za-z]*)*", by):
        # Part of the text that came to stand there
        text, by = f"{by} {text}", ""
    return markup(text), "" if by == "Hopkins" else by.replace(",", ", ").replace("  ", " ")


def lines(entry):
    """Pango markup of an entry, a line for each of its parts."""
    english, sanskrit, rest = [], [], []
    for cit in entry.iter(TEI + "cit"):
        kind = cit.get("type")
        text, by = quoted(cit)
        small = f" <small>{by}</small>" if by else ""
        if kind == "translation" and text:
            if cit.get(LANG) == "san":
                sanskrit.append(f"<i>{text}</i>{small}")
            else:
                english.append((bool(by), text + small))
        elif kind in ("definition", "division", "example", "synonym"):
            parts = [markup(clean("".join(q.itertext()))) for q in cit.findall(TEI + "quote")]
            tongue = [q.get(LANG) or cit.get(LANG) for q in cit.findall(TEI + "quote")]
            parts = [f"<i>{p}</i>" if t == "bod" else p for p, t in zip(parts, tongue) if p]
            if parts:
                rest.append(f"<b>{kind.capitalize()}</b> " + " — ".join(parts))
    # Hopkins's own first
    out = [text for _, text in sorted(english, key=lambda e: e[0])]
    if sanskrit:
        out.append("<b>Sanskrit</b> " + ", ".join(sanskrit))
    forms = [clean(i.text or "") for i in entry.iter(TEI + "item")]
    forms = list(dict.fromkeys(f for f in forms if re.fullmatch(r"[a-z'./ ]+", f)))
    if forms:
        out.append("<b>Forms</b> <i>" + html.escape(", ".join(forms), quote=False) + "</i>")
    out += rest
    for note in entry.iter(TEI + "note"):
        text = re.sub(r"^Comment:\s*", "", clean("".join(note.itertext())))
        if text:
            out.append("<b>Comment</b> " + markup(text))
    return out


def hopkins(source):
    """(keys, head, lines) of each entry."""
    for entry in ET.parse(source).iter(TEI + "entry"):
        head, body = said(entry, "form"), lines(entry)
        if body:
            yield head.split(";"), head, body


def texts(refs):
    """The numbers of these texts, with links to them."""
    found = {}
    for ref in refs:
        toh, link = ref.find(EFT + "toh"), ref.find(EFT + "link")
        if toh is not None and link is not None:
            found.setdefault(toh.text, link.get("href"))
    out = [f'<a href="{html.escape(link)}">Toh {html.escape(toh)}</a>' for toh, link in list(found.items())[:3]]
    more = f" and {len(found) - 3} more" if len(found) > 3 else ""
    return f" <small>{', '.join(out)}{more}</small>" if out else ""


def eft(source):
    """The same of 84000, what it calls a term before the places and people."""
    order = ["term", "text", "place", "person"]
    found = []
    for term in ET.parse(source).getroot().iter(EFT + "term"):
        def all_of(tag):
            return list(dict.fromkeys(filter(None, (clean(e.text or "").replace("\u00ad", "") for e in term.findall(EFT + tag)))))
        kinds = [k.removeprefix("eft:") for k in all_of("type")]
        refs = term.findall(EFT + "ref")
        named = [k for k in kinds if k != "term"]
        head = "; ".join(all_of("translation")) + (f" ({', '.join(named)})" if named else "")
        body = [f"<b>{name}</b> <i>{html.escape(', '.join(words), quote=False)}</i>" for name, words in (("Sanskrit", all_of("sanskrit")), ("Pali", all_of("pali"))) if words]
        if chinese := all_of("chinese"):
            body.append(f"<b>Chinese</b> {html.escape(', '.join(chinese), quote=False)}")
        body += [html.escape(d, quote=False) for d in all_of("definition")]
        definitions = {}
        for ref in refs:
            for d in ref.findall(EFT + "definition"):
                if text := clean("".join(d.itertext())).replace("\u00ad", ""):
                    definitions.setdefault(text, []).append(ref)
        body += [html.escape(d, quote=False) + texts(of) for d, of in definitions.items()]
        body.append(f'<small><a href="{html.escape(term.get("href"))}">At 84000</a></small>')
        # One has two words in it, and one a part of its title in brackets
        keys = [re.sub(r"[\[\]]", "", k) for w in all_of("wylie") for k in w.split(",")]
        found.append((min(map(order.index, kinds), default=0), -len(refs), keys, head, body))
    for _, _, keys, head, body in sorted(found, key=lambda f: f[:2]):
        yield keys, head, body


def corrected(element):
    """Its text, with what DILA corrected in it and without the errors."""
    if element.tag in (TEI + "sic", TEI + "del"):
        return ""
    return (element.text or "") + "".join(corrected(e) + (e.tail or "") for e in element)


def variants(wylie):
    """The words in "a b (a c)": the variant too if it is as long."""
    inner = re.findall(r"\(([^()]*)\)", wylie)
    outer = re.sub(r"\([^()]*\)", " ", wylie)
    return [w.replace("shā kya", "shAkya").replace("ā", "A") for w in [outer, *(i for i in inner if len(i.split()) >= len(outer.split()))]]


def mahavyutpatti(source):
    """The same of the Mahāvyutpatti, under its Sanskrit."""
    for entry in ET.parse(source).iter(TEI + "entry"):
        quotes = {"zho-Hant": [], "bod-Latn": []}
        for cit in entry.iter(TEI + "cit"):
            if cit.get(LANG) in quotes:
                quotes[cit.get(LANG)].append(" ".join(corrected(cit).split()))
        sanskrit = [" ".join(corrected(o).split()) for o in entry.iter(TEI + "orth") if o.get(LANG) == "san-Latn"]
        chinese = list(dict.fromkeys(filter(None, quotes["zho-Hant"])))
        body = [f"<b>Chinese</b> {html.escape('，'.join(chinese), quote=False)}"] if chinese else []
        if any(sanskrit):
            yield [k for w in quotes["bod-Latn"] for k in variants(w)], ", ".join(filter(None, sanskrit)), body


def main():
    name, source, folder = sys.argv[1:]
    entries = {"hopkins": hopkins, "84000": eft, "mahavyutpatti": mahavyutpatti}[name]
    out = pathlib.Path(folder) / f"{name}.sqlite"
    part = out.with_name(out.name + ".part")
    part.unlink(missing_ok=True)
    db = sqlite3.connect(part)
    db.execute("CREATE TABLE entries(id INTEGER PRIMARY KEY, key TEXT, head TEXT, senses BLOB)")
    db.execute("CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT)")
    db.executemany("INSERT INTO meta VALUES (?,?)", CREDITS[name].items())
    count = 0
    for keys, head, body in entries(source):
        count += 1
        packed = zlib.compress("\n".join(body).encode(), 9)
        for key in dict.fromkeys(filter(None, map(fold, keys))):
            db.execute("INSERT INTO entries(key, head, senses) VALUES (?,?,?)", (key, head, packed))
    db.execute("CREATE INDEX entries_key ON entries(key)")
    db.commit()
    db.execute("VACUUM")
    db.close()
    part.replace(out)
    print(count, "entries")


if __name__ == "__main__":
    main()
