//! The reader's notes, and the answers that they keep.

use crate::{Choice, Texts, Passage, Problem, Stretch, lock, said};
use std::path::Path;
use std::sync::{Arc, Mutex};
use triveni::notes::{self, Note, Notes, Place, Saved};

/// A note of the reader's, or one that an AI wrote for them.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Jotting {
    pub id: i64,
    /// Where it stands; empty if it is about all of the passage.
    pub place: String,
    pub quote: String,
    /// The language of the quotation: sa, en, bo or zh.
    pub lang: String,
    /// Empty for a mere underline.
    pub body: String,
    pub model: String,
    /// What it marks. None, if it is about all of the passage or is lost.
    pub marks: Vec<Stretch>,
    /// Its words are not in the text any more.
    pub lost: bool,
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
    pub model: String,
    pub mode: String,
}

impl From<Saved> for Exchange {
    fn from(s: Saved) -> Exchange {
        Exchange { question: s.question, answer: s.answer, model: s.model, mode: s.mode }
    }
}

#[derive(uniffi::Object)]
pub struct Notebook {
    notes: Mutex<Notes>,
}

impl Notebook {
    fn all(&self, passage: &Passage, library: &Texts) -> Result<Vec<(Note, Place)>, Problem> {
        let labels = library.passages(&passage.page.work.file)?;
        lock(&self.notes).on(&passage.page, &labels).map_err(said)
    }
}

#[uniffi::export]
impl Notebook {
    #[uniffi::constructor]
    pub fn open(path: &str) -> Result<Arc<Self>, Problem> {
        Ok(Arc::new(Notebook { notes: Mutex::new(Notes::open(Path::new(path)).map_err(said)?) }))
    }

    pub fn on(&self, passage: &Passage, library: &Texts) -> Result<Vec<Jotting>, Problem> {
        let jotting = |(note, place): (Note, Place)| {
            let (number, marks) = match &place {
                Place::At(spot) => (notes::number(&passage.page, spot), passage.stretches(spot)),
                Place::Lost => (note.place.clone(), Vec::new()),
                Place::Passage => (String::new(), Vec::new()),
            };
            let lang = passage.page.versions.iter().find(|v| v.name == note.side).map_or("sa", |v| &v.lang).to_string();
            let quote = match lang.as_str() {
                "sa" => triveni::script::written(&note.quote, passage.view.devanagari).0,
                _ => note.quote,
            };
            Jotting { id: note.id, place: number, quote, lang, body: note.body, model: note.model, marks, lost: place == Place::Lost }
        };
        Ok(self.all(passage, library)?.into_iter().map(jotting).collect())
    }

    /// Keep a new note on these words, or on all of the passage. Without a body
    /// it is an underline.
    pub fn add(&self, passage: &Passage, on: Option<Choice>, body: &str, model: &str) -> Result<i64, Problem> {
        let spot = match &on {
            Some(choice) => Some(passage.spot(choice).ok_or_else(|| said("There are no words there."))?),
            None => None,
        };
        lock(&self.notes).keep(&Note::on(&passage.page, spot.as_ref(), body, model)).map_err(said)
    }

    /// Write another body for a note of this passage.
    pub fn rewrite(&self, passage: &Passage, library: &Texts, id: i64, body: &str) -> Result<(), Problem> {
        let (mut note, _) = self.all(passage, library)?.into_iter().find(|(n, _)| n.id == id).ok_or_else(|| said("The note is gone."))?;
        note.body = body.into();
        lock(&self.notes).keep(&note).map_err(said)?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<(), Problem> {
        lock(&self.notes).delete(id).map_err(said)
    }

    pub fn saved(&self, passage: &Passage) -> Result<Vec<Exchange>, Problem> {
        Ok(lock(&self.notes).saved(&passage.page).map_err(said)?.into_iter().map(Exchange::from).collect())
    }

    pub fn save(&self, passage: &Passage, e: Exchange) -> Result<(), Problem> {
        let saved = Saved { question: e.question, answer: e.answer, model: e.model, mode: e.mode };
        lock(&self.notes).save(&passage.page, &saved).map_err(said)
    }

    pub fn forget(&self, passage: &Passage, question: &str) -> Result<(), Problem> {
        lock(&self.notes).forget(&passage.page, question).map_err(said)
    }
}
