//! The library: one SQLite file, made by tools/library.py.

use crate::ours::{Ours, Text};
use flate2::read::ZlibDecoder;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::Value;
use std::cell::RefCell;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A text, as the lists show it.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    pub id: i64,
    /// Its name in the source: it does not change with the library.
    pub file: String,
    pub shelf: usize,
    pub category: String,
    pub author: String,
    pub title: String,
    /// The best English it has: ours, a person's, DharmaNexus's, or none.
    /// Ours counts when it is whole.
    pub english: Option<Kind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Ours,
    Human,
    Nexus,
    /// A Tibetan or Chinese version, from its canon.
    Edition,
}

impl Kind {
    fn new(name: &str) -> Kind {
        match name {
            "ai-ours" => Kind::Ours,
            "human" => Kind::Human,
            "ai-nexus" => Kind::Nexus,
            _ => Kind::Edition,
        }
    }

    pub fn is_ai(self) -> bool {
        matches!(self, Kind::Ours | Kind::Nexus)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub n: i64,
    /// en, bo or zh.
    pub lang: String,
    pub name: String,
    /// Who made it, and when.
    pub by: String,
    pub kind: Kind,
    /// The share of the rows it has something for.
    pub filled: f64,
}

impl Version {
    /// Who made it and how, for the reader.
    pub fn origin(&self) -> String {
        match (self.lang.as_str(), self.kind) {
            (_, Kind::Ours) => format!("Translated by AI ({}) from this Sanskrit alone. Not reviewed.", self.by),
            (_, Kind::Nexus) if self.by.contains("icl") => format!("Translated by AI ({}) from the Sanskrit, with the Tibetan and Chinese or other translations in view, for DharmaNexus. Not reviewed.", self.by),
            (_, Kind::Nexus) => format!("Translated by AI ({}) from the Sanskrit, for DharmaNexus. Not reviewed.", self.by),
            (_, Kind::Human) => format!("{} Matched to these rows by a program, from Mitrasaṃgraha.", if self.by.is_empty() { "A printed translation.".into() } else { format!("{}.", self.by.trim_end_matches('.')) }),
            ("bo", _) => "From the Derge canon. Matched by a program: MITRA-parallel, CC BY-NC-SA 4.0.".into(),
            _ => format!("{}. Matched by a program: MITRA-parallel, CC BY-NC-SA 4.0.", self.by),
        }
    }
}

/// What a version has for a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// Nothing is aligned with it: that is not to say the version lacks it.
    Unaligned,
    /// Part of what stands at a row before.
    Above,
    Text(String),
    Tibetan { wylie: String, unicode: String },
    /// DharmaNexus's English, where ours has nothing yet.
    Nexus(String),
}

impl Cell {
    fn new(v: &Value) -> Cell {
        match v {
            Value::String(s) if s.is_empty() => Cell::Above,
            Value::String(s) => Cell::Text(s.clone()),
            Value::Array(both) => Cell::Tibetan { wylie: text(&both[0]), unicode: text(&both[1]) },
            _ => Cell::Unaligned,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Cell::Text(t) | Cell::Nexus(t) => Some(t),
            Cell::Tibetan { wylie, .. } => Some(wylie),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// With its sandhi undone; a hyphen after a member of a compound.
    pub form: String,
    pub lemma: String,
    pub tag: String,
    /// Corrected here, after the automatic analysis.
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The number to cite: that of the edition, or the count of rows.
    pub reference: String,
    /// The lines, in Roman letters.
    pub text: String,
    pub words: Vec<Word>,
    /// The words of the text that another edition has for itself, or reads
    /// otherwise, by their numbers.
    pub marks: Vec<(usize, Mark)>,
    /// What this text reads, and what the other edition has for it.
    pub readings: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Added,
    Varies,
}

/// The other reading of a text whose sandhi was made regular here.
pub const EDITION: &str = "The edition";

/// The signs of tools/readings.py before a word.
const SIGNS: [(char, Mark); 2] = [('\u{e000}', Mark::Added), ('\u{e001}', Mark::Varies)];

/// The text without the signs, and the words that had them.
fn unmarked(text: &str) -> (String, Vec<(usize, Mark)>) {
    let sign = |w: &str| SIGNS.iter().find(|s| w.starts_with(s.0)).map(|s| s.1);
    let marks = text.split_whitespace().enumerate().filter_map(|(i, w)| Some((i, sign(w)?))).collect();
    (text.replace(SIGNS.map(|s| s.0), ""), marks)
}

#[derive(Debug, Clone)]
pub struct Page {
    pub work: Work,
    pub n: i64,
    pub label: String,
    pub verse: bool,
    /// The words are parsed.
    pub parsed: bool,
    pub rows: Vec<Row>,
    pub versions: Vec<Version>,
    /// For each version, a cell for each row.
    pub cells: Vec<Vec<Cell>>,
    /// The edition, the source and so on, as in the catalogue.
    pub about: Value,
}

impl Page {
    /// The other edition that is noted beside the text; empty if there is none.
    pub fn other(&self) -> &str {
        self.about["other"].as_str().unwrap_or_default()
    }

    /// Undo the sandhi that was added here, so that all is as in the edition.
    pub fn as_printed(&mut self) {
        if self.other() != EDITION {
            return;
        }
        for row in &mut self.rows {
            let mut from = 0;
            for (ours, printed) in std::mem::take(&mut row.readings) {
                if let Some(at) = row.text[from..].find(&ours).filter(|_| !ours.is_empty()) {
                    row.text.replace_range(from + at..from + at + ours.len(), &printed);
                    from += at + printed.len();
                }
            }
        }
    }

    /// What the other edition has at a row, in words.
    pub fn readings(&self, row: usize) -> Vec<String> {
        let (row, other) = (&self.rows[row], self.other());
        let mut out = Vec::new();
        if row.marks.iter().any(|m| m.1 == Mark::Added) {
            out.push(format!("Only in {other}'s edition"));
        }
        out.extend(row.readings.iter().map(|(mine, theirs)| match (mine.as_str(), theirs.as_str()) {
            (mine, "") => format!("{other} lacks {mine}"),
            ("", theirs) => format!("{other} adds {theirs}"),
            (mine, theirs) if other == EDITION => format!("Sandhi added by AI: {mine}. The edition has {theirs}"),
            (mine, theirs) => format!("{mine}: {other} reads {theirs}"),
        }));
        out
    }

    pub fn find(&self, reference: &str) -> Option<usize> {
        let at = |wanted: &str| self.rows.iter().position(|r| r.reference == wanted.trim());
        // Of a range, both ends must be here
        at(reference).or_else(|| {
            let (first, last) = reference.split_once(['–', '-'])?;
            at(last).and(at(first))
        })
    }

    /// The versions to show at first: the best English (ours before
    /// DharmaNexus's, and a person's before ours if ours is barely begun), the Tibetan, and
    /// Kumarajiva's Chinese or that which has most of the text.
    pub fn first_choice(&self) -> Vec<String> {
        let mut english: Vec<&Version> = self.versions.iter().filter(|v| v.lang == "en").collect();
        english.sort_by_key(|v| match (v.kind, v.filled >= 0.5) {
            (Kind::Ours, true) => 0,
            (Kind::Human, true) => 1,
            // The rows it lacks have DharmaNexus's
            (Kind::Ours, false) => 2,
            (Kind::Nexus, _) => 3,
            _ => 4,
        });
        let most = |lang: &str| {
            let of = || self.versions.iter().filter(|v| v.lang == lang && v.filled >= 0.3);
            of().find(|v| v.by.contains("鳩摩羅什") && v.filled >= 0.6)
                .or_else(|| of().max_by(|a, b| a.filled.total_cmp(&b.filled)))
        };
        english.first().copied().into_iter().chain(most("bo")).chain(most("zh")).map(|v| v.name.clone()).collect()
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().into()
}

fn unpack(blob: &[u8]) -> Result<Value, String> {
    let mut out = String::new();
    ZlibDecoder::new(blob).read_to_string(&mut out).map_err(|e| e.to_string())?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"))
        .join("triveni")
}

pub fn default_path() -> PathBuf {
    std::env::var_os("TRIVENI_LIBRARY").map(PathBuf::from).unwrap_or_else(|| data_dir().join("library.sqlite"))
}

/// The name of our translation among the versions of a text, and that of the
/// one it stands in for.
pub const OURS: &str = "English, ours";
pub const NEXUS: &str = "English, DharmaNexus";
/// The share of its rows from which on a translation of ours is whole.
pub const WHOLE: f64 = 0.95;

/// Our translation of a text by its pages, a cell for each row.
type Placed = Vec<Vec<Cell>>;

pub struct Store {
    pub db: Connection,
    pub ours: Ours,
    /// The text read last.
    placed: RefCell<Option<(String, Arc<Placed>)>>,
}

/// The number of a segment, "12" or "3_4", so that they sort as in the text.
fn order(segment: &str) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for part in segment.split(|c: char| !c.is_alphanumeric()) {
        let digits = part.len() - part.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        out.push((part[..digits].parse().unwrap_or(u64::MAX), part[digits..].into()));
    }
    out
}

/// Put a translation at the rows, of which the first segments are given. A
/// unit goes to the first of its rows, and the others say that it is above.
fn place(text: &Text, starts: &[String]) -> Vec<Cell> {
    let mut out = vec![Cell::Unaligned; starts.len()];
    let starts: Vec<_> = starts.iter().map(|s| order(s)).collect();
    for unit in text.units.iter().filter(|u| !u.en.trim().is_empty()) {
        let segments = unit.segs.iter().filter_map(|s| s.split_once(':'));
        let mut at: Vec<usize> = segments.filter_map(|(_, n)| starts.partition_point(|s| *s <= order(n)).checked_sub(1)).collect();
        at.sort_unstable();
        at.dedup();
        let Some(&first) = at.first() else { continue };
        out[first] = Cell::Text(match &out[first] {
            Cell::Text(before) => format!("{before} {}", unit.en.trim()),
            _ => unit.en.trim().into(),
        });
        for &i in &at[1..] {
            if out[i] == Cell::Unaligned && i - first < 12 {
                out[i] = Cell::Above;
            }
        }
    }
    out
}

/// Ours, and where it has nothing DharmaNexus's.
fn completed(ours: &[Cell], nexus: &[Cell]) -> Vec<Cell> {
    let mut theirs = false;
    let row = |(ours, nexus): (&Cell, &Cell)| {
        let cell = match (ours, nexus) {
            (Cell::Unaligned, Cell::Text(t)) => Cell::Nexus(t.clone()),
            // Part of a passage of theirs, if that is what stands above
            (Cell::Unaligned, Cell::Above) if theirs => Cell::Above,
            (ours, _) => ours.clone(),
        };
        theirs = matches!(ours, Cell::Unaligned) && cell != Cell::Unaligned;
        cell
    };
    ours.iter().zip(nexus).map(row).collect()
}

/// What there is to know of a translation before it is taken in.
pub struct Found {
    pub text: Text,
    pub title: String,
    pub filled: f64,
    /// We have another translation of this text.
    pub replaces: bool,
}

const WORK: &str = "SELECT id, file, shelf, category, author, title,
    (SELECT group_concat(kind) FROM versions WHERE work = works.id AND lang = 'en'
        AND kind != 'ai-ours') FROM works";

fn work(r: &rusqlite::Row) -> rusqlite::Result<Work> {
    let kinds: Option<String> = r.get(6)?;
    Ok(Work {
        id: r.get(0)?,
        file: r.get(1)?,
        shelf: r.get::<_, i64>(2)? as usize,
        category: r.get(3)?,
        author: r.get(4)?,
        title: r.get(5)?,
        english: kinds.and_then(|k| k.split(',').map(Kind::new).min()),
    })
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Store> {
        Store::open_with(path, &crate::ours::default_path())
    }

    /// The library at `path`, with our translations at `ours`.
    pub fn open_with(path: &Path, ours: &Path) -> rusqlite::Result<Store> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        db.query_row("SELECT count(*) FROM shelves", [], |r| r.get::<_, i64>(0))?;
        let ours = Ours::open(ours).map_err(rusqlite::Error::InvalidParameterName)?;
        Ok(Store { db, ours, placed: RefCell::default() })
    }

    /// The first segment of each row, by pages.
    fn starts(&self, file: &str) -> Result<Vec<Vec<String>>, String> {
        let pages: Vec<Vec<u8>> = self
            .db
            .prepare_cached("SELECT sanskrit FROM pages JOIN works ON works.id = work WHERE file = ?1 ORDER BY n")
            .and_then(|mut q| q.query_map([file], |r| r.get(0))?.collect())
            .map_err(|e| e.to_string())?;
        pages.iter().map(|p| Ok(unpack(p)?.as_array().into_iter().flatten().map(|r| text(&r[2])).collect())).collect()
    }

    /// Our translation by the pages of the library; none if there is none.
    fn placed(&self, file: &str) -> Result<Option<Arc<Placed>>, String> {
        if let Some((_, placed)) = self.placed.borrow().as_ref().filter(|(f, _)| f == file) {
            return Ok(Some(placed.clone()));
        }
        let Some(text) = self.ours.get(file)? else { return Ok(None) };
        let starts = self.starts(file)?;
        let mut cells = place(&text, &starts.concat()).into_iter();
        let placed = Arc::new(starts.iter().map(|page| cells.by_ref().take(page.len()).collect()).collect::<Placed>());
        self.placed.replace(Some((file.into(), placed.clone())));
        Ok(Some(placed))
    }

    /// Look at a translation, and whether the library has its text.
    pub fn look_at(&self, text: Text) -> Result<Found, String> {
        let title: Option<String> = self
            .db
            .query_row("SELECT title FROM works WHERE file = ?1", [&text.file], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        let title = title.ok_or_else(|| format!("the library has no text {}", text.file))?;
        let cells = place(&text, &self.starts(&text.file)?.concat());
        let filled = cells.iter().filter(|c| **c != Cell::Unaligned).count() as f64 / cells.len().max(1) as f64;
        if filled == 0.0 {
            return Err(format!("nothing in it belongs to a row of {title}"));
        }
        let replaces = self.ours.get(&text.file)?.is_some_and(|now| now != text);
        Ok(Found { text, title, filled, replaces })
    }

    pub fn take_in(&self, found: Vec<Found>) -> Result<(), String> {
        self.placed.take();
        self.ours.put(&found.into_iter().map(|f| (f.text, f.filled)).collect::<Vec<_>>())
    }

    pub fn remove(&self, file: &str) -> Result<(), String> {
        self.placed.take();
        self.ours.remove(file)
    }

    /// The release that the texts are of. The first had not its name in it.
    pub fn release(&self) -> String {
        self.db.query_row("SELECT value FROM meta WHERE key = 'release'", [], |r| r.get(0)).unwrap_or_else(|_| "texts-1".into())
    }

    pub fn shelves(&self) -> rusqlite::Result<Vec<String>> {
        self.db.prepare("SELECT name FROM shelves ORDER BY id")?.query_map([], |r| r.get(0))?.collect()
    }

    /// The categories of all shelves in order: the shelf's number and the name.
    pub fn categories(&self) -> rusqlite::Result<Vec<(usize, String)>> {
        self.db.prepare("SELECT shelf, name FROM categories ORDER BY id")?.query_map([], |r| Ok((r.get::<_, i64>(0)? as usize, r.get(1)?)))?.collect()
    }

    /// All the texts, in the order of the shelves.
    pub fn works(&self) -> rusqlite::Result<Vec<Work>> {
        let mut works: Vec<Work> = self.db.prepare(&format!("{WORK} ORDER BY shelf, id"))?.query_map([], work)?.collect::<Result<_, _>>()?;
        let whole = self.ours.entries().map_err(rusqlite::Error::InvalidParameterName)?;
        for work in &mut works {
            if whole.iter().any(|e| e.filled >= WHOLE && e.file == work.file) {
                work.english = Some(Kind::Ours);
            }
        }
        Ok(works)
    }

    pub fn labels(&self, work: i64) -> rusqlite::Result<Vec<String>> {
        self.db.prepare_cached("SELECT label FROM pages WHERE work = ?1 ORDER BY n")?.query_map([work], |r| r.get(0))?.collect()
    }

    /// The page of this number of the text called `file`; none if there is
    /// none.
    pub fn page(&self, file: &str, n: i64) -> Result<Option<Page>, String> {
        self.read(file, n).map_err(|e| format!("{file}, page {n}: {e}"))
    }

    fn read(&self, file: &str, n: i64) -> Result<Option<Page>, Box<dyn std::error::Error>> {
        let Some(work) = self.db.query_row(&format!("{WORK} WHERE file = ?1"), [file], work).optional()? else { return Ok(None) };
        let (verse, parsed, about): (bool, bool, String) =
            self.db.query_row("SELECT verse, parsed, about FROM works WHERE id = ?1", [work.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let found: Option<(String, Vec<u8>, Option<Vec<u8>>, i64)> = self
            .db
            .query_row(
                "SELECT label, sanskrit, words, (SELECT ifnull(sum(rows), 0) FROM pages b WHERE b.work = a.work AND b.n < a.n)
                 FROM pages a WHERE work = ?1 AND n = ?2",
                [work.id, n],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((label, sanskrit, words, before)) = found else { return Ok(None) };
        let words = words.map(|w| unpack(&w)).transpose()?.unwrap_or_default();
        let sanskrit = unpack(&sanskrit)?;
        let numbers: Vec<String> = sanskrit.as_array().into_iter().flatten().map(|r| text(&r[0])).collect();
        let mut rows: Vec<Row> = Vec::new();
        for (i, r) in sanskrit.as_array().into_iter().flatten().enumerate() {
            let own = text(&r[0]);
            // Verses are cited as the edition numbers them, once each
            let unique = verse && !own.is_empty() && rows.iter().all(|r: &Row| r.reference != own);
            let (plain, marks) = unmarked(&text(&r[1]));
            let pairs = r[3].as_array().into_iter().flatten().map(|p| (text(&p[0]), text(&p[1])));
            rows.push(Row {
                reference: if unique { own } else { (before + i as i64 + 1).to_string() },
                text: plain,
                marks,
                readings: pairs.collect(),
                words: words[i]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|w| Word { form: text(&w[0]), lemma: text(&w[1]), tag: text(&w[2]), checked: w[3].is_string() })
                    .collect(),
            });
        }
        let mut versions: Vec<Version> = self
            .db
            .prepare_cached("SELECT n, lang, name, by, kind, filled FROM versions WHERE work = ?1 AND kind != 'ai-ours' ORDER BY n")?
            .query_map([work.id], |r| {
                Ok(Version { n: r.get(0)?, lang: r.get(1)?, name: r.get(2)?, by: r.get(3)?, kind: Kind::new(&r.get::<_, String>(4)?), filled: r.get(5)? })
            })?
            .collect::<Result<_, _>>()?;
        let mut cells: Vec<Vec<Cell>> = Vec::new();
        for v in &versions {
            let body: Option<Vec<u8>> = self
                .db
                .prepare_cached("SELECT body FROM bodies WHERE work = ?1 AND page = ?2 AND version = ?3")?
                .query_row([work.id, n, v.n], |r| r.get(0))
                .optional()?;
            let body = body.map(|b| unpack(&b)).transpose()?.unwrap_or_default();
            cells.push((0..rows.len()).map(|i| Cell::new(&body[i])).collect());
        }
        if let Some(placed) = self.placed(file)? {
            let entry = self.ours.entries()?.into_iter().find(|e| e.file == file);
            let (by, filled) = entry.map(|e| (e.models, e.filled)).unwrap_or_default();
            let mut ours = placed.get(n as usize).cloned().unwrap_or_default();
            if let Some(nexus) = versions.iter().position(|v| v.kind == Kind::Nexus) {
                ours = completed(&ours, &cells[nexus]);
            }
            versions.insert(0, Version { n: 0, lang: "en".into(), name: OURS.into(), by, kind: Kind::Ours, filled });
            cells.insert(0, ours);
        }
        // The signs of the e-text went into its translations
        let english = versions.iter().zip(&mut cells).filter(|(v, _)| v.lang == "en");
        for (_, cells) in english {
            for (cell, own) in cells.iter_mut().zip(&numbers) {
                if let Cell::Text(t) | Cell::Nexus(t) = cell {
                    *t = crate::markup::untagged(t, own);
                }
            }
        }
        Ok(Some(Page { work, n, label, verse, parsed, rows, versions, cells, about: serde_json::from_str(&about)? }))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    fn pack(v: Value) -> Vec<u8> {
        let mut e = ZlibEncoder::new(Vec::new(), Compression::fast());
        e.write_all(v.to_string().as_bytes()).unwrap();
        e.finish().unwrap()
    }

    /// A library of one text with two pages.
    pub fn small() -> Store {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE works(id INTEGER PRIMARY KEY, file TEXT, shelf INTEGER, category TEXT, author TEXT, title TEXT, rows INTEGER, verse INTEGER, parsed INTEGER, about TEXT);
             CREATE TABLE shelves(id INTEGER PRIMARY KEY, name TEXT);
             CREATE TABLE categories(id INTEGER PRIMARY KEY, shelf INTEGER, name TEXT);
             CREATE TABLE versions(work INTEGER, n INTEGER, lang TEXT, name TEXT, by TEXT, kind TEXT, filled REAL, about TEXT);
             CREATE TABLE pages(work INTEGER, n INTEGER, label TEXT, rows INTEGER, sanskrit BLOB, words BLOB);
             CREATE TABLE bodies(work INTEGER, page INTEGER, version INTEGER, body BLOB);
             INSERT INTO shelves VALUES (0, 'Epics'), (1, 'Buddhist scriptures');
             INSERT INTO works VALUES (7, 'vajra', 1, 'Sūtra', '', 'Vajracchedikā', 3, 0, 1, '{\"edition\": \"Vaidya\"}');
             INSERT INTO versions VALUES (7, 1, 'en', 'English, DharmaNexus', 'x', 'ai-nexus', 1.0, '{}'),
                (7, 3, 'bo', 'Tibetan, D16', '', 'edition', 0.9, '{}'),
                (7, 4, 'zh', 'Chinese, T220h', '玄奘譯', 'edition', 0.99, '{}'), (7, 5, 'zh', 'Chinese, T235', '鳩摩羅什譯', 'edition', 0.7, '{}');",
        )
        .unwrap();
        let page = "INSERT INTO pages VALUES (7, ?1, ?2, ?3, ?4, ?5)";
        let words = serde_json::json!([[["evam", "evam", ""], ["mayā", "mad", "Case=Instrumental, Number=Singular", "checked"]], []]);
        db.execute(page, rusqlite::params![0, "1–2", 2, pack(serde_json::json!([["", "evaṃ mayā /", "4"], ["", "atha", "5"]])), pack(words)]).unwrap();
        db.execute(page, rusqlite::params![1, "3", 1, pack(serde_json::json!([["", "iti //", "9"]])), None::<Vec<u8>>]).unwrap();
        let body = "INSERT INTO bodies VALUES (7, 0, ?1, ?2)";
        db.execute(body, rusqlite::params![1, pack(serde_json::json!(["Thus by me", ""]))]).unwrap();
        db.execute(body, rusqlite::params![3, pack(serde_json::json!([["'di skad", "འདི་སྐད"], null]))]).unwrap();
        let path = std::env::temp_dir().join(format!("triveni-test-{}-{:?}.sqlite", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_file(&path);
        Store { db, ours: Ours::open(&path).unwrap(), placed: RefCell::default() }
    }

    #[test]
    fn a_page_has_a_cell_for_every_row_of_every_version() {
        let page = small().page("vajra", 0).unwrap().unwrap();
        assert_eq!(page.cells.len(), 4);
        assert!(page.cells.iter().all(|c| c.len() == 2));
        assert_eq!(page.cells[0], [Cell::Text("Thus by me".into()), Cell::Above]);
        assert_eq!(page.cells[1], [Cell::Tibetan { wylie: "'di skad".into(), unicode: "འདི་སྐད".into() }, Cell::Unaligned]);
        assert_eq!(page.cells[3], [Cell::Unaligned, Cell::Unaligned]);
        assert!(page.rows[0].words[1].checked && !page.rows[0].words[0].checked);
    }

    #[test]
    fn signs_become_marks() {
        let (text, marks) = unmarked("tataḥ \u{e001}pādapebhyaḥ\n\u{e000}iti //");
        assert_eq!((text.as_str(), marks), ("tataḥ pādapebhyaḥ\niti //", vec![(1, Mark::Varies), (2, Mark::Added)]));
        let mut page = small().page("vajra", 0).unwrap().unwrap();
        page.about["other"] = "Cowell".into();
        page.rows[0].readings = vec![("a".into(), "b".into()), ("c".into(), String::new())];
        assert_eq!(page.readings(0), ["a: Cowell reads b", "Cowell lacks c"]);
    }

    #[test]
    fn rows_are_counted_through_the_work() {
        let page = small().page("vajra", 1).unwrap().unwrap();
        assert_eq!(page.rows[0].reference, "3");
        assert_eq!(page.find("3"), Some(0));
        assert_eq!((page.find("3–3"), page.find("3-3"), page.find("3–99")), (Some(0), Some(0), None));
        assert!(small().page("vajra", 2).unwrap().is_none() && small().page("none", 0).unwrap().is_none());
    }

    #[test]
    fn ours_stands_in_for_dharmanexus() {
        use crate::ours::tests::text;
        let store = small();
        let taken = |units: &[(&[&str], &str)]| {
            let found = store.look_at(text("vajra", units)).unwrap();
            let said = (found.title.clone(), (found.filled * 3.0).round(), found.replaces);
            store.take_in(vec![found]).unwrap();
            said
        };
        // One row of three: the others keep what DharmaNexus has
        assert_eq!(taken(&[(&["5", "6"], "Now")]), ("Vajracchedikā".into(), 1.0, false));
        let page = store.page("vajra", 0).unwrap().unwrap();
        assert_eq!((page.versions[0].name.as_str(), page.versions[0].by.as_str()), (OURS, "m"));
        assert_eq!(page.cells[0], [Cell::Nexus("Thus by me".into()), Cell::Text("Now".into())]);
        assert_eq!(page.first_choice()[0], OURS);
        assert_eq!(store.works().unwrap()[0].english, Some(Kind::Nexus));
        // All of it, over the end of a page, and before the first segment nothing
        assert_eq!(taken(&[(&["1"], "lost"), (&["4", "5"], "Thus I"), (&["8", "9", "10"], "ends.")]).2, true);
        assert_eq!(store.page("vajra", 0).unwrap().unwrap().cells[0], [Cell::Text("Thus I".into()), Cell::Text("ends.".into())]);
        assert_eq!(store.page("vajra", 1).unwrap().unwrap().cells[0], [Cell::Above]);
        assert_eq!(store.works().unwrap()[0].english, Some(Kind::Ours));
        assert!(store.look_at(text("other", &[(&["1"], "x")])).is_err() && store.look_at(text("vajra", &[(&["1"], "x")])).is_err());
        store.remove("vajra").unwrap();
        assert_eq!(store.page("vajra", 0).unwrap().unwrap().first_choice()[0], NEXUS);
    }

    #[test]
    fn what_is_above_is_theirs_or_ours() {
        let (t, up, none) = (|t: &str| Cell::Text(t.into()), Cell::Above, Cell::Unaligned);
        let ours = [none.clone(), none.clone(), t("o"), none.clone(), up.clone()];
        let nexus = [t("a"), up.clone(), t("b"), up.clone(), t("c")];
        // The fourth is part of their "b", which is not shown
        assert_eq!(completed(&ours, &nexus), [Cell::Nexus("a".into()), up.clone(), t("o"), none, up]);
        let mut segments = ["10", "9", "2_10", "2_9", "2"];
        segments.sort_by_key(|s| order(s));
        assert_eq!(segments, ["2", "2_9", "2_10", "9", "10"]);
    }

    #[test]
    fn at_first_whole_translations_and_kumarajiva() {
        let store = small();
        let page = store.page("vajra", 0).unwrap().unwrap();
        assert_eq!(page.first_choice(), ["English, DharmaNexus", "Tibetan, D16", "Chinese, T235"]);
        assert_eq!(store.works().unwrap()[0].english, Some(Kind::Nexus));
    }

    #[test]
    fn added_sandhi_can_be_undone() {
        let mut page = small().page("vajra", 0).unwrap().unwrap();
        page.about["other"] = EDITION.into();
        page.rows[0].text = "bata sa batāyam mañjuśrīr evam,".into();
        page.rows[0].readings = vec![("batāyam".into(), "bata ayam".into()), ("mañjuśrīr evam".into(), "mañjuśrīḥ evam".into())];
        assert!(page.readings(0)[0].starts_with("Sandhi added by AI: batāyam"));
        page.as_printed();
        assert_eq!(page.rows[0].text, "bata sa bata ayam mañjuśrīḥ evam,");
        assert!(page.readings(0).is_empty());
    }

    /// Over a whole library: TRIVENI_LIBRARY=… cargo test tags_left -- --ignored --nocapture
    #[test]
    #[ignore]
    fn tags_left() {
        let db = rusqlite::Connection::open_with_flags(std::env::var("TRIVENI_LIBRARY").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let mut query = db.prepare("SELECT body FROM bodies b JOIN versions v ON v.work = b.work AND v.n = b.version WHERE v.lang = 'en' AND body IS NOT NULL AND b.work % 6 = 0").unwrap();
        let (mut all, mut changed, mut left, mut cut) = (0, 0, Vec::new(), Vec::new());
        for body in query.query_map([], |r| r.get::<_, Vec<u8>>(0)).unwrap() {
            for t in unpack(&body.unwrap()).unwrap().as_array().unwrap().iter().filter_map(Value::as_str) {
                let now = crate::markup::untagged(t, "");
                all += 1;
                changed += (now != t) as usize;
                if now.trim_end().ends_with(['|', '/', '॥']) || now.contains("_1.") {
                    left.push(now.clone());
                }
                if t.len() > now.len() + 40 {
                    cut.push(t.to_string());
                }
            }
        }
        println!("{all} rows, {changed} changed, {} left, {} much shorter", left.len(), cut.len());
        for t in left.iter().step_by(left.len() / 8 + 1).chain(cut.iter().step_by(cut.len() / 4 + 1)) {
            println!("  {}", t.chars().rev().take(110).collect::<Vec<_>>().into_iter().rev().collect::<String>());
        }
    }
}
