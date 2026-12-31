//! Monier-Williams: the entries of a word, by its lemma. The database is made
//! by tools/dictionary.py.

use flate2::read::ZlibDecoder;
use rusqlite::{Connection, OpenFlags};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub head: String,
    /// In Pango markup.
    pub senses: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    /// What was found, where it is not the word asked for.
    pub under: Option<String>,
    pub entries: Vec<Entry>,
}

/// One spelling for those that differ only by convention: the same as `fold`
/// in tools/dictionary.py.
pub fn fold(word: &str) -> String {
    let letters: Vec<char> = word
        .to_lowercase()
        .chars()
        .map(|c| if c == 'ṁ' { 'ṃ' } else { c })
        .filter(|c| c.is_ascii_lowercase() || "āīūṛṝḷḹṃḥṅñṭḍṇśṣ".contains(*c))
        .collect();
    let mut out = String::new();
    for (i, &c) in letters.iter().enumerate() {
        let before_stop = letters.get(i + 1).is_some_and(|n| "kgcjṭḍtdpb".contains(*n));
        out.push(if before_stop && "ṅñṇnm".contains(c) { 'ṃ' } else { c });
    }
    out.replace("ttv", "tv").replace("cch", "ch")
}

/// Other words to look for when there is no entry, the likeliest first.
fn guesses(word: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (end, others) in [
        ("ant", &["at"][..]), ("ā", &["a"]), ("ī", &["a", "in", "i"]), ("tā", &["", "t"]), ("tva", &[""]), ("ka", &[""]), ("in", &["a"]),
        // Of forms as they stand in a text without an analysis
        ("aḥ", &["a", "as"]), ("am", &["a"]), ("ena", &["a"]), ("ena", &["a"]), ("asya", &["a"]), ("āya", &["a"]), ("āt", &["a"]),
        ("e", &["a", "ā"]), ("āḥ", &["a", "ā"]), ("ān", &["a"]), ("āni", &["a"]), ("ānām", &["a"]), ("ānāṃ", &["a"]), ("eṣu", &["a"]),
        ("aiḥ", &["a"]), ("ebhyaḥ", &["a"]), ("aṃ", &["a"]), ("o", &["a", "as"]), ("āṃ", &["ā"]), ("ām", &["ā"]), ("iḥ", &["i"]),
        ("uḥ", &["u"]), ("iṃ", &["i"]), ("uṃ", &["u"]), ("m", &[""]), ("ḥ", &[""]),
    ] {
        if let Some(stem) = word.strip_suffix(end).filter(|s| s.chars().count() > 1) {
            out.extend(others.iter().map(|o| format!("{stem}{o}")));
        }
    }
    // A causative is under its root, whose vowel is the plain one
    if let Some(strong) = word.strip_suffix("ay") {
        for (strength, plain) in [("ār", "ṛ"), ("ar", "ṛ"), ("āv", "u"), ("āy", "i"), ("o", "u"), ("e", "i"), ("ā", "a")] {
            if let Some((before, after)) = strong.rsplit_once(strength).filter(|(_, after)| !after.contains(['a', 'ā', 'i', 'ī', 'u', 'ū', 'e', 'o'])) {
                out.push(format!("{before}{plain}{after}"));
            }
        }
        out.push(strong.into());
    }
    // The negated word may have no entry of its own
    for no in ["an", "a"] {
        if let Some(rest) = word.strip_prefix(no).filter(|r| r.chars().count() > 2) {
            out.push(rest.into());
        }
    }
    out
}

pub fn path() -> PathBuf {
    crate::store::data_dir().join("dictionary.sqlite")
}

pub struct Dictionary {
    db: Connection,
}

impl Dictionary {
    pub fn open(path: &Path) -> Option<Dictionary> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        db.query_row("SELECT id FROM entries LIMIT 1", [], |_| Ok(())).ok()?;
        Some(Dictionary { db })
    }

    fn entries(&self, word: &str) -> rusqlite::Result<Vec<Entry>> {
        self.db
            .prepare_cached("SELECT head, senses FROM entries WHERE fold = ?1 ORDER BY id")?
            .query_map([fold(word)], |r| {
                let mut senses = String::new();
                let _ = ZlibDecoder::new(&r.get::<_, Vec<u8>>(1)?[..]).read_to_string(&mut senses);
                Ok(Entry { head: r.get(0)?, senses: senses.lines().map(String::from).collect() })
            })?
            .collect()
    }

    pub fn find(&self, word: &str) -> rusqlite::Result<Found> {
        let entries = self.entries(word)?;
        if !entries.is_empty() {
            return Ok(Found { under: None, entries });
        }
        for guess in guesses(&word.to_lowercase()) {
            let entries = self.entries(&guess)?;
            if !entries.is_empty() {
                return Ok(Found { under: Some(guess), entries });
            }
        }
        Ok(Found::default())
    }
}

/// "Case=Nominative, Gender=Feminine, Number=Singular" as "nom. sg. f."
pub fn grammar(tag: &str) -> String {
    let get = |key: &str| tag.split(", ").find_map(|p| p.strip_prefix(key)?.strip_prefix('='));
    let short = |v: &str| {
        let known = [
            ("Nominative", "nom."), ("Accusative", "acc."), ("Instrumental", "instr."), ("Dative", "dat."), ("Ablative", "abl."),
            ("Genitive", "gen."), ("Locative", "loc."), ("Vocative", "voc."), ("Singular", "sg."), ("Dual", "du."), ("Plural", "pl."),
            ("Masculine", "m."), ("Feminine", "f."), ("Neuter", "n."), ("Cpd", "in compound"),
        ];
        known.iter().find(|k| k.0 == v).map_or_else(|| v.to_lowercase(), |k| k.1.into())
    };
    let keys = ["Case", "Person", "Number", "Gender", "Tense", "Mood", "Voice", "VerbForm"];
    let mut out: Vec<String> = keys.iter().filter_map(|k| get(k)).map(short).collect();
    // What this does not know is shown as it is
    out.extend(tag.split(", ").filter(|p| !p.is_empty() && *p != "_" && !keys.iter().any(|k| p.starts_with(&format!("{k}=")))).map(String::from));
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;

    fn small() -> Dictionary {
        let db = Connection::open_in_memory().unwrap();
        db.execute("CREATE TABLE entries(id INTEGER PRIMARY KEY, key TEXT, fold TEXT, head TEXT, senses BLOB)", []).unwrap();
        for word in ["niyuj", "dharma", "saṃgha", "sattva", "upacchettṛ", "bhagavat"] {
            let mut e = ZlibEncoder::new(Vec::new(), Compression::fast());
            e.write_all(b"one\ntwo").unwrap();
            db.execute("INSERT INTO entries(key, fold, head, senses) VALUES (?1, ?2, ?1, ?3)", rusqlite::params![word, fold(word), e.finish().unwrap()]).unwrap();
        }
        Dictionary { db }
    }

    #[test]
    fn spellings_of_one_word_are_one() {
        assert_eq!(fold("saṅgha"), fold("saṃgha"));
        assert_eq!(fold("satva"), fold("sattva"));
        assert_ne!(fold("kāla"), fold("kala"));
    }

    #[test]
    fn what_has_no_entry_is_looked_for_by_its_stem() {
        let d = small();
        assert_eq!(d.find("dharma").unwrap(), Found { under: None, entries: vec![Entry { head: "dharma".into(), senses: vec!["one".into(), "two".into()] }] });
        assert_eq!(d.find("bhagavant").unwrap().under.as_deref(), Some("bhagavat"));
        assert_eq!(d.find("dharmāṇām").unwrap(), Found::default());
        assert_eq!(d.find("anupacchettṛ").unwrap().under.as_deref(), Some("upacchettṛ"));
        assert_eq!(d.find("niyojay").unwrap().under.as_deref(), Some("niyuj"));
        assert_eq!(d.find("xyz").unwrap(), Found::default());
    }

    #[test]
    fn grammar_is_brief() {
        assert_eq!(grammar("Case=Nominative, Gender=Feminine, Number=Singular"), "nom. sg. f.");
        assert_eq!(grammar("_"), "");
        assert_eq!(grammar(""), "");
    }
}
