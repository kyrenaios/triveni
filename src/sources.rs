//! The sources of the texts, and tools/get.py, which fetches them.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// A source whose texts each user fetches.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub key: String,
    pub name: String,
    pub link: String,
    /// Why its texts do not come with Triveni.
    pub why: String,
    pub texts: u64,
    /// How many of them the library has.
    pub here: u64,
    /// The bytes to download, and those on the disk.
    pub size: u64,
    pub kept: u64,
    /// Texts that our corrections have changed since they were made.
    pub behind: u64,
}

/// What get.py says in a line.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    /// What it does, and how far it is, from 0 to 1, if that is known.
    Doing(String, Option<f64>),
    Done(Answer),
    Failed(String),
}

/// What was asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    pub sources: Vec<Source>,
    /// The bytes of a newer library to take in; 0 if there is none.
    pub update: u64,
    /// Those of the Tibetan dictionaries that are not here; 0 if all are, or none is out yet.
    pub tibetan: u64,
    /// Our translations that are newer on GitHub: the text, and what is here.
    pub ours: Vec<(String, Have)>,
    /// Those of them that were fetched.
    pub files: Vec<PathBuf>,
}

/// What there is here of a translation of ours that is not as on GitHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Have {
    Nothing,
    /// One that we published before.
    Older,
    /// One that we never published, so that the user has made it.
    Changed,
}

/// The folder that has the tools, our corrections and the lists: where it was
/// installed, or the one Triveni was built in.
pub fn share() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    std::env::var_os("TRIVENI_SHARE")
        .map(PathBuf::from)
        .into_iter()
        .chain([folder.join("../lib/triveni"), folder.join("../.."), folder.join("../../..")])
        .find(|f| f.join("tools/get.py").exists())
}

pub fn size(bytes: u64) -> String {
    match bytes / 1_000_000 {
        0 => "less than 1 MB".into(),
        mb if mb >= 1000 => format!("{:.1} GB", bytes as f64 / 1e9),
        mb => format!("{mb} MB"),
    }
}

pub fn read(line: &str) -> Option<Said> {
    let v: Value = serde_json::from_str(line).ok()?;
    if let Some(error) = v["error"].as_str() {
        return Some(Said::Failed(error.into()));
    }
    if v["done"].as_bool() == Some(true) {
        let text = |s: &Value, key: &str| s[key].as_str().unwrap_or_default().to_string();
        let number = |s: &Value, key: &str| s[key].as_u64().unwrap_or_default();
        let sources = v["sources"].as_array().into_iter().flatten().map(|s| Source {
            key: text(s, "key"),
            name: text(s, "name"),
            link: text(s, "link"),
            why: text(s, "why"),
            texts: number(s, "texts"),
            here: number(s, "here"),
            size: number(s, "size"),
            kept: number(s, "kept"),
            behind: number(s, "behind"),
        });
        let ours = v["ours"].as_array().into_iter().flatten().map(|o| {
            let have = match o["have"].as_str() {
                Some("none") => Have::Nothing,
                Some("older") => Have::Older,
                _ => Have::Changed,
            };
            (text(o, "file"), have)
        });
        let files = v["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(PathBuf::from);
        return Some(Said::Done(Answer { sources: sources.collect(), update: number(&v, "update"), tibetan: number(&v, "tibetan"), ours: ours.collect(), files: files.collect() }));
    }
    let (at, of) = (v["at"].as_f64()?, v["of"].as_f64()?);
    Some(Said::Doing(v["what"].as_str()?.into(), (of > 0.0).then(|| (at / of).clamp(0.0, 1.0))))
}

/// The release of the texts that goes with this version of the program.
pub fn release(share: &Path) -> Option<String> {
    let known: Value = serde_json::from_slice(&std::fs::read(share.join("data/downloads.json")).ok()?).ok()?;
    known["release"]["tag"].as_str().map(String::from)
}

/// The translations of ours that come with Triveni.
pub fn ours(share: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(share.join("translations")).into_iter().flatten().flatten().map(|f| f.path()).collect();
    files.retain(|f| {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with("SA_") && name.ends_with(".json") && !name.ends_with(".review.json")
    });
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_translations_are_understood() {
        let Some(Said::Done(a)) = read(r#"{"done": true, "ours": [{"file": "SA_a", "have": "older"}, {"file": "SA_b", "have": "none"}, {"file": "SA_c", "have": "changed"}]}"#) else { panic!() };
        assert_eq!(a.ours, [("SA_a".into(), Have::Older), ("SA_b".into(), Have::Nothing), ("SA_c".into(), Have::Changed)]);
        let Some(Said::Done(a)) = read(r#"{"done": true, "files": ["/x/SA_a.json"]}"#) else { panic!() };
        assert_eq!(a.files, [PathBuf::from("/x/SA_a.json")]);
    }

    #[test]
    fn the_lines_are_understood() {
        assert_eq!(read(r#"{"what": "Downloading", "at": 5, "of": 20}"#), Some(Said::Doing("Downloading".into(), Some(0.25))));
        assert_eq!(read(r#"{"what": "Checking", "at": 0, "of": 0}"#), Some(Said::Doing("Checking".into(), None)));
        assert_eq!(read(r#"{"error": "no"}"#), Some(Said::Failed("no".into())));
        assert_eq!(read(r#"{"done": true}"#), Some(Said::Done(Answer::default())));
        assert_eq!(read("Traceback"), None);
        let Some(Said::Done(Answer { sources: all, update: 7, tibetan: 3, .. })) = read(r#"{"done": true, "update": 7, "tibetan": 3, "sources": [{"key": "dsbc", "texts": 253, "here": 2, "size": 24000000}]}"#) else { panic!() };
        assert_eq!((all[0].key.as_str(), all[0].texts, all[0].here, size(all[0].size)), ("dsbc", 253, 2, "24 MB".to_string()));
    }

    #[test]
    fn every_text_has_its_source() {
        let list = include_str!("../data/sources.tsv");
        for line in list.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            assert!(fields.len() == 6 && matches!(fields[2], "0" | "1"), "{line}");
            assert_eq!(fields[2] == "0", fields[3] == "no licence found", "{line}");
        }
    }
}
