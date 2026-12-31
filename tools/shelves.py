"""Which shelf and category of the library each text belongs to.

DharmaNexus files the Buddhist texts by the divisions of the Tibetan canon,
some of which do not say what is in them. Here the shelves are few, each with
its categories.

    python3 tools/shelves.py LIBRARY    sort a library again, in place
"""

import re
import sqlite3
import sys

# The shelves in order, and the categories of each with the prefixes of their files.
# "A/B" is a part B of the category A.
SHELVES = [
    ("Epics", [("Mahābhārata", "GE07"), ("Rāmāyaṇa", "GE09 ramayana")]),
    ("Poetry and drama", [
        ("Poetry", "GK19"), ("Drama", "GK20"), ("Stories", "GK21"), ("Sayings", "GK22"), ("Chronicles", "GK23"),
        ("Poetics", "GK16"), ("Metre", "GK17"), ("Dramaturgy and music", "GK18"),
    ]),
    ("Buddhist scriptures", [
        ("Prajñāpāramitā/Śatasāhasrikā (100,000 lines)", "K02"), ("Prajñāpāramitā/Pañcaviṃśatisāhasrikā (25,000 lines)", "K03"),
        ("Prajñāpāramitā/Aṣṭādaśasāhasrikā (18,000 lines)", "K05"), ("Prajñāpāramitā/Aṣṭasāhasrikā (8,000 lines)", ""),
        ("Prajñāpāramitā/Shorter sūtras", "K06"), ("Prajñāpāramitā/Fragments", "K07"), ("Prajñāpāramitā/Commentaries", "T03"),
        ("Sūtras", "K10 K14"), ("Ratnakūṭa", "K08"), ("Avataṃsaka", "K09"), ("Jātakas and avadānas", "T09"), ("Vinaya", "K01 T08"),
    ]),
    ("Buddhist treatises", [
        ("Madhyamaka", "T04"), ("Yogācāra", "T06"), ("Abhidharma", "T07"), ("Logic (Pramāṇa)", "T11"), ("Hymns", "T01"),
        ("Poems and letters", "T10 T13"), ("Language and metre", "T12"), ("Other treatises", "T05 T16 T17"),
    ]),
    ("Buddhist tantra", [("Tantras", "K12"), ("Commentaries and sādhanas", "T02"), ("Ritual and images", "T14")]),
    ("Veda", [
        ("Ṛgveda", "GV01"), ("Other saṃhitās", "GV00 GV"), ("Brāhmaṇas", "GV02 GV03"), ("Āraṇyakas", "GV04"),
        ("Upaniṣads", "GV05"), ("Vedāṅgas", "GV06"),
    ]),
    ("Purāṇas", [("Bhāgavatapurāṇa", "GP10"), ("Other purāṇas", "GP11 GP12")]),
    ("Śaiva, Vaiṣṇava, Jaina", [
        ("Śaiva", "GR13"), ("Śaiva tantra (Muktabodha)", "MB"), ("Vaiṣṇava", "GR14"), ("Jaina", "GR12"),
    ]),
    ("Philosophy", [
        ("Vedānta", "GSP33"), ("Mokṣopāya and Advaita", "GSP27"), ("Mīmāṃsā", "GSP28"), ("Nyāya", "GSP29"), ("Vaiśeṣika", "GSP32"),
        ("Sāṃkhya", "GSP31"), ("Yoga", "GSP34"), ("Śaiva philosophy", "GSP30"), ("Other philosophy", "GS26 GSP36"),
    ]),
    ("Law, language and sciences", [
        ("Dharmaśāstra", "GSD36 GSD37"), ("Statecraft and crafts", "GS38 GSP35"), ("Kāmaśāstra", "GS39"), ("Grammar", "GS24"), ("Lexicography", "GS25"),
        ("Medicine and alchemy", "GS40"), ("Astronomy, astrology, mathematics", "GS41"),
    ]),
    ("Other", [("Other texts", "XX")]),
]
# Texts that their prefix would put in the wrong place
MOVED = {
    "Prajñāpāramitā/Aṣṭasāhasrikā (8,000 lines)": "K05_bsu049_u",
    "Prajñāpāramitā/Pañcaviṃśatisāhasrikā (25,000 lines)": "K07_pplg202u",
    "Prajñāpāramitā/Shorter sūtras": "K02_bsu057_u",
    "Prajñāpāramitā/Commentaries": "K07_atrisatu",
    "Sūtras": "K07_bsu033_u K07_sukhvylu",
    "Jātakas and avadānas": "K14_mhvastuu K14_svabhupu K14_ahovk1_u K14_ahovk2_u K14_ratnml_u T17_kukalpmu",
    "Madhyamaka": "T16_madhyamakavu T10_ratnavali-phutshang2024 T10_nrat_1_u T10_bsa025_u T10_nrat_2_u T10_nrat_4_u",
    "Logic (Pramāṇa)": "T14_tarkrplu T16_tarkrsau T16_n1289u T17_vtrksopu GSP28_durdhpru GSP28_dhebta_u",
    "Dharmaśāstra": "GS26_ilx_ws_santikamalakarah GS26_ilx_ws_smrtimuktavalih GS26_ilx_ws_jayantikalpah GS26_ilx_ws_tithinirnayah",
    "Hymns": "T09_jatkstpu T16_prasadapratu T17_matpra_u",
    "Poems and letters": "T14_ilx_dsbc_nrtyaprasuti_book_273 T16_n2875u T16_buddhodayaku T16_ilx_dsbc_nalandadahana_book_272",
    "Language and metre": "T17_n2936u T17_n2944u T17_n996u",
    "Commentaries and sādhanas": "K14_n2947u T16_saroruhavaju T16_vajrapradipu T16_n2959u T16_kalacakragau T17_n958u",
    "Mokṣopāya and Advaita": "GSP35_sa_bhAskarakaNTha-mokSopAyaTIkA GSP35_sa_mokSopAya",
}

PLACES = [(shelf, name) for shelf, (_, inside) in enumerate(SHELVES) for name, _ in inside]
PREFIXES = {p: place for place, codes in zip(PLACES, [c for _, inside in SHELVES for _, c in inside]) for p in codes.split()}
FILES = {f: next(p for p in PLACES if p[1] == name) for name, files in MOVED.items() for f in files.split()}


def place(file, title=""):
    """The number of the shelf and the name of the category."""
    rest = re.sub(r"^(SA|itihasa)_", "", file)
    if rest in FILES:
        return FILES[rest]
    prefix = rest.split("_")[0]
    if prefix in ("K10", "K14") and re.search("[aā]vadān", title):
        return PREFIXES["T09"]
    return PREFIXES.get(prefix) or PREFIXES["XX"]


def write(db):
    """The tables of the shelves and categories."""
    db.execute("DROP TABLE IF EXISTS shelves")
    db.execute("DROP TABLE IF EXISTS categories")
    db.execute("CREATE TABLE shelves(id INTEGER PRIMARY KEY, name TEXT)")
    db.execute("CREATE TABLE categories(id INTEGER PRIMARY KEY, shelf INTEGER, name TEXT)")
    db.executemany("INSERT INTO shelves VALUES (?, ?)", [(i, name) for i, (name, _) in enumerate(SHELVES)])
    db.executemany("INSERT INTO categories VALUES (?, ?, ?)", [(i, *p) for i, p in enumerate(PLACES)])


def main():
    db = sqlite3.connect(f"file:{sys.argv[1]}?mode=rw", uri=True, isolation_level=None)
    db.execute("BEGIN IMMEDIATE")
    write(db)
    for work, file, title in db.execute("SELECT id, file, title FROM works").fetchall():
        db.execute("UPDATE works SET shelf = ?, category = ? WHERE id = ?", (*place(file, title), work))
    db.execute("COMMIT")


if __name__ == "__main__":
    main()
