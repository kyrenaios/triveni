#!/usr/bin/env python3
"""Which texts may be passed on with Triveni, and why.

    cleared.py [--cache DIR] > data/sources.tsv

A line for each text: its name, its source, 1 if the library that we publish has
it, the terms or the reason, the kilobytes to download and the folders of its
translations. What has a 0 is fetched by each user from
DharmaNexus; see tools/get.py.

A text is cleared if its source gives a licence to pass it on, or if the
edition it was typed or scanned from is of 1930 or before, and so in the public
domain in the United States. The licences are read from the catalogue of
DharmaNexus, and from the headers of GRETIL's TEI files and SARIT's, which are
in DIR/licences.
"""

import argparse
import json
import os
import pathlib
import re
import sys

import library

LAST_YEAR = 1930
NC_SA = "CC BY-NC-SA 4.0"
# GRETIL has these in one file, DharmaNexus in many
WHOLE = {r"ram_\d\d_u": "sa_rAmAyaNa", r"bhp_\d\du": "sa_bhAgavatapurANa"}
# Editions that went on after the year named
LATER = {"SA_GE07_mbh_01_u"}
CC = re.compile(r"creativecommons\.org/licenses/([a-z-]+)/(\d\.\d)|\bCC[ -](BY(?:-[A-Z]{2})*)[ -](\d\.\d)", re.I)
# Not a book but somebody's work of today, whatever years it names
RECENT = re.compile(r"unpublished|manuscript|transcri|transcript|eclectic|collat|digital|born-digital|dissertation|critical edition by|working", re.I)
# The key of a source: what its name in the catalogue begins with
SOURCES = [
    ("gretil", "GRETIL"), ("wikisource", "Sanskrit Wikisource"), ("scans", "OCR / Dharmamitra"), ("scans", "Dharmamitra"),
    ("muktabodha", "Muktabodha"), ("harimoto", "Kengo Harimoto"), ("dsbc", "Digital Sanskrit Buddhist Canon"),
    ("texas", "University of Texas"), ("hamburg", "Etexts provided by Indologists at the University of Hamburg"),
    ("sarit", "SARIT"), ("prakrit", "Prakrit Digital Text Project"), ("suttacentral", "SuttaCentral"), ("olivelle", "Patrick Olivelle"),
]


def stem(name):
    """The name without the number of its part, or what tells an index of
    padas from the text."""
    name = re.sub(r"(_?\d+(-\d+)?)*_?_?p?[aubc]?_?u?$", "", name)
    return re.sub(r"_?p?[aub]?u?$", "", name)


def gretil(folder):
    """The older names of the files that GRETIL has under its licence, and the
    names of the files themselves."""
    old, new = set(), set()
    for file in folder.glob("*.xml"):
        text = file.read_text(errors="replace")
        if "by-nc-sa/4.0" not in text:
            continue
        new.add(file.stem.casefold())
        link = re.search(r'conversion of GRETIL.{0,80}?<ref target="[^"]*/([^"/]+)\.html?"', text, re.S)
        if link:
            old.add(link[1].casefold())
    return old, new


def year(meta):
    """The latest year that the line on the edition names, if it says."""
    # What "the edition" is not certain to be does not count, nor numbers of manuscripts
    lines = re.findall(r"\*\*Edition(?: used \(determined\))?:\*\* *([^\n]+)", meta)
    # Not the years of an author, or of a Vikrama era beside ours
    if not lines or RECENT.search(lines[0]) or not re.search(r"\bed(?:s|ited|n)?\b|edition|press|series|publish|samskarta|verlag|journal", lines[0], re.I):
        return None
    years = [int(y) for line in lines[:1] for y in re.findall(r"(?<![\d–-])(?<!Toh )(?<!T\. )(1[5-9]\d\d|20[0-2]\d)(?!\d)", line)]
    return max(years, default=None)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--cache", type=pathlib.Path, default=pathlib.Path("~/.cache/triveni").expanduser())
    cache = p.parse_args().cache
    old, new = gretil(cache / "licences/gretil")
    stems = {stem(n) for n in old if len(stem(n)) >= 4}
    for entry in json.loads((cache / "SA_files.json").read_text()):
        name, meta = entry["filename"], entry.get("raw_metadata") or ""
        if name in library.DROPPED:
            continue
        said = re.search(r"\*\*Source[^*]*:\*\* *([^\n]+)", meta)
        said = said[1] if said else ""
        source = next((key for key, start in SOURCES if said.startswith(start)), "others")
        # A licence may be for the markup alone, by those who gathered the texts
        own = "\n".join(line for line in meta.splitlines() if not re.search(r"markup|metadata|catalog", line, re.I))
        licence, printed = CC.search(own), year(meta)
        terms = ""
        if licence and "nd" not in (licence[1] or licence[3]).lower():
            terms = f"CC {(licence[1] or licence[3]).upper()} {licence[2] or licence[4]}"
        elif source == "gretil":
            link = re.search(r"gretil[^)\s\]]*/([^/)\s\]]+)\.(?:html?|xml|txt)", meta)
            link = link[1].casefold() if link else ""
            whole = next((w for pattern, w in WHOLE.items() if re.fullmatch(pattern, link)), "").casefold()
            if link and (link in old or link in new or whole in new or stem(link) in stems):
                terms = NC_SA
        elif source == "muktabodha":
            terms = "CC BY-NC 4.0"  # All of them, by the notice of 3 July 2024 to the Indology list
        elif source == "sarit":
            terms = "CC BY-SA"  # Every header has it, in version 3.0 or 4.0
        # The Digital Sanskrit Buddhist Canon gives no open licence for its files and asks for
        # permission: what comes from it directly is left to each user, whatever the age of the book
        if not terms and source != "dsbc" and name not in LATER and printed and printed <= LAST_YEAR:
            terms = f"public domain: edition of {printed}"
        english = sorted((cache / "nexus/translations").glob(f"*~{name}.json.gz"))
        files = [f for f in [cache / f"nexus/segments/{name}.json.gz", *english] if f.exists()]
        size = sum(f.stat().st_size for f in files) // 1024 + 1
        print(name, source, int(bool(terms)), terms or "no licence found", size, ",".join(f.name.partition("~")[0] for f in english), sep="\t")


if __name__ == "__main__":
    sys.exit(main())
