#!/usr/bin/env python3
"""Get the texts of Triveni: the library that comes with it, and what each user
has to fetch from its source.

    get.py start             the library and the dictionary, from our releases
    get.py list              the sources, and what there is of each
    get.py add SOURCE        fetch the texts of a source and put them in
    get.py remove SOURCE     take them out again, with the files
    get.py refresh [SOURCE]  make those anew that our corrections have changed
    get.py update            take in the library of this release, where that at
                             hand is older; what was downloaded from a source stays
    get.py tibetan           the Tibetan dictionaries alone, from our releases
    get.py ours              which of our translations GitHub has newer than here
    get.py ours --texts A B  fetch these of them, for the program to take in

It writes one JSON object to a line: {"what", "at", "of"} as it goes on, then
{"done"} or {"error"}. What was fetched stays in DATA/downloads, so that it goes
on where it was, and so that a text can be made anew, with our corrections of
that day, without fetching it again. The texts are made by library.py, which is
what made those that come with Triveni.
"""

import argparse
import collections
import concurrent.futures
import gzip
import hashlib
import json
import os
import pathlib
import shutil
import signal
import sqlite3
import subprocess
import sys
import threading
import urllib.error
import urllib.parse
import urllib.request
import zipfile

import library
import tibetan

HERE = pathlib.Path(__file__).resolve().parent
SHARE = HERE.parent
AGENT = "triveni (a reader of Sanskrit texts)"
RAW = "https://raw.githubusercontent.com/dharmamitra"
# Our translations as they are today, which may be newer than the program
OURS = "https://raw.githubusercontent.com/kyrenaios/triveni/main/translations/"
ENDED = threading.Event()
# Name, home page, and why it does not come with Triveni
SOURCES = {
    "dsbc": ("Digital Sanskrit Buddhist Canon", "https://www.dsbcproject.org/", "The works are old and free, but these files come with no open licence, and it asks for permission before they are copied."),
    "scans": ("Dharmamitra’s own scans", "https://github.com/dharmamitra/dharmanexus-sanskrit", "Newer editions, or none known, and no licence stated."),
    "harimoto": ("Kengo Harimoto’s e-texts", "https://github.com/dharmamitra/dharmanexus-sanskrit", "Newer editions, or none known, and no licence stated."),
    "gretil": ("GRETIL, the rest", "https://gretil.sub.uni-goettingen.de/", "Files for reference only, among them the critical Mahābhārata."),
    "others": ("Other texts", "https://github.com/dharmamitra/dharmanexus-sanskrit", "Newer editions, and no licence stated."),
    "modern": ("Newer printed translations", "https://github.com/dharmamitra/mitrasamgraha-dataset", "English by people whose books may still be in copyright. They are added to texts that you have."),
}


# The release before libraries had its name in them
FIRST = "texts-1"


def say(**what):
    print(json.dumps(what, ensure_ascii=False), flush=True)


def data():
    base = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    return pathlib.Path(base) / "triveni"


def library_path():
    return pathlib.Path(os.environ.get("TRIVENI_LIBRARY") or data() / "library.sqlite")


def reach(url, start=0, gzipped=False):
    head = {"User-Agent": AGENT}
    if start:
        head["Range"] = f"bytes={start}-"
    if gzipped:
        head["Accept-Encoding"] = "gzip"
    return urllib.request.urlopen(urllib.request.Request(url, headers=head), timeout=60)


def whole(path, known):
    """Whether a file is what the release says."""
    if not path.exists() or path.stat().st_size != known["size"]:
        return False
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest() == known["sha256"]


def fetch_big(url, path, known, what):
    """A file of the release, going on where it stopped."""
    if whole(path, known):
        return
    part = path.with_name(path.name + ".download")
    for _ in range(5):
        at = part.stat().st_size if part.exists() else 0
        if at > known["size"]:
            part.unlink()
            at = 0
        if at < known["size"]:
            try:
                with reach(url, at) as answer:
                    if at and answer.status != 206:
                        at = 0
                    with open(part, "ab" if at else "wb") as f:
                        while block := answer.read(1 << 20):
                            f.write(block)
                            at += len(block)
                            say(what=what, at=at, of=known["size"])
            except (urllib.error.URLError, TimeoutError, ConnectionError) as e:
                if isinstance(e, urllib.error.HTTPError) and e.code < 500:
                    raise
                ENDED.wait(3)
                continue
        if part.stat().st_size == known["size"]:
            say(what=f"Checking {what[0].lower()}{what[1:]}", at=0, of=0)
            if whole(part, known):
                part.replace(path)
                return
            part.unlink()
    raise RuntimeError(f"{path.name} did not come whole. Try again later")


def fetch_small(url, path):
    """A file of a source: JSON, or a table, kept packed."""
    if path.exists():
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    for attempt in range(4):
        if ENDED.is_set():
            return
        try:
            with reach(url, gzipped=path.suffix == ".gz") as answer:
                body = answer.read()
                packed = answer.headers.get("Content-Encoding") == "gzip"
            break
        except (urllib.error.URLError, TimeoutError, ConnectionError) as e:
            if attempt == 3 or isinstance(e, urllib.error.HTTPError) and e.code in (403, 404):
                raise RuntimeError(f"{urllib.parse.unquote(url)}: {e}") from e
            ENDED.wait(2 * (attempt + 1))
    plain = gzip.decompress(body) if packed else body
    if path.name.endswith(".json.gz"):
        json.loads(plain)
    part = path.with_name(path.name + ".download")
    part.write_bytes((body if packed else gzip.compress(plain, 6)) if path.suffix == ".gz" else plain)
    part.replace(path)


class Sources:
    def __init__(self):
        self.downloads = json.loads((SHARE / "data/downloads.json").read_text())
        # To try a release before it is out
        self.downloads["release"]["at"] = os.environ.get("TRIVENI_RELEASE") or self.downloads["release"]["at"]
        self.cache = data() / "downloads"
        self.texts = collections.defaultdict(list)
        self.size, self.models = {}, {}
        for line in (SHARE / "data/sources.tsv").read_text().splitlines():
            name, source, free, _, size, models = line.split("\t")
            self.size[name], self.models[name] = int(size) * 1024, [m for m in models.split(",") if m]
            if free == "0" and self.size[name] > 1024:
                self.texts[source if source in SOURCES else "others"].append(name)
        self.texts["modern"] = self.downloads["newer"]
        self.present, self.made, self.newer, self.tag = set(), {}, set(), None
        if library_path().exists():
            db = sqlite3.connect(f"file:{library_path()}?mode=ro", uri=True)
            self.present = {f for f, in db.execute("SELECT file FROM works")}
            if db.execute("SELECT 1 FROM sqlite_master WHERE name = 'made'").fetchone():
                self.made = dict(db.execute("SELECT file, fixes FROM made"))
            self.tag = (db.execute("SELECT value FROM meta WHERE key = 'release'").fetchone() or [FIRST])[0]
            self.newer = {f for f, by in db.execute("SELECT file, by FROM versions v JOIN works w ON w.id = v.work WHERE kind = 'human'") if not library.is_old(by)}
            db.close()

    def has(self, source, name):
        return name in (self.newer if source == "modern" else self.present)

    def files(self, name):
        """What library.py needs for a text: its address and its place."""
        at = self.downloads["nexus"]
        quoted = urllib.parse.quote(name)
        yield f"{RAW}/dharmanexus-sanskrit/{at}/segments/{quoted}.json", self.cache / f"nexus/segments/{name}.json.gz"
        for model in self.models[name]:
            yield f"{RAW}/dharmanexus-sanskrit/{at}/translations/{model}/{quoted}.json", self.cache / f"nexus/translations/{model}~{name}.json.gz"

    def printed(self, name):
        for file in self.downloads["printed"].get(name, []):
            url = f"{RAW}/mitrasamgraha-dataset/{self.downloads['mitrasamgraha']}/data/{urllib.parse.quote(file)}"
            yield url, self.cache / "mitra/mitrasamgraha-dataset/data" / file

    def kept(self, source):
        """The files of a source on the disk."""
        out = [path for name in self.texts[source] for _, path in self.files(name) if path.exists()]
        if source == "modern":
            out += [path for name in self.texts[source] for _, path in self.printed(name) if path.exists()]
        return out

    def behind(self, source):
        """The texts that our corrections have changed since they were made here."""
        return [n for n in self.texts[source] if self.has(source, n) and n in self.made and self.made[n] != library.fixes(n) and all(p.exists() for _, p in self.files(n))]

    def list(self):
        return [
            {
                "key": key, "name": name, "link": link, "why": why,
                "texts": len(self.texts[key]),
                "here": sum(self.has(key, n) for n in self.texts[key]),
                "size": sum(self.size[n] for n in self.texts[key]),
                "kept": sum(p.stat().st_size for p in self.kept(key)),
                "behind": len(self.behind(key)),
            }
            for key, (name, link, why) in SOURCES.items()
        ]

    def no_tibetan(self):
        """The size of the Tibetan dictionaries that the release has and that are
        not here."""
        files = self.downloads["release"]["files"]
        sizes = {data() / name: files[name]["size"] for name in tibetan.FILES if name in files}
        return sum(size for path, size in sizes.items() if not (path.exists() and path.stat().st_size == size))

    def tibetan(self):
        release = self.downloads["release"]
        for name in tibetan.FILES:
            if known := release["files"].get(name):
                fetch_big(release["at"] + name, data() / name, known, "The Tibetan dictionaries")

    def update(self):
        """The library of this release in place of an older one, text by text."""
        release = self.downloads["release"]
        fetch_big(release["at"] + "dictionary.sqlite", data() / "dictionary.sqlite", release["files"]["dictionary.sqlite"], "The dictionary")
        self.tibetan()
        if self.tag != release["tag"]:
            new = library_path().with_name("library.new.sqlite")
            fetch_big(release["at"] + "library.sqlite", new, release["files"]["library.sqlite"], "The new texts")
            self.take(new, release["tag"])
            new.unlink()
        self.drop()
        # Newer translations that were in these texts, and our corrections to the others
        again = [n for n in self.texts["modern"] if n in self.newer and n not in Sources().newer and all(p.exists() for _, p in self.files(n))]
        self.build(again)
        for key in SOURCES:
            self.build(Sources().behind(key))

    def drop(self):
        """Takes out the texts that are no longer among ours."""
        db = sqlite3.connect(library_path(), timeout=30)
        for name in library.DROPPED:
            for work, in db.execute("SELECT id FROM works WHERE file = ?", (name,)).fetchall():
                for table, key in (("versions", "work"), ("pages", "work"), ("bodies", "work"), ("works", "id")):
                    db.execute(f"DELETE FROM {table} WHERE {key} = ?", (work,))
            db.execute("DELETE FROM made WHERE file = ?", (name,))
        db.commit()
        db.close()

    def take(self, new, tag):
        db = sqlite3.connect(library_path(), timeout=30)
        db.execute("ATTACH ? AS new", (str(new),))
        db.execute("CREATE TABLE IF NOT EXISTS made(file TEXT PRIMARY KEY, fixes TEXT)")
        changed = [f for f, in db.execute("SELECT n.file FROM new.made n LEFT JOIN main.made m ON m.file = n.file WHERE m.fixes IS NOT n.fixes ORDER BY n.file")]
        # Some at a time, each text whole: it goes on from there if it is stopped
        for i in range(0, len(changed), 40):
            say(what="Putting in the new texts", at=i, of=len(changed))
            for name in changed[i : i + 40]:
                old = db.execute("SELECT id FROM main.works WHERE file = ?", (name,)).fetchone()
                theirs = db.execute("SELECT id FROM new.works WHERE file = ?", (name,)).fetchone()[0]
                mine = old[0] if old else theirs
                if not old and db.execute("SELECT 1 FROM main.works WHERE id = ?", (mine,)).fetchone():
                    mine = db.execute("SELECT max(id) + 1 FROM main.works").fetchone()[0]
                for table, key in (("versions", "work"), ("pages", "work"), ("bodies", "work"), ("works", "id")):
                    db.execute(f"DELETE FROM main.{table} WHERE {key} = ?", (mine,))
                    columns = [c[1] for c in db.execute(f"PRAGMA new.table_info({table})") if c[1] != key]
                    db.execute(f"INSERT INTO main.{table}({key}, {', '.join(columns)}) SELECT ?, {', '.join(columns)} FROM new.{table} WHERE {key} = ?", (mine, theirs))
                db.execute("INSERT OR REPLACE INTO main.made SELECT file, fixes FROM new.made WHERE file = ?", (name,))
            db.commit()
        for table in ("shelves", "categories"):
            db.execute(f"DELETE FROM main.{table}")
            db.execute(f"INSERT INTO main.{table} SELECT * FROM new.{table}")
        db.execute("INSERT OR REPLACE INTO main.meta VALUES ('release', ?)", (tag,))
        db.commit()
        db.close()

    def common(self):
        """What the texts of all sources need: the catalogue, and what of the
        Tibetan and Chinese goes with which passage."""
        release = self.downloads["release"]
        self.cache.mkdir(parents=True, exist_ok=True)
        fetch_small(f"{RAW}/dharmanexus-sanskrit/{self.downloads['nexus']}/SA_files.json", self.cache / "SA_files.json")
        if not (self.cache / "matches").exists():
            packed = self.cache / "parallels.zip"
            fetch_big(release["at"] + packed.name, packed, release["files"][packed.name], "Tibetan and Chinese parallels")
            part = self.cache / "parallels.part"
            shutil.rmtree(part, ignore_errors=True)
            with zipfile.ZipFile(packed) as z:
                z.extractall(part)
            shutil.copytree(part / "zh", self.cache / "zh", dirs_exist_ok=True)
            (part / "matches").rename(self.cache / "matches")
            shutil.rmtree(part)
            packed.unlink()

    def fetch(self, wanted):
        """Those of [(address, place, size)] that are not there."""
        wanted = [w for w in wanted if not w[1].exists()]
        total, at = sum(w[2] for w in wanted), 0
        # Few at a time: it is somebody's server
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            jobs = {pool.submit(fetch_small, url, path): size for url, path, size in wanted}
            try:
                for job in concurrent.futures.as_completed(jobs):
                    job.result()
                    at += jobs[job]
                    say(what="Downloading", at=at, of=total)
            except BaseException:
                ENDED.set()
                pool.shutdown(cancel_futures=True)
                raise

    def build(self, names):
        """Put texts into the library, a part at a time, with our corrections."""
        for i in range(0, len(names), 60):
            say(what="Preparing the texts", at=i, of=len(names))
            jobs = str(max(1, min(4, (os.cpu_count() or 2) - 1)))
            command = [sys.executable, "-B", str(HERE / "library.py"), str(library_path()), "--cache", str(self.cache), "--jobs", jobs, "--update", ",".join(names[i : i + 60])]
            done = subprocess.run(command, capture_output=True, text=True)
            if done.returncode:
                raise RuntimeError((done.stderr.strip() or "the texts could not be prepared").splitlines()[-1])

    def add(self, source):
        names = [n for n in self.texts[source] if not self.has(source, n)]
        self.common()
        wanted = [(url, path, self.size[n] // (1 + len(self.models[n]))) for n in names for url, path in self.files(n)]
        # The older printed translations of these texts as well
        wanted += [(url, path, 1 << 19) for n in names for url, path in self.printed(n)]
        self.fetch(wanted)
        self.build(names)

    def remove(self, source):
        names = [n for n in self.texts[source] if self.has(source, n)]
        if source == "modern":
            db = sqlite3.connect(library_path())
            newer = {who for _, _, who in library.HUMAN if not library.is_old(who)}
            rows = [(w, n) for w, n, by, f in db.execute("SELECT work, n, by, file FROM versions v JOIN works ON works.id = v.work WHERE kind = 'human'") if by in newer and f in names]
            db.executemany("DELETE FROM bodies WHERE work = ? AND version = ?", rows)
            db.executemany("DELETE FROM versions WHERE work = ? AND n = ?", rows)
        else:
            db = sqlite3.connect(library_path())
            for name in names:
                work = db.execute("SELECT id FROM works WHERE file = ?", (name,)).fetchone()
                for table in ("versions", "pages", "bodies"):
                    db.execute(f"DELETE FROM {table} WHERE work = ?", work)
                db.execute("DELETE FROM works WHERE file = ?", (name,))
        db.commit()
        db.close()
        for path in self.kept(source):
            path.unlink()

    def refresh(self, source):
        for key in [source] if source else SOURCES:
            self.build(self.behind(key))

    def start(self):
        release = self.downloads["release"]
        data().mkdir(parents=True, exist_ok=True)
        self.tibetan()
        for file, place, what in (("dictionary.sqlite", data() / "dictionary.sqlite", "The dictionary"), ("library.sqlite", library_path(), "The texts")):
            # Never over a library that is there
            if not place.exists():
                fetch_big(release["at"] + file, place, release["files"][file], what)


def our_sums():
    """The sums of our translations here, each as the file it would be."""
    path = pathlib.Path(os.environ.get("TRIVENI_TRANSLATIONS") or data() / "translations.sqlite")
    if not path.exists():
        return {}
    texts = collections.defaultdict(list)
    db = sqlite3.connect(f"file:{urllib.parse.quote(str(path))}?mode=ro", uri=True)
    for file, segs, en, model, prompt, at in db.execute("SELECT file, segs, en, model, prompt, at FROM units ORDER BY file, n"):
        texts[file].append(json.dumps({"segs": segs.split("\n"), "en": en, "model": model, "prompt": prompt, "translated_at": at}, ensure_ascii=False))
    db.close()
    return {file: hashlib.sha256(("[\n" + ",\n".join(lines) + "\n]\n").encode()).hexdigest() for file, lines in texts.items()}


def ours(wanted):
    """What GitHub has of our translations that is not here; or fetch some of it."""
    at = os.environ.get("TRIVENI_OURS") or OURS
    with reach(at + "published.json") as answer:
        known = json.loads(answer.read(1 << 20))
    here = our_sums()
    if not wanted:
        # "changed" is a copy that we never published: its user's own
        have = {n: "none" if n not in here else "older" if here[n] in k["before"] else "changed" for n, k in known.items() if here.get(n) != k["sha256"]}
        say(done=True, ours=[{"file": n, "have": h} for n, h in have.items()])
        return
    folder = data() / "downloads/ours"
    folder.mkdir(parents=True, exist_ok=True)
    files = []
    for name in wanted:
        if "/" in name or not name.startswith("SA_") or name not in known:
            raise RuntimeError(f"there is no translation of {name}")
        path = folder / f"{name}.json"
        fetch_big(at + urllib.parse.quote(path.name), path, known[name], "Our translations")
        files.append(str(path))
    say(done=True, files=files)


def stop(*_):
    ENDED.set()
    # What it runs is ended with it, and the library stays as it was
    raise SystemExit(130)


def main():
    signal.signal(signal.SIGTERM, stop)
    p = argparse.ArgumentParser()
    p.add_argument("do", choices=["start", "list", "add", "remove", "refresh", "update", "tibetan", "ours"])
    p.add_argument("source", nargs="?", choices=list(SOURCES))
    p.add_argument("--texts", nargs="+", default=[])
    a = p.parse_args()
    if a.do in ("add", "remove") and not a.source:
        p.error("which source?")
    try:
        if a.do == "ours":
            return ours(a.texts)
        sources = Sources()
        if a.do == "list":
            release = sources.downloads["release"]
            behind = library_path().exists() and sources.tag != release["tag"]
            say(done=True, sources=sources.list(), update=release["files"]["library.sqlite"]["size"] if behind else 0, tibetan=sources.no_tibetan())
            return
        if a.do != "start" and not library_path().exists():
            raise RuntimeError("there is no library yet")
        {"start": sources.start, "add": lambda: sources.add(a.source), "remove": lambda: sources.remove(a.source), "refresh": lambda: sources.refresh(a.source), "update": sources.update, "tibetan": sources.tibetan}[a.do]()
        say(done=True)
    except (OSError, RuntimeError, ValueError, KeyError, sqlite3.Error, zipfile.BadZipFile) as e:
        say(error=str(e) or type(e).__name__)
        sys.exit(1)


if __name__ == "__main__":
    main()
