//! The reader's own: notes on the text, and questions kept with their
//! answers. In a file apart from the pages, which can be fetched again.

use crate::markup;
use crate::script;
use crate::store::{Cell, Page};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::ops::Range;
use std::path::Path;

/// A part of the page on the screen: words in one text of a row, or whole rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub row: usize,
    /// How many rows; none for words.
    pub lines: usize,
    /// The name of the version; empty for the Sanskrit.
    pub side: String,
    /// The characters in that text.
    pub words: Range<usize>,
}

impl Spot {
    pub fn lines(from: usize, to: usize) -> Spot {
        Spot { row: from.min(to), lines: from.abs_diff(to) + 1, side: String::new(), words: 0..0 }
    }

    pub fn has_row(&self, row: usize) -> bool {
        (self.row..self.row + self.lines.max(1)).contains(&row)
    }
}

/// Where a note stands in the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// It is about all of the passage.
    Passage,
    At(Spot),
    /// Its words are not in the text any more.
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// 0 before it is kept.
    pub id: i64,
    pub work: String,
    pub passage: String,
    /// The last number at or before its row, and how many rows after it.
    pub place: String,
    pub after: usize,
    pub lines: usize,
    /// The name of the version it is on; empty for the Sanskrit.
    pub side: String,
    /// Where its words were in the row, and what they are.
    pub at: usize,
    pub quote: String,
    /// Empty for a mere underline.
    pub body: String,
    /// The model that wrote it; empty for the reader.
    pub model: String,
}

/// A question kept with its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub question: String,
    pub answer: String,
    pub model: String,
    pub mode: String,
}

/// The text of a row in the Sanskrit, in Roman letters, or in a version (the
/// Tibetan in its own); empty if it has none.
pub fn text(page: &Page, row: usize, side: &str) -> String {
    let Some(r) = page.rows.get(row) else { return String::new() };
    if side.is_empty() {
        return r.text.clone();
    }
    let Some(v) = page.versions.iter().position(|v| v.name == side) else { return String::new() };
    match &page.cells[v][row] {
        Cell::Above | Cell::Unaligned => String::new(),
        cell => markup::plain(&markup::cell(cell, page.versions[v].kind.is_ai(), false)),
    }
}

/// Its letters to compare, each with the character it comes from: whatever
/// the case, the spaces and the kind of apostrophe or anusvara.
fn fold(text: &str) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::new();
    for (i, c) in text.chars().enumerate() {
        if c.is_whitespace() {
            if out.last().is_some_and(|l| l.0 != ' ') {
                out.push((' ', i));
            }
            continue;
        }
        for c in c.to_lowercase() {
            let c = match c {
                '’' | 'ʼ' => '\'',
                'ṁ' => 'ṃ',
                '|' => '/',
                c => c,
            };
            out.push((c, i));
        }
    }
    while out.last().is_some_and(|l| l.0 == ' ') {
        out.pop();
    }
    out
}

/// Where `quote` stands in `text`, in characters.
fn places(text: &str, quote: &str) -> Vec<Range<usize>> {
    let (hay, needle) = (fold(text), fold(quote));
    if needle.is_empty() || needle.len() > hay.len() {
        return Vec::new();
    }
    (0..=hay.len() - needle.len())
        .filter(|&i| {
            let end = i + needle.len();
            hay[i..end].iter().map(|h| h.0).eq(needle.iter().map(|n| n.0))
        })
        .map(|i| hay[i].1..hay[i + needle.len() - 1].1 + 1)
        .collect()
}

/// Letters that run on without spaces between the words.
fn runs_on(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

/// The words chosen in a text of a row, if there are any: whole ones,
/// wherever in them the pointer was.
pub fn words(page: &Page, row: usize, side: &str, chosen: Range<usize>) -> Option<Spot> {
    let chars: Vec<char> = text(page, row, side).chars().collect();
    let (mut start, mut end) = (chosen.start.min(chars.len()), chosen.end.min(chars.len()));
    let letter = |i: usize| chars[i].is_alphabetic() && !runs_on(chars[i]);
    while start < end && chars[start].is_whitespace() {
        start += 1;
    }
    while end > start && chars[end - 1].is_whitespace() {
        end -= 1;
    }
    if start >= end {
        return None;
    }
    while start > 0 && letter(start) && letter(start - 1) {
        start -= 1;
    }
    while end < chars.len() && letter(end - 1) && letter(end) {
        end += 1;
    }
    let any = chars[start..end].iter().any(|c| c.is_alphabetic());
    any.then(|| Spot { row, lines: 0, side: side.into(), words: start..end })
}

/// The number shown for a spot: 1.1, or 1.1–1.5.
pub fn number(page: &Page, spot: &Spot) -> String {
    let of = |row: usize| page.rows.get(row).map_or("", |r| &r.reference);
    let (from, to) = (of(spot.row), of(spot.row + spot.lines.max(1) - 1));
    if from == to { from.into() } else { format!("{from}–{to}") }
}

/// The text, and the page in it.
pub fn address(page: &Page) -> (&str, &str) {
    (&page.work.file, &page.label)
}

/// The passage that stands where `gone` was, which the text has no more: the
/// last that starts at its number or before it. Rows that were taken out move
/// the bounds of those after them.
fn heir<'a>(gone: &str, labels: &'a [String]) -> Option<&'a str> {
    let start = |label: &str| -> Vec<u64> {
        let first = label.split(['–', '·']).next().unwrap_or_default();
        first.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
    };
    let at = start(gone);
    labels.iter().rev().find(|l| start(l) <= at).or(labels.first()).map(String::as_str)
}

impl Note {
    /// A note on `spot`, or on all of the passage.
    pub fn on(page: &Page, spot: Option<&Spot>, body: &str, model: &str) -> Note {
        let (work, passage) = address(page);
        let mut note = Note {
            id: 0,
            work: work.into(),
            passage: passage.into(),
            place: String::new(),
            after: 0,
            lines: 0,
            side: String::new(),
            at: 0,
            quote: String::new(),
            body: body.into(),
            model: model.into(),
        };
        let Some(spot) = spot else { return note };
        note.place = page.rows.get(spot.row).map_or(String::new(), |r| r.reference.clone());
        (note.lines, note.side) = (spot.lines, spot.side.clone());
        let line = text(page, spot.row, &spot.side);
        if spot.lines > 0 {
            note.quote = line.trim().into();
        } else {
            note.at = spot.words.start;
            note.quote = line.chars().skip(spot.words.start).take(spot.words.len()).collect();
        }
        note
    }

    /// Where it is in the page: at its number, or where its words have gone.
    pub fn place(&self, page: &Page) -> Place {
        if self.lines == 0 && self.quote.is_empty() {
            return Place::Passage;
        }
        let base = if self.place.is_empty() { Some(0) } else { page.find(&self.place) };
        let home = base.map(|b| b + self.after);
        let mut rows: Vec<usize> = (0..page.rows.len()).collect();
        rows.sort_by_key(|r| home.map_or(*r, |h| r.abs_diff(h)));
        for row in rows {
            let line = text(page, row, &self.side);
            if self.lines > 0 {
                // An untranslated or empty line has only its number
                if fold(&line).iter().map(|f| f.0).eq(fold(&self.quote).iter().map(|f| f.0)) {
                    let lines = self.lines.min(page.rows.len() - row);
                    return Place::At(Spot { row, lines, side: self.side.clone(), words: 0..0 });
                }
            } else if let Some(words) = places(&line, &self.quote).into_iter().min_by_key(|w| w.start.abs_diff(self.at)) {
                return Place::At(Spot { row, lines: 0, side: self.side.clone(), words });
            }
        }
        Place::Lost
    }
}

/// A note that the AI proposes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub place: String,
    pub quote: String,
    pub body: String,
}

/// What opens the block of notes in an answer.
pub const FENCE: &str = "```notes";

/// Take the notes out of an answer. An error if there is a block of them that
/// cannot be read.
pub fn proposals(answer: &str) -> (String, Result<Vec<Proposal>, ()>) {
    let Some((before, block)) = answer.split_once(FENCE) else { return (answer.into(), Ok(Vec::new())) };
    let (block, after) = block.split_once("\n```").unwrap_or((block, ""));
    let rest = format!("{}\n\n{}", before.trim_end(), after.trim_start_matches('`').trim_start());
    let read = serde_json::from_str::<Vec<serde_json::Value>>(block.trim()).map_err(|_| ()).map(|list| {
        let text = |v: &serde_json::Value, key: &str| v[key].as_str().unwrap_or_default().trim().to_string();
        list.iter()
            .map(|v| Proposal {
                place: text(v, "place").trim_matches(['[', ']', '§']).into(),
                quote: text(v, "quote").trim_matches('`').into(),
                body: text(v, "note"),
            })
            .filter(|p| !p.body.is_empty())
            .collect()
    });
    (rest.trim().into(), read)
}

impl Proposal {
    /// Where it belongs, if its words are in the passage.
    pub fn spot(&self, page: &Page) -> Option<Spot> {
        let home = page.find(&self.place);
        if self.quote.is_empty() {
            return home.map(|row| Spot::lines(row, row));
        }
        // The answer may write the Sanskrit in Devanagari
        let quote = script::from_devanagari(&self.quote);
        let mut rows: Vec<usize> = (0..page.rows.len()).collect();
        rows.sort_by_key(|r| home.map_or(*r, |h| r.abs_diff(h)));
        let sides: Vec<&str> = std::iter::once("").chain(page.versions.iter().map(|v| v.name.as_str())).collect();
        for side in &sides {
            for &row in &rows {
                let line = text(page, row, side);
                let chars: Vec<char> = line.chars().collect();
                // Not "ca" in the middle of another word
                let letter = |i: Option<usize>| i.and_then(|i| chars.get(i)).is_some_and(|c| c.is_alphabetic() && !runs_on(*c));
                let whole = |w: &Range<usize>| !letter(w.start.checked_sub(1)) && !letter(Some(w.end));
                if let Some(words) = places(&line, &quote).into_iter().find(whole) {
                    return Some(Spot { row, lines: 0, side: side.to_string(), words });
                }
            }
        }
        // A member of a compound: the whole of it, if it is where the answer says
        let row = home.filter(|_| quote.chars().count() > 3)?;
        places(&text(page, row, ""), &quote).into_iter().find_map(|w| words(page, row, "", w))
    }
}

pub struct Notes {
    db: Connection,
}

fn read(r: &Row) -> rusqlite::Result<Note> {
    Ok(Note {
        id: r.get(0)?,
        work: r.get(1)?,
        passage: r.get(2)?,
        place: r.get(3)?,
        after: r.get::<_, i64>(4)? as usize,
        lines: r.get::<_, i64>(5)? as usize,
        side: r.get(6)?,
        at: r.get::<_, i64>(7)? as usize,
        quote: r.get(8)?,
        body: r.get(9)?,
        model: r.get(10)?,
    })
}

impl Notes {
    pub fn open(path: &Path) -> rusqlite::Result<Notes> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS notes (
                 id INTEGER PRIMARY KEY,
                 work TEXT NOT NULL,
                 passage TEXT NOT NULL,
                 place TEXT NOT NULL,
                 after INTEGER NOT NULL,
                 lines INTEGER NOT NULL,
                 side TEXT NOT NULL,
                 at INTEGER NOT NULL,
                 quote TEXT NOT NULL,
                 body TEXT NOT NULL,
                 model TEXT NOT NULL,
                 created INTEGER NOT NULL DEFAULT (unixepoch()),
                 changed INTEGER NOT NULL DEFAULT (unixepoch())
             );
             CREATE INDEX IF NOT EXISTS notes_by_work ON notes (work);
             CREATE TABLE IF NOT EXISTS answers (
                 id INTEGER PRIMARY KEY,
                 work TEXT NOT NULL,
                 passage TEXT NOT NULL,
                 question TEXT NOT NULL,
                 answer TEXT NOT NULL,
                 model TEXT NOT NULL,
                 mode TEXT NOT NULL,
                 created INTEGER NOT NULL DEFAULT (unixepoch()),
                 UNIQUE (work, passage, question)
             );",
        )?;
        Ok(Notes { db })
    }

    /// Let the page have what was kept on passages that the text has no more,
    /// and whose heir it is: questions, and notes on all of the passage.
    /// `labels` are the passages that there are.
    fn inherit(&self, page: &Page, labels: &[String]) -> rusqlite::Result<()> {
        let (work, passage) = address(page);
        let kept: Vec<String> = self
            .db
            .prepare_cached("SELECT passage FROM answers WHERE work = ?1 UNION SELECT passage FROM notes WHERE work = ?1 AND lines = 0 AND quote = ''")?
            .query_map([work], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for gone in kept.iter().filter(|k| !labels.contains(k) && heir(k, labels) == Some(passage)) {
            // The same question may have an answer here already
            self.db.execute("UPDATE OR IGNORE answers SET passage = ?3 WHERE work = ?1 AND passage = ?2", [work, gone, passage])?;
            self.db.execute("UPDATE notes SET passage = ?3 WHERE work = ?1 AND passage = ?2 AND lines = 0 AND quote = ''", [work, gone, passage])?;
        }
        Ok(())
    }

    /// The notes on a page, in the order of the text. `labels` are the passages
    /// that the work has: the notes of one that is gone are shown where their
    /// words are now, and at its heir.
    pub fn on(&self, page: &Page, labels: &[String]) -> rusqlite::Result<Vec<(Note, Place)>> {
        self.inherit(page, labels)?;
        let (work, passage) = address(page);
        let all: Vec<Note> = self
            .db
            .prepare_cached(
                "SELECT id, work, passage, place, after, lines, side, at, quote, body, model
                 FROM notes WHERE work = ?1 ORDER BY id",
            )?
            .query_map([work], read)?
            .collect::<Result<_, _>>()?;
        let mut here: Vec<(Note, Place)> = all
            .into_iter()
            .filter_map(|note| {
                let place = note.place(page);
                let gone = !labels.contains(&note.passage);
                let ours = note.passage == passage || gone && (matches!(place, Place::At(_)) || heir(&note.passage, labels) == Some(passage));
                ours.then_some((note, place))
            })
            .collect();
        here.sort_by_key(|(_, place)| match place {
            Place::Passage => (0, 0, 0),
            Place::At(s) => (1, s.row, s.words.start),
            Place::Lost => (2, 0, 0),
        });
        Ok(here)
    }

    /// Keep a new note, or the changes to one. Its number.
    pub fn keep(&self, n: &Note) -> rusqlite::Result<i64> {
        if n.id != 0 {
            self.db.execute(
                "UPDATE notes SET body = ?2, model = ?3, changed = unixepoch() WHERE id = ?1",
                params![n.id, n.body, n.model],
            )?;
            return Ok(n.id);
        }
        self.db.execute(
            "INSERT INTO notes (work, passage, place, after, lines, side, at, quote, body, model)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                n.work, n.passage, n.place, n.after as i64, n.lines as i64, n.side, n.at as i64, n.quote, n.body, n.model
            ],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn delete(&self, id: i64) -> rusqlite::Result<()> {
        self.db.execute("DELETE FROM notes WHERE id = ?1", [id])?;
        Ok(())
    }

    /// The questions kept on a passage, the latest first.
    pub fn saved(&self, page: &Page) -> rusqlite::Result<Vec<Saved>> {
        let (work, passage) = address(page);
        self.db
            .prepare_cached("SELECT question, answer, model, mode FROM answers WHERE work = ?1 AND passage = ?2 ORDER BY id DESC")?
            .query_map([work, passage], |r| Ok(Saved { question: r.get(0)?, answer: r.get(1)?, model: r.get(2)?, mode: r.get(3)? }))?
            .collect()
    }

    /// Whether this very answer is the one kept.
    pub fn is_saved(&self, page: &Page, question: &str, answer: &str) -> bool {
        let (work, passage) = address(page);
        let kept: rusqlite::Result<Option<String>> = self
            .db
            .query_row("SELECT answer FROM answers WHERE work = ?1 AND passage = ?2 AND question = ?3", [work, passage, question], |r| r.get(0))
            .optional();
        kept.is_ok_and(|k| k.as_deref() == Some(answer))
    }

    /// Keep an answer, in the place of an earlier one to the same question.
    pub fn save(&self, page: &Page, s: &Saved) -> rusqlite::Result<()> {
        let (work, passage) = address(page);
        self.db.execute(
            "INSERT OR REPLACE INTO answers (work, passage, question, answer, model, mode) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![work, passage, s.question, s.answer, s.model, s.mode],
        )?;
        Ok(())
    }

    pub fn forget(&self, page: &Page, question: &str) -> rusqlite::Result<()> {
        let (work, passage) = address(page);
        self.db.execute("DELETE FROM answers WHERE work = ?1 AND passage = ?2 AND question = ?3", [work, passage, question])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        let mut page = crate::store::tests::small().page("vajra", 0).unwrap().unwrap();
        page.rows[0].text = "evaṃ mayā śrutam ekasmin /\nsamaye bhagavān".into();
        page.rows[1].text = "śrāvastyāṃ viharati sma //".into();
        page.cells[0] = vec![Cell::Text("Thus *have* I heard".into()), Cell::Above];
        page.cells[3] = vec![Cell::Text("如是我聞".into()), Cell::Unaligned];
        page
    }

    fn db() -> Notes {
        Notes::open(Path::new(":memory:")).unwrap()
    }

    fn quoted(page: &Page, spot: &Spot) -> String {
        text(page, spot.row, &spot.side).chars().skip(spot.words.start).take(spot.words.len()).collect()
    }

    #[test]
    fn a_note_finds_its_words_again() {
        let page = page();
        // From the middle of a word to that of the next
        let spot = words(&page, 0, "", 6..12).unwrap();
        assert_eq!(quoted(&page, &spot), "mayā śrutam");
        let note = Note::on(&page, Some(&spot), "x", "");
        assert_eq!((note.place.as_str(), note.after), ("1", 0));
        assert_eq!(note.place(&page), Place::At(spot));
        // The number is of another row now, and then the words are gone
        let mut other = page.clone();
        other.rows.swap(0, 1);
        assert!(matches!(note.place(&other), Place::At(s) if s.row == 1));
        other.rows.remove(1);
        assert_eq!(note.place(&other), Place::Lost);
        assert!(words(&page, 0, "", 0..0).is_none());
        // As it is shown, without the stars; Chinese has no spaces
        assert_eq!(quoted(&page, &words(&page, 0, "English, DharmaNexus", 6..7).unwrap()), "have");
        assert_eq!(quoted(&page, &words(&page, 0, &page.versions[3].name, 1..2).unwrap()), "是");
    }

    #[test]
    fn notes_on_lines_and_on_the_passage() {
        let page = page();
        let spot = Spot::lines(1, 0);
        assert_eq!((spot.row, spot.lines), (0, 2));
        assert_eq!(number(&page, &spot), "1–2");
        assert_eq!(Note::on(&page, Some(&spot), "x", "").place(&page), Place::At(spot));
        assert_eq!(Note::on(&page, None, "x", "").place(&page), Place::Passage);
    }

    #[test]
    fn notes_are_kept_changed_and_deleted() {
        let (db, page) = (db(), page());
        let spot = words(&page, 0, "English, DharmaNexus", 0..4).unwrap();
        let mut note = Note::on(&page, Some(&spot), "one", "");
        note.id = db.keep(&note).unwrap();
        note.body = "two".into();
        db.keep(&note).unwrap();
        db.keep(&Note::on(&page, None, "all", "M")).unwrap();
        let labels = |all: &[&str]| all.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let there = db.on(&page, &labels(&[&page.label])).unwrap();
        assert_eq!(there.len(), 2);
        assert_eq!(there[1], (note.clone(), Place::At(spot)));
        // Another passage has them only if theirs is gone
        let mut other = page.clone();
        other.label = "1–99".into();
        assert!(db.on(&other, &labels(&[&page.label, "1–99"])).unwrap().is_empty());
        assert_eq!(db.on(&other, &labels(&["0", "1–99", "100"])).unwrap().len(), 2);
        db.delete(note.id).unwrap();
        assert_eq!(db.on(&other, &labels(&["1–99"])).unwrap().len(), 1);
    }

    #[test]
    fn nothing_is_lost_with_a_passage() {
        let labels: Vec<String> = ["1–88", "89–175", "176–260"].map(String::from).into();
        assert_eq!(heir("180–269", &labels), Some("176–260"));
        assert_eq!(heir("91–179", &labels), Some("89–175"));
        let verses: Vec<String> = ["1.1", "1.2", "2.1 · part 2"].map(String::from).into();
        assert_eq!((heir("1.7", &verses), heir("0", &verses)), (Some("1.2"), Some("1.1")));
        let (db, mut page) = (db(), page());
        page.label = "91–179".into();
        let s = Saved { question: "Who?".into(), answer: "Ajax".into(), model: "M".into(), mode: "Q&A".into() };
        db.save(&page, &s).unwrap();
        db.keep(&Note::on(&page, None, "all", "")).unwrap();
        let mut lost = Note::on(&page, Some(&words(&page, 0, "", 6..12).unwrap()), "x", "");
        lost.quote = "gone".into();
        db.keep(&lost).unwrap();
        page.label = "1–88".into();
        assert!(db.on(&page, &labels).unwrap().is_empty() && db.saved(&page).unwrap().is_empty());
        page.label = "89–175".into();
        let there = db.on(&page, &labels).unwrap();
        assert_eq!(there.iter().map(|n| n.1.clone()).collect::<Vec<_>>(), [Place::Passage, Place::Lost]);
        assert_eq!(db.saved(&page).unwrap(), [s]);
    }

    #[test]
    fn a_question_is_kept_with_its_last_answer() {
        let (db, page) = (db(), page());
        let mut s = Saved { question: "Who?".into(), answer: "Ajax".into(), model: "M".into(), mode: "Q&A".into() };
        db.save(&page, &s).unwrap();
        assert!(db.is_saved(&page, "Who?", "Ajax"));
        s.answer = "Hector".into();
        db.save(&page, &s).unwrap();
        assert!(!db.is_saved(&page, "Who?", "Ajax"));
        assert_eq!(db.saved(&page).unwrap(), [s]);
        db.forget(&page, "Who?").unwrap();
        assert!(db.saved(&page).unwrap().is_empty());
    }

    #[test]
    fn proposed_notes_are_looked_for_in_the_passage() {
        let page = page();
        let answer = "Here.\n\n```notes\n[{\"place\": \"[1]\", \"quote\": \"mayā  śrutam\", \"note\": \"a\"},\n\
             {\"place\": \"1\", \"quote\": \"विहरति\", \"note\": \"b\"},\n\
             {\"place\": \"1\", \"quote\": \"dharma\", \"note\": \"c\"},\n\
             {\"place\": \"2\", \"quote\": \"\", \"note\": \"d\"},\n\
             {\"place\": \"1\", \"quote\": \"kasmin\", \"note\": \"e\"},\n\
             {\"place\": \"1\", \"quote\": \"I heard\", \"note\": \"f\"}]\n```\nMore.";
        let (rest, list) = proposals(answer);
        assert_eq!(rest, "Here.\n\nMore.");
        let spots: Vec<_> = list.unwrap().iter().map(|p| p.spot(&page)).collect();
        let quoted = |i: usize| spots[i].as_ref().map(|s: &Spot| (s.row, quoted(&page, s)));
        assert_eq!(quoted(0), Some((0, "mayā śrutam".into())));
        // In Devanagari, and the wrong row
        assert_eq!(quoted(1), Some((1, "viharati".into())));
        assert_eq!(spots[2], None);
        assert_eq!(spots[3], Some(Spot::lines(1, 1)));
        assert_eq!(quoted(4), Some((0, "ekasmin".into())));
        assert_eq!(quoted(5), Some((0, "I heard".into())));
        assert_eq!(proposals("No notes"), ("No notes".into(), Ok(vec![])));
        assert_eq!(proposals("a ```notes\n[oops\n```").1, Err(()));
    }
}
