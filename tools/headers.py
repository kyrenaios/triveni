"""The catalogue cards that Muktabodha puts before its e-texts: the notice of
the library, then fields from the catalogue number to the country. They are no
part of the work; the text pane has the source, and the licence of today."""

import re

FIELD = re.compile(
    r"^\W*(?:catalog(?:ue)?\s*(?:number|no)|(?:uniform|main|secondary)\s*title|title|author|commentator|editor|description|notes?|"
    r"publisher|publication\s*(?:year|city|country)|(?:country|city|year)\s*of\s*publication|manuscript\s*\w*|revision\s*\w*)\s*:",
    re.I,
)
NOTICE = re.compile(r"muktabodha|private study|under any circumstances|republished|data-?\s?entered|all rights reserved", re.I)
LAST = re.compile(r"publication\s*country|country\s*of\s*publication", re.I)
MOST = 80


PAGE = re.compile(r"^\W*(?:p(?:age|\.)\s*1\s*[abrv]?\s*\)?|1\s*[abrv]?\s*\))\W*$", re.I)


def length(lines):
    """How many lines at the start are such a card, with the number of the
    first page after it; 0 if there is none."""
    end = card(lines)
    return end + 1 if 0 < end < len(lines) and PAGE.search(lines[end]) else end


def card(lines):
    head = lines[:MOST]
    if not any(re.search("uktabodha", x, re.I) for x in head):
        return 0
    # One has its notice as lines of a list
    starred = next((i for i, x in enumerate(head) if not x.startswith("* ")), 0)
    if starred and any("uktabodha" in x for x in head[:starred]):
        return starred
    ends = [i for i, x in enumerate(head) if LAST.search(x)]
    if ends and sum(bool(FIELD.search(x)) for x in head[: ends[0] + 1]) >= 3:
        # A card for each of two volumes may follow the other
        end = ends[0]
        for i in ends[1:]:
            if all(FIELD.search(x) or NOTICE.search(x) or not re.search(r"\w", x) for x in head[end + 1 : i + 1]):
                end = i
        return end + 1
    # A notice without the fields
    end = max((i for i, x in enumerate(head) if NOTICE.search(x) or FIELD.search(x)), default=-1)
    return end + 1 if end >= 0 and end < 25 else 0


def without(english):
    """A translation from where its card ends."""
    ends = [m.end() for m in re.finditer(r"(?:publication\s*country|country\s*of\s*publication)\s*:\s*(?:United States(?: of America)?|[A-Z]\w+)[.,;]?", english[:4000], re.I)]
    rest = english[ends[-1]:].strip() if ends else english
    rest = re.sub(r"^\* Revision.*?Transliteration of the\s+", "", rest, flags=re.S)
    return re.sub(r"^[(\[]?(?:p\.|page)\s*1\s*[abrv]?\s*[)\]]?[:.]?\s+(?=\S)", "", rest, flags=re.I)
