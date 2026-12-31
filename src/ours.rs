//! Our own translations: a small database beside the library, which the
//! library can be made again without. A text goes in and out as the JSON that
//! tools/translate.py writes, or all of them as one database.

use rusqlite::{Connection, OpenFlags, params};
use serde_json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// The English of a few segments of the Sanskrit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// As the source numbers them: "SA_K06_bsu051_u:12".
    pub segs: Vec<String>,
    pub en: String,
    pub model: String,
    pub prompt: String,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    /// The name of the text in the library.
    pub file: String,
    pub units: Vec<Unit>,
}

/// A text as the manager lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub file: String,
    pub units: usize,
    /// The share of the rows it has something for.
    pub filled: f64,
    pub models: String,
    /// The day of the last of it.
    pub day: String,
}

const SCHEMA: &str = "PRAGMA user_version = 1;
    CREATE TABLE IF NOT EXISTS texts(file TEXT PRIMARY KEY, filled REAL NOT NULL);
    CREATE TABLE IF NOT EXISTS units(file TEXT, n INTEGER, segs TEXT NOT NULL, en TEXT NOT NULL, model TEXT NOT NULL,
        prompt TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY(file, n));";

impl Text {
    /// Of units that all belong to one text, or say what is wrong with them.
    fn new(units: Vec<Unit>) -> Result<Text, String> {
        let name = |seg: &str| seg.split_once(':').filter(|(f, n)| !f.is_empty() && !n.is_empty()).map(|(f, _)| f.to_string());
        let first = units.first().and_then(|u| u.segs.first()).ok_or("there is no translation in it")?;
        let file = name(first).ok_or_else(|| format!("\"{first}\" is no segment of a text"))?;
        for (i, unit) in units.iter().enumerate() {
            if unit.segs.is_empty() || unit.segs.iter().any(|s| name(s).as_ref() != Some(&file)) {
                return Err(format!("entry {} is not of {file}, as those before it are", i + 1));
            }
        }
        Ok(Text { file, units })
    }

    pub fn from_json(json: &str) -> Result<Text, String> {
        let all: Value = serde_json::from_str(json).map_err(|e| format!("it is not JSON: {e}"))?;
        let all = all.as_array().ok_or("it is not a list of translations")?;
        let unit = |(i, v): (usize, &Value)| {
            let field = |key: &str| v[key].as_str().unwrap_or_default().to_string();
            let segs = v["segs"].as_array().and_then(|s| s.iter().map(|s| s.as_str().map(String::from)).collect::<Option<Vec<_>>>());
            match (segs, v["en"].as_str()) {
                (Some(segs), Some(en)) => Ok(Unit { segs, en: en.into(), model: field("model"), prompt: field("prompt"), at: field("translated_at") }),
                _ => Err(format!("entry {} has no \"segs\" or no \"en\"", i + 1)),
            }
        };
        Text::new(all.iter().enumerate().map(unit).collect::<Result<_, _>>()?)
    }

    /// As tools/translate.py writes it, to the letter.
    pub fn to_json(&self) -> String {
        let quoted = |t: &str| Value::from(t).to_string();
        let line = |u: &Unit| {
            let segs: Vec<String> = u.segs.iter().map(|s| quoted(s)).collect();
            format!(
                "{{\"segs\": [{}], \"en\": {}, \"model\": {}, \"prompt\": {}, \"translated_at\": {}}}",
                segs.join(", "), quoted(&u.en), quoted(&u.model), quoted(&u.prompt), quoted(&u.at)
            )
        };
        format!("[\n{}\n]\n", self.units.iter().map(line).collect::<Vec<_>>().join(",\n"))
    }
}

/// All the texts in a file: a database of translations, or the JSON of one.
pub fn read_file(path: &Path) -> Result<Vec<Text>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if !bytes.starts_with(b"SQLite format 3\0") {
        let json = String::from_utf8(bytes).map_err(|_| "it is neither JSON nor a database of translations")?;
        return Ok(vec![Text::from_json(&json)?]);
    }
    let not_ours = |e: rusqlite::Error| format!("it is not a database of translations: {e}");
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(not_ours)?;
    db.execute_batch("PRAGMA trusted_schema = OFF").map_err(not_ours)?;
    let names: Vec<String> = db
        .prepare("SELECT DISTINCT file FROM units ORDER BY file")
        .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
        .map_err(not_ours)?;
    if names.is_empty() {
        return Err("there is no translation in it".into());
    }
    names
        .iter()
        .map(|name| {
            let text = Text::new(units(&db, name).map_err(not_ours)?)?;
            if text.file == *name { Ok(text) } else { Err(format!("what it has as {name} is of {}", text.file)) }
        })
        .collect()
}

fn units(db: &Connection, file: &str) -> rusqlite::Result<Vec<Unit>> {
    db.prepare("SELECT segs, en, model, prompt, at FROM units WHERE file = ?1 ORDER BY n")?
        .query_map([file], |r| {
            let segs: String = r.get(0)?;
            Ok(Unit { segs: segs.split('\n').map(String::from).collect(), en: r.get(1)?, model: r.get(2)?, prompt: r.get(3)?, at: r.get(4)? })
        })?
        .collect()
}

pub fn default_path() -> PathBuf {
    std::env::var_os("TRIVENI_TRANSLATIONS").map(PathBuf::from).unwrap_or_else(|| crate::store::data_dir().join("translations.sqlite"))
}

pub struct Ours {
    path: PathBuf,
    /// None as long as there is no such file.
    db: RefCell<Option<Connection>>,
}

impl Ours {
    pub fn open(path: &Path) -> Result<Ours, String> {
        let ours = Ours { path: path.into(), db: RefCell::default() };
        if path.exists() {
            ours.make()?;
        }
        Ok(ours)
    }

    fn make(&self) -> Result<(), String> {
        if self.db.borrow().is_none() {
            let wrong = |e: &dyn std::fmt::Display| format!("{}: {e}", self.path.display());
            if let Some(folder) = self.path.parent() {
                std::fs::create_dir_all(folder).map_err(|e| wrong(&e))?;
            }
            let db = Connection::open(&self.path).map_err(|e| wrong(&e))?;
            db.execute_batch(SCHEMA).map_err(|e| wrong(&e))?;
            self.db.replace(Some(db));
        }
        Ok(())
    }

    fn ask<T: Default>(&self, question: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
        self.db.borrow().as_ref().map_or_else(|| Ok(T::default()), question).map_err(|e| format!("{}: {e}", self.path.display()))
    }

    pub fn entries(&self) -> Result<Vec<Entry>, String> {
        self.ask(|db| {
            db.prepare(
                "SELECT file, count(*), filled, group_concat(DISTINCT nullif(model, '')), substr(max(at), 1, 10)
                 FROM texts JOIN units USING (file) GROUP BY file ORDER BY file",
            )?
            .query_map([], |r| {
                let models: Option<String> = r.get(3)?;
                Ok(Entry { file: r.get(0)?, units: r.get::<_, i64>(1)? as usize, filled: r.get(2)?, models: models.unwrap_or_default().replace(',', ", "), day: r.get(4)? })
            })?
            .collect()
        })
    }

    pub fn get(&self, file: &str) -> Result<Option<Text>, String> {
        let units = self.ask(|db| units(db, file))?;
        Ok((!units.is_empty()).then(|| Text { file: file.into(), units }))
    }

    /// Put these in, each in place of what there is of it: all or none.
    pub fn put(&self, texts: &[(Text, f64)]) -> Result<(), String> {
        self.make()?;
        self.ask(|db| {
            let all = db.unchecked_transaction()?;
            for (text, filled) in texts {
                all.execute("DELETE FROM units WHERE file = ?1", [&text.file])?;
                all.execute("INSERT OR REPLACE INTO texts VALUES (?1, ?2)", params![text.file, filled])?;
                let mut add = all.prepare_cached("INSERT INTO units VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?;
                for (n, u) in text.units.iter().enumerate() {
                    add.execute(params![text.file, n as i64, u.segs.join("\n"), u.en, u.model, u.prompt, u.at])?;
                }
            }
            all.commit()
        })
    }

    pub fn remove(&self, file: &str) -> Result<(), String> {
        self.ask(|db| {
            let both = db.unchecked_transaction()?;
            both.execute("DELETE FROM units WHERE file = ?1", [file])?;
            both.execute("DELETE FROM texts WHERE file = ?1", [file])?;
            both.commit()
        })
    }

    /// Write all of them to a database of their own.
    pub fn export(&self, path: &Path) -> Result<(), String> {
        if path.canonicalize().is_ok_and(|p| self.path.canonicalize().is_ok_and(|own| own == p)) {
            return Err("that is the database in use".into());
        }
        // What is there now stays until the new one is whole
        let part = beside(path);
        let _ = std::fs::remove_file(&part);
        self.ask(|db| db.execute("VACUUM INTO ?1", [part.to_string_lossy()]).map(|_| ()))?;
        std::fs::rename(&part, path).map_err(|e| e.to_string())
    }
}

fn beside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

/// Write a text to a file, which is whole or as it was.
pub fn write_file(path: &Path, text: &Text) -> Result<(), String> {
    let part = beside(path);
    std::fs::write(&part, text.to_json()).and_then(|()| std::fs::rename(&part, path)).map_err(|e| e.to_string())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn text(file: &str, units: &[(&[&str], &str)]) -> Text {
        let unit = |(segs, en): &(&[&str], &str)| Unit {
            segs: segs.iter().map(|s| format!("{file}:{s}")).collect(), en: en.to_string(), model: "m".into(), prompt: "p".into(), at: "2026-12-31T16:05:58Z".into(),
        };
        Text { file: file.into(), units: units.iter().map(unit).collect() }
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("triveni-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_text_comes_out_as_it_went_in() {
        let dir = folder("round");
        let (a, b) = (text("a", &[(&["1", "2"], "So \"it\" was — *ā* {?}\n"), (&["3"], "x")]), text("b", &[(&["9"], "y")]));
        assert_eq!(Text::from_json(&a.to_json()).unwrap(), a);
        let ours = Ours::open(&dir.join("ours.sqlite")).unwrap();
        assert!(ours.entries().unwrap().is_empty() && !dir.join("ours.sqlite").exists());
        ours.put(&[(a.clone(), 0.5), (b.clone(), 1.0)]).unwrap();
        ours.export(&dir.join("all.sqlite")).unwrap();
        ours.export(&dir.join("all.sqlite")).unwrap();
        assert!(ours.export(&dir.join("ours.sqlite")).is_err());
        assert_eq!(read_file(&dir.join("all.sqlite")).unwrap(), [a.clone(), b.clone()]);
        write_file(&dir.join("a.json"), &a).unwrap();
        assert_eq!(read_file(&dir.join("a.json")).unwrap(), [a.clone()]);
        // In place of what there was, and gone
        let shorter = text("a", &[(&["1"], "z")]);
        ours.put(&[(shorter.clone(), 0.1)]).unwrap();
        ours.remove("b").unwrap();
        let again = Ours::open(&dir.join("ours.sqlite")).unwrap();
        assert_eq!(again.get("a").unwrap(), Some(shorter));
        assert_eq!(again.get("b").unwrap(), None);
        let entries = again.entries().unwrap();
        assert_eq!(entries, [Entry { file: "a".into(), units: 1, filled: 0.1, models: "m".into(), day: "2026-12-31".into() }]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_is_no_translation_is_refused() {
        let dir = folder("refused");
        for (json, why) in [
            ("[", "not JSON"), ("{}", "not a list"), ("[]", "no translation"), ("[{\"segs\": [\"a:1\"]}]", "entry 1"), ("[{\"segs\": [], \"en\": \"x\"}]", "no translation"),
            ("[{\"segs\": [\"a:1\"], \"en\": \"x\"}, {\"segs\": [\"b:1\"], \"en\": \"x\"}]", "entry 2"), ("[{\"segs\": [\"a\"], \"en\": \"x\"}]", "no segment"),
        ] {
            let error = Text::from_json(json).unwrap_err();
            assert!(error.contains(why), "{json}: {error}");
        }
        Connection::open(dir.join("other.sqlite")).unwrap().execute_batch("CREATE TABLE t(x)").unwrap();
        assert!(read_file(&dir.join("other.sqlite")).unwrap_err().contains("not a database of translations"));
        assert!(read_file(&dir.join("none")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
