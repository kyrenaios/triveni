//! The dictionaries: Monier-Williams for the Sanskrit, and three for Tibetan.

use crate::{Choice, Passage, Problem, Span, lock, passage, said, spans};
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Mutex};
use triveni::dictionary::{self, Dictionary};
use triveni::lookup::{chosen_syllables, negated, touched, words_at};
use triveni::script;
use triveni::store::{Cell, Word};
use triveni::tibetan::Tibetan;

const MONIER: &str = "<b>Monier-Williams</b> · 1899, <a href=\"https://www.sanskrit-lexicon.uni-koeln.de/\">Cologne</a>";

/// A word that may be meant.
#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Meant {
    /// As it is in the text, or with its sandhi undone.
    pub form: String,
    /// What to look for.
    pub key: String,
    /// "nom. sg. f."; empty if it is not parsed.
    pub grammar: String,
    /// Corrected after the automatic analysis.
    pub checked: bool,
    /// Another way to cut it, which would say "not".
    pub other: Option<String>,
    /// For Tibetan: its letters in Wylie, and how it is said.
    pub wylie: String,
    pub phonetics: String,
    /// Where it is, if it may be longer than what was touched.
    pub place: Option<Choice>,
}

/// What was touched, and the words that it may be of.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Looked {
    pub tibetan: bool,
    pub written: String,
    /// What another edition has here.
    pub readings: Vec<String>,
    /// The words come from the analysis of the text.
    pub parsed: bool,
    pub words: Vec<Meant>,
    /// Which of them to open with.
    pub first: u32,
    /// Of what was touched, if it is in no word.
    pub wylie: String,
    pub phonetics: String,
}

#[derive(uniffi::Record, Debug, Clone)]
pub struct Entry {
    pub head: String,
    pub senses: Vec<Vec<Span>>,
}

/// The entries of one dictionary.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Book {
    pub credit: Vec<Span>,
    /// What they are under, where that is not the word asked for.
    pub under: Option<String>,
    pub entries: Vec<Entry>,
}

fn book(credit: &str, under: Option<String>, entries: Vec<dictionary::Entry>) -> Book {
    let entry = |e: dictionary::Entry| Entry { head: e.head, senses: e.senses.iter().map(|s| spans(s)).collect() };
    Book { credit: spans(credit), under, entries: entries.into_iter().map(entry).collect() }
}

#[derive(uniffi::Object)]
pub struct Lexicon {
    sanskrit: Mutex<Dictionary>,
    tibetan: Mutex<Tibetan>,
}

#[uniffi::export]
impl Lexicon {
    /// The dictionaries in this folder.
    #[uniffi::constructor]
    pub fn open(folder: &str) -> Result<Arc<Self>, Problem> {
        let folder = Path::new(folder);
        let sanskrit = Dictionary::open(&folder.join("dictionary.sqlite")).ok_or_else(|| said("The Sanskrit dictionary cannot be read."))?;
        let tibetan = Tibetan::open(folder).ok_or_else(|| said("The Tibetan dictionaries cannot be read."))?;
        Ok(Arc::new(Lexicon { sanskrit: Mutex::new(sanskrit), tibetan: Mutex::new(tibetan) }))
    }

    /// The words that were touched. None if there is no dictionary for them,
    /// or if they are too many for a word.
    pub fn look(&self, passage: &Passage, on: Choice) -> Result<Option<Looked>, Problem> {
        if on.whole {
            return Ok(None);
        }
        match passage.cell(on.side, on.from_row) {
            None if on.side == 0 => Ok(sanskrit(passage, &on)),
            Some(Cell::Tibetan { wylie, unicode }) => self.tibetan(passage, &on, wylie, unicode),
            _ => Ok(None),
        }
    }

    pub fn entries(&self, tibetan: bool, key: &str) -> Result<Vec<Book>, Problem> {
        if tibetan {
            let found = lock(&self.tibetan).entries(key).map_err(said)?;
            return Ok(found.into_iter().map(|(source, entries)| book(source.credit, None, entries)).collect());
        }
        let found = lock(&self.sanskrit).find(key).map_err(said)?;
        Ok(if found.entries.is_empty() { Vec::new() } else { vec![book(MONIER, found.under, found.entries)] })
    }
}

fn sanskrit(passage: &Passage, on: &Choice) -> Option<Looked> {
    let (_, places) = script::written(&passage.row(on.from_row)?.text, passage.view.devanagari);
    let numbers = touched(&places, &passage.chars(on))?;
    if numbers.len() > 2 {
        return None;
    }
    let asked = words_at(&passage.page, on.from_row as usize, numbers)?;
    let plain = |form: &str| Meant {
        form: form.into(),
        key: form.into(),
        grammar: String::new(),
        checked: false,
        other: None,
        wylie: String::new(),
        phonetics: String::new(),
        place: None,
    };
    let word = |(i, w): (usize, &Word)| Meant {
        key: w.lemma.clone(),
        grammar: dictionary::grammar(&w.tag),
        checked: w.checked,
        other: i.checked_sub(1).filter(|_| !w.checked).and_then(|b| negated(&asked.words[b], w)),
        ..plain(&w.form)
    };
    let words = if asked.parsed { asked.words.iter().enumerate().map(word).collect() } else { vec![plain(&asked.written)] };
    Some(Looked {
        tibetan: false,
        // The last word of a compound carries its sense
        first: asked.words.iter().position(|w| !w.form.ends_with('-')).unwrap_or(0) as u32,
        written: on.text.clone(),
        readings: asked.readings.clone(),
        parsed: asked.parsed,
        words,
        wylie: String::new(),
        phonetics: String::new(),
    })
}

impl Lexicon {
    fn tibetan(&self, passage: &Passage, on: &Choice, wylie: &str, unicode: &str) -> Result<Option<Looked>, Problem> {
        let Some((own, roman)) = passage::both(wylie, unicode) else { return Ok(None) };
        let here = if passage.view.wylie { &roman } else { &own };
        let Some(chosen) = chosen_syllables(here, passage.chars(on)) else { return Ok(None) };
        let all = lock(&self.tibetan);
        let letters: Vec<char> = wylie.chars().collect();
        let said_as = |at: &Range<usize>| -> (String, String) {
            (letters[roman[at.start].at.start..roman[at.end - 1].at.end].iter().collect(), all.phonetics(&roman, at.clone()).unwrap_or_default())
        };
        let place = |at: &Range<usize>| passage.part(on.side, on.from_row, &(here[at.start].at.start..here[at.end - 1].at.end));
        let words = all.words(&roman, chosen.clone()).map_err(said)?;
        let word = |m: triveni::tibetan::Match| {
            let (place, (wylie, phonetics)) = (place(&m.at), said_as(&m.at));
            let form = place.as_ref().map(|p| p.text.clone()).unwrap_or_default();
            Meant { form, key: m.key, grammar: String::new(), checked: false, other: None, wylie, phonetics, place }
        };
        let words: Vec<Meant> = words.into_iter().map(word).collect();
        let (wylie, phonetics) = said_as(&chosen);
        Ok(Some(Looked { tibetan: true, written: on.text.clone(), readings: Vec::new(), parsed: false, words, first: 0, wylie, phonetics }))
    }
}

/// Where the Tibetan dictionaries are from.
#[uniffi::export]
pub fn tibetan_credits() -> Vec<Vec<Span>> {
    triveni::tibetan::SOURCES.iter().map(|s| spans(s.credit)).collect()
}
