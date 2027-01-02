//! The library, and the texts in it.

use crate::{Passage, Problem, View, lock, said};
use std::path::Path;
use std::sync::{Arc, Mutex};
use triveni::script;
use triveni::search::Index;
use triveni::store::{self, Kind, Store};

/// The best English that a text has.
#[derive(uniffi::Enum, Clone, Copy, PartialEq, Eq, Debug)]
pub enum English {
    None,
    /// By Triveni, with an AI.
    Ours,
    Human,
    /// DharmaNexus's, by an AI.
    Nexus,
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Work {
    /// Its name in the source, by which its passages are asked for.
    pub file: String,
    pub title: String,
    pub author: String,
    pub shelf: u32,
    pub category: String,
    pub english: English,
}

impl From<&store::Work> for Work {
    fn from(w: &store::Work) -> Work {
        let english = match w.english {
            None => English::None,
            Some(Kind::Ours) => English::Ours,
            Some(Kind::Human) => English::Human,
            Some(Kind::Nexus | Kind::Edition) => English::Nexus,
        };
        Work { file: w.file.clone(), title: w.title.clone(), author: w.author.clone(), shelf: w.shelf as u32, category: w.category.clone(), english }
    }
}

#[derive(uniffi::Record, Debug, Clone)]
pub struct Category {
    /// A slash stands between it and the group it is in.
    pub name: String,
    pub works: Vec<Work>,
}

#[derive(uniffi::Record, Debug, Clone)]
pub struct Shelf {
    pub name: String,
    pub categories: Vec<Category>,
}

/// What the catalogue says of a text.
#[derive(uniffi::Record, Debug, Clone, Default)]
pub struct About {
    pub summary: String,
    pub coverage: String,
    pub edition: String,
    pub etext: String,
    pub source: String,
    pub link: String,
    pub terms: String,
}

impl From<&serde_json::Value> for About {
    fn from(v: &serde_json::Value) -> About {
        let text = |key: &str| v[key].as_str().unwrap_or_default().to_string();
        About {
            summary: text("summary"),
            coverage: text("coverage"),
            edition: text("edition"),
            etext: text("etext"),
            source: text("source"),
            link: text("link"),
            terms: text("terms"),
        }
    }
}

/// The library with what is kept of it to search in.
#[derive(uniffi::Object)]
pub struct Texts {
    pub(crate) store: Mutex<Store>,
    works: Vec<store::Work>,
    index: Mutex<Option<Index>>,
}

#[uniffi::export]
impl Texts {
    /// The file of the texts, and that of our translations.
    #[uniffi::constructor]
    pub fn open(path: &str, ours: &str) -> Result<Arc<Self>, Problem> {
        let store = Store::open_with(Path::new(path), Path::new(ours)).map_err(said)?;
        let works = store.works().map_err(said)?;
        Ok(Arc::new(Texts { store: Mutex::new(store), works, index: Mutex::default() }))
    }

    /// The release that the texts are of.
    pub fn release(&self) -> String {
        lock(&self.store).release()
    }

    /// The shelves, without the empty ones.
    pub fn shelves(&self) -> Result<Vec<Shelf>, Problem> {
        let store = lock(&self.store);
        let order = store.categories().map_err(said)?;
        let of = |shelf: usize| {
            let category = |(_, name): &(usize, String)| Category {
                name: name.clone(),
                works: self.works.iter().filter(|w| w.shelf == shelf && w.category == *name).map(Work::from).collect(),
            };
            order.iter().filter(|(s, _)| *s == shelf).map(category).filter(|c| !c.works.is_empty()).collect::<Vec<_>>()
        };
        let all = store.shelves().map_err(said)?;
        Ok(all.into_iter().enumerate().map(|(i, name)| Shelf { name, categories: of(i) }).filter(|s| !s.categories.is_empty()).collect())
    }

    /// The texts whose title or author is like this, however it is typed; the
    /// best first.
    pub fn find(&self, typed: &str) -> Vec<Work> {
        let mut index = lock(&self.index);
        let found = index.get_or_insert_with(|| Index::new(&self.works)).find(typed);
        found.into_iter().take(100).map(|i| Work::from(&self.works[i])).collect()
    }

    pub fn work(&self, file: &str) -> Option<Work> {
        self.works.iter().find(|w| w.file == file).map(Work::from)
    }

    /// The names of the passages of a text, in their order.
    pub fn passages(&self, file: &str) -> Result<Vec<String>, Problem> {
        let Some(work) = self.works.iter().find(|w| w.file == file) else { return Ok(Vec::new()) };
        lock(&self.store).labels(work.id).map_err(said)
    }

    pub fn about(&self, file: &str) -> About {
        let about: Option<String> = lock(&self.store).db.query_row("SELECT about FROM works WHERE file = ?1", [file], |r| r.get(0)).ok();
        about.and_then(|a| serde_json::from_str(&a).ok()).map(|v: serde_json::Value| About::from(&v)).unwrap_or_default()
    }

    /// The passage of this number, counted from 0.
    pub fn passage(&self, file: &str, n: u32, view: View) -> Result<Option<Arc<Passage>>, Problem> {
        let page = lock(&self.store).page(file, n as i64).map_err(said)?;
        Ok(page.filter(|p| !p.rows.is_empty()).map(|page| Arc::new(Passage::new(page, view))))
    }
}

/// A title or the names of authors, cut where the script changes.
#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Piece {
    pub text: String,
    pub devanagari: bool,
}

fn pieces(all: Vec<(String, bool)>) -> Vec<Piece> {
    all.into_iter().map(|(text, devanagari)| Piece { text, devanagari }).collect()
}

/// A title with its Sanskrit in Devanagari.
#[uniffi::export]
pub fn devanagari_title(title: &str) -> Vec<Piece> {
    pieces(script::title(title))
}

#[uniffi::export]
pub fn devanagari_authors(names: &str) -> Vec<Piece> {
    pieces(script::authors(names))
}
