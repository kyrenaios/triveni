//! The library: one SQLite file, made by tools/library.py.

use flate2::read::ZlibDecoder;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};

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

/// What a version has for a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// Nothing is aligned with it: that is not to say the version lacks it.
    Unaligned,
    /// Part of what stands at a row before.
    Above,
    Text(String),
    Tibetan { wylie: String, unicode: String },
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
            Cell::Text(t) => Some(t),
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
    pub fn find(&self, reference: &str) -> Option<usize> {
        let at = |wanted: &str| self.rows.iter().position(|r| r.reference == wanted.trim());
        // Of a range, both ends must be here
        at(reference).or_else(|| {
            let (first, last) = reference.split_once(['–', '-'])?;
            at(last).and(at(first))
        })
    }

    /// The versions to show at first: the best English (DharmaNexus's
    /// where there is no other that is whole), the Tibetan, and
    /// Kumarajiva's Chinese or that which has most of the text.
    pub fn first_choice(&self) -> Vec<String> {
        let mut english: Vec<&Version> = self.versions.iter().filter(|v| v.lang == "en").collect();
        // A translation barely begun is no use beside one that is whole
        english.sort_by_key(|v| (v.filled < 0.5, v.kind));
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

pub struct Store {
    pub db: Connection,
}

const WORK: &str = "SELECT id, file, shelf, category, author, title,
    (SELECT group_concat(kind) FROM versions WHERE work = works.id AND lang = 'en'
        AND (kind != 'ai-ours' OR filled >= 0.95)) FROM works";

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
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        db.query_row("SELECT count(*) FROM shelves", [], |r| r.get::<_, i64>(0))?;
        Ok(Store { db })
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
        self.db.prepare(&format!("{WORK} ORDER BY shelf, id"))?.query_map([], work)?.collect()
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
        let mut rows: Vec<Row> = Vec::new();
        for (i, r) in sanskrit.as_array().into_iter().flatten().enumerate() {
            let own = text(&r[0]);
            // Verses are cited as the edition numbers them, once each
            let unique = verse && !own.is_empty() && rows.iter().all(|r: &Row| r.reference != own);
            rows.push(Row {
                reference: if unique { own } else { (before + i as i64 + 1).to_string() },
                text: text(&r[1]),
                words: words[i]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|w| Word { form: text(&w[0]), lemma: text(&w[1]), tag: text(&w[2]), checked: w[3].is_string() })
                    .collect(),
            });
        }
        let versions: Vec<Version> = self
            .db
            .prepare_cached("SELECT n, lang, name, by, kind, filled FROM versions WHERE work = ?1 ORDER BY n")?
            .query_map([work.id], |r| {
                Ok(Version { n: r.get(0)?, lang: r.get(1)?, name: r.get(2)?, by: r.get(3)?, kind: Kind::new(&r.get::<_, String>(4)?), filled: r.get(5)? })
            })?
            .collect::<Result<_, _>>()?;
        let mut cells = Vec::new();
        for v in &versions {
            let body: Option<Vec<u8>> = self
                .db
                .prepare_cached("SELECT body FROM bodies WHERE work = ?1 AND page = ?2 AND version = ?3")?
                .query_row([work.id, n, v.n], |r| r.get(0))
                .optional()?;
            let body = body.map(|b| unpack(&b)).transpose()?.unwrap_or_default();
            cells.push((0..rows.len()).map(|i| Cell::new(&body[i])).collect());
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
                (7, 2, 'en', 'English, ours', 'y', 'ai-ours', 0.1, '{}'), (7, 3, 'bo', 'Tibetan, D16', '', 'edition', 0.9, '{}'),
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
        Store { db }
    }

    #[test]
    fn a_page_has_a_cell_for_every_row_of_every_version() {
        let page = small().page("vajra", 0).unwrap().unwrap();
        assert_eq!(page.cells.len(), 5);
        assert!(page.cells.iter().all(|c| c.len() == 2));
        assert_eq!(page.cells[0], [Cell::Text("Thus by me".into()), Cell::Above]);
        assert_eq!(page.cells[2], [Cell::Tibetan { wylie: "'di skad".into(), unicode: "འདི་སྐད".into() }, Cell::Unaligned]);
        assert_eq!(page.cells[4], [Cell::Unaligned, Cell::Unaligned]);
        assert!(page.rows[0].words[1].checked && !page.rows[0].words[0].checked);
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
    fn at_first_whole_translations_and_kumarajiva() {
        let store = small();
        let page = store.page("vajra", 0).unwrap().unwrap();
        assert_eq!(page.first_choice(), ["English, DharmaNexus", "Tibetan, D16", "Chinese, T235"]);
        assert_eq!(store.works().unwrap()[0].english, Some(Kind::Nexus));
    }
}
