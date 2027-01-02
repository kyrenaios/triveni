//! A passage as it is on the screen: the Sanskrit and its versions, in rows.

use crate::{About, Span, spans, to_chars, to_utf16};
use std::ops::Range;
use triveni::lookup::{across, margin};
use triveni::notes::{self, Spot};
use triveni::store::{Cell, Kind, Mark, Page, Row};
use triveni::tibetan::{self, Syllable};
use triveni::{markup, script};

/// How the texts are written.
#[derive(uniffi::Record, Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub devanagari: bool,
    /// Tibetan in Wylie's letters.
    pub wylie: bool,
    /// With the sandhi that was added where an edition has none.
    pub sandhi: bool,
}

/// A translation, or the text in another canon.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Version {
    pub name: String,
    /// en, bo or zh.
    pub lang: String,
    pub by: String,
    pub ai: bool,
    /// By Triveni.
    pub ours: bool,
    /// The share of the rows it has something for.
    pub filled: f64,
    /// Who made it and how.
    pub origin: String,
}

#[derive(uniffi::Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Italic,
    Bold,
    Raised,
    /// The editor's own words.
    Editorial,
    /// Only in another edition.
    Added,
    /// Another edition reads otherwise.
    Varies,
}

/// A part of a text that looks different.
#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Styled {
    pub start: u32,
    pub end: u32,
    pub style: Style,
}

#[derive(uniffi::Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Here,
    /// By DharmaNexus, where ours has nothing yet.
    Nexus,
    /// It is part of what stands at a row above.
    Above,
    /// Nothing was matched with this row.
    Unaligned,
}

/// The text of a row in the Sanskrit or in a version, as it is shown.
#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Shown {
    pub text: String,
    pub styled: Vec<Styled>,
    pub state: State,
}

#[derive(uniffi::Record, Debug, Clone)]
pub struct Line {
    /// For the margin.
    pub number: String,
    /// To cite.
    pub reference: String,
    /// The Sanskrit, and then the versions in their order.
    pub sides: Vec<Shown>,
}

/// What another edition has at a row.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Remark {
    pub row: u32,
    pub place: String,
    pub body: String,
}

/// Words in one row, or whole rows.
#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Choice {
    /// 0 for the Sanskrit; a version is one more than its number.
    pub side: u32,
    /// Rows, and not words: then it is of all sides.
    pub whole: bool,
    pub from_row: u32,
    pub from: u32,
    pub to_row: u32,
    /// After the last character.
    pub to: u32,
    /// As it is on the screen.
    pub text: String,
    /// In Roman letters if it is Sanskrit, and Tibetan in its own.
    pub quote: String,
    /// The number of its place: 1.1, or 1.1–1.5.
    pub place: String,
}

/// A part of one text that is marked.
#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct Stretch {
    pub row: u32,
    pub side: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(uniffi::Object)]
pub struct Passage {
    pub(crate) page: Page,
    pub(crate) view: View,
}

/// A text in characters, with the looks of its parts.
struct Laid {
    text: String,
    looks: Vec<(Range<usize>, Style)>,
    state: State,
}

/// The syllables of a Tibetan text in both scripts, if they are the same ones.
pub(crate) fn both(wylie: &str, unicode: &str) -> Option<(Vec<Syllable>, Vec<Syllable>)> {
    let (own, roman) = (tibetan::syllables(unicode), tibetan::syllables(wylie));
    (own.len() == roman.len()).then_some((own, roman))
}

/// From the characters of some syllables to those of their like.
fn over(from: &[Syllable], to: &[Syllable], chosen: &Range<usize>) -> Option<Range<usize>> {
    let hit: Vec<usize> = (0..from.len()).filter(|&i| from[i].at.start < chosen.end && chosen.start < from[i].at.end).collect();
    Some(to[*hit.first()?].at.start..to[*hit.last()?].at.end)
}

impl Passage {
    pub(crate) fn new(mut page: Page, view: View) -> Passage {
        if !view.sandhi {
            page.as_printed();
        }
        Passage { page, view }
    }

    pub(crate) fn row(&self, row: u32) -> Option<&Row> {
        self.page.rows.get(row as usize)
    }

    /// What a version has at a row.
    pub(crate) fn cell(&self, side: u32, row: u32) -> Option<&Cell> {
        self.page.cells.get((side as usize).checked_sub(1)?)?.get(row as usize)
    }

    /// The name of a side in the notes.
    fn name(&self, side: u32) -> &str {
        (side as usize).checked_sub(1).and_then(|v| self.page.versions.get(v)).map_or("", |v| &v.name)
    }

    fn laid(&self, side: u32, row: u32) -> Option<Laid> {
        if side == 0 {
            let row = self.row(row)?;
            let (text, places) = script::written(&row.text, self.view.devanagari);
            let mut looks: Vec<(Range<usize>, Style)> = markup::editorial(&text).into_iter().map(|r| (r, Style::Editorial)).collect();
            for (n, mark) in &row.marks {
                let style = if *mark == Mark::Added { Style::Added } else { Style::Varies };
                looks.extend(places.get(*n).map(|w| (w.clone(), style)));
            }
            return Some(Laid { text, looks, state: State::Here });
        }
        let cell = self.cell(side, row)?;
        let state = match cell {
            Cell::Above => State::Above,
            Cell::Unaligned => State::Unaligned,
            Cell::Nexus(_) => State::Nexus,
            _ => State::Here,
        };
        if matches!(state, State::Above | State::Unaligned) {
            return Some(Laid { text: String::new(), looks: Vec::new(), state });
        }
        let ai = self.page.versions.get(side as usize - 1)?.kind.is_ai();
        let (mut text, mut looks, mut at) = (String::new(), Vec::new(), 0);
        for Span { text: part, bold, italic, raised, .. } in spans(&markup::cell(cell, ai, self.view.wylie)) {
            let end = at + part.chars().count();
            looks.extend([(bold, Style::Bold), (italic, Style::Italic), (raised, Style::Raised)].into_iter().filter(|l| l.0).map(|l| (at..end, l.1)));
            text.push_str(&part);
            at = end;
        }
        Some(Laid { text, looks, state })
    }

    pub(crate) fn text(&self, side: u32, row: u32) -> String {
        self.laid(side, row).map(|l| l.text).unwrap_or_default()
    }

    /// Characters on the screen to those of the text in the notes, or back.
    fn carry(&self, side: u32, row: u32, chosen: &Range<usize>, back: bool) -> Option<Range<usize>> {
        if side == 0 {
            let text = &self.row(row)?.text;
            let (_, there) = script::written(text, self.view.devanagari);
            let here = markup::word_ranges(text);
            return if back { across(&here, &there, chosen) } else { across(&there, &here, chosen) };
        }
        match self.cell(side, row)? {
            Cell::Tibetan { wylie, unicode } if self.view.wylie => {
                let (own, roman) = both(wylie, unicode)?;
                if back { over(&own, &roman, chosen) } else { over(&roman, &own, chosen) }
            }
            _ => Some(chosen.clone()),
        }
    }

    /// The characters of a choice within its row, on the screen.
    pub(crate) fn chars(&self, c: &Choice) -> Range<usize> {
        let text = self.text(c.side, c.from_row);
        to_chars(&text, c.from)..to_chars(&text, c.to)
    }

    /// The spot of what was chosen, for a note.
    pub(crate) fn spot(&self, c: &Choice) -> Option<Spot> {
        let (from, to) = (c.from_row as usize, c.to_row as usize);
        if from.max(to) >= self.page.rows.len() {
            return None;
        }
        if c.whole {
            return Some(Spot::lines(from, to));
        }
        match self.carry(c.side, c.from_row, &self.chars(c), false) {
            Some(words) => notes::words(&self.page, from, self.name(c.side), words),
            None => Some(Spot::lines(from, from)),
        }
    }

    /// Where a spot is on the screen.
    pub(crate) fn stretches(&self, spot: &Spot) -> Vec<Stretch> {
        if spot.lines > 0 {
            let row = |row: usize| Stretch { row: row as u32, side: 0, start: 0, end: self.text(0, row as u32).encode_utf16().count() as u32 };
            return (spot.row..(spot.row + spot.lines).min(self.page.rows.len())).map(row).collect();
        }
        let side = if spot.side.is_empty() { Some(0) } else { self.page.versions.iter().position(|v| v.name == spot.side).map(|v| v as u32 + 1) };
        let words = side.and_then(|side| Some((side, self.carry(side, spot.row as u32, &spot.words, true)?)));
        words.map(|(side, words)| self.stretch(side, spot.row as u32, &words)).into_iter().collect()
    }

    fn stretch(&self, side: u32, row: u32, words: &Range<usize>) -> Stretch {
        let text = self.text(side, row);
        Stretch { row, side, start: to_utf16(&text, words.start), end: to_utf16(&text, words.end) }
    }

    /// These characters of a text on the screen, as a choice.
    pub(crate) fn part(&self, side: u32, row: u32, chars: &Range<usize>) -> Option<Choice> {
        let s = self.stretch(side, row, chars);
        let text: String = self.text(side, row).chars().skip(chars.start).take(chars.len()).collect();
        let own = notes::text(&self.page, row as usize, self.name(side));
        let words = self.carry(side, row, chars, false);
        let quote = words.map_or_else(|| text.clone(), |w| own.chars().skip(w.start).take(w.len()).collect());
        let place = self.row(row)?.reference.clone();
        (!text.is_empty()).then_some(Choice { side, whole: false, from_row: row, from: s.start, to_row: row, to: s.end, text, quote, place })
    }

    /// A spot as a choice, on a side if it is whole rows.
    pub(crate) fn choice(&self, spot: &Spot, side: u32) -> Option<Choice> {
        if spot.lines == 0 {
            let s = self.stretches(spot).into_iter().next()?;
            let text = self.text(s.side, s.row);
            return self.part(s.side, s.row, &(to_chars(&text, s.start)..to_chars(&text, s.end)));
        }
        let (first, last) = (spot.row as u32, (spot.row + spot.lines).min(self.page.rows.len()).checked_sub(1)? as u32);
        let all = |of: &dyn Fn(u32) -> String| (first..=last).map(of).collect::<Vec<_>>().join("\n");
        Some(Choice {
            side,
            whole: true,
            from_row: first,
            from: 0,
            to_row: last,
            to: self.text(side, last).encode_utf16().count() as u32,
            text: all(&|r| self.text(0, r)),
            quote: all(&|r| self.page.rows[r as usize].text.clone()),
            place: notes::number(&self.page, spot),
        })
    }
}

#[uniffi::export]
impl Passage {
    pub fn file(&self) -> String {
        self.page.work.file.clone()
    }

    /// Its number in the text, from 0.
    pub fn number(&self) -> u32 {
        self.page.n as u32
    }

    /// Its name: the numbers of its first and last rows.
    pub fn label(&self) -> String {
        self.page.label.clone()
    }

    pub fn title(&self) -> String {
        self.page.work.title.clone()
    }

    pub fn author(&self) -> String {
        self.page.work.author.clone()
    }

    pub fn verse(&self) -> bool {
        self.page.verse
    }

    /// The words are parsed.
    pub fn parsed(&self) -> bool {
        self.page.parsed
    }

    pub fn about(&self) -> About {
        About::from(&self.page.about)
    }

    /// What its marks and its sandhi are, if it has any of its own.
    pub fn edition_note(&self) -> String {
        match self.page.other() {
            "" => String::new(),
            triveni::store::EDITION => "Some of the sandhi here is not in the edition: AI (Gemini) added it where the edition leaves words without it, and nobody has checked it.".into(),
            other => format!("The electronic text notes the differences of {other}’s edition. What only {other} has is coloured, and words that {other} reads otherwise are underlined."),
        }
    }

    pub fn versions(&self) -> Vec<Version> {
        let version = |v: &triveni::store::Version| Version {
            name: v.name.clone(),
            lang: v.lang.clone(),
            by: v.by.clone(),
            ai: v.kind.is_ai(),
            ours: v.kind == Kind::Ours,
            filled: v.filled,
            origin: v.origin(),
        };
        self.page.versions.iter().map(version).collect()
    }

    /// The names of the versions to show at first.
    pub fn usual(&self) -> Vec<String> {
        self.page.first_choice()
    }

    pub fn lines(&self) -> Vec<Line> {
        let shown = |side: u32, row: u32| {
            let laid = self.laid(side, row).unwrap_or(Laid { text: String::new(), looks: Vec::new(), state: State::Unaligned });
            let styled = laid.looks.iter().map(|(at, style)| Styled { start: to_utf16(&laid.text, at.start), end: to_utf16(&laid.text, at.end), style: *style }).collect();
            Shown { styled, text: laid.text, state: laid.state }
        };
        let sides = self.page.versions.len() as u32;
        let line = |(i, row): (usize, &Row)| Line {
            number: margin(&self.page, i),
            reference: row.reference.clone(),
            sides: (0..=sides).map(|side| shown(side, i as u32)).collect(),
        };
        self.page.rows.iter().enumerate().map(line).collect()
    }

    /// What other editions have.
    pub fn remarks(&self) -> Vec<Remark> {
        let of = |row: usize| self.page.readings(row).into_iter().map(move |body| (row, body));
        let remark = |(row, body): (usize, String)| Remark { row: row as u32, place: self.page.rows[row].reference.clone(), body };
        (0..self.page.rows.len()).flat_map(of).map(remark).collect()
    }

    /// The row that a reference points to.
    pub fn find(&self, reference: &str) -> Option<u32> {
        self.page.find(reference).map(|row| row as u32)
    }

    /// The whole words between two letters of a row, both with, in whichever
    /// order; or from one row to another, all of these rows.
    pub fn choose(&self, side: u32, row: u32, at: u32, other_row: u32, other_at: u32) -> Option<Choice> {
        if row != other_row {
            return self.choose_rows(side, row, other_row);
        }
        let text = self.text(side, row);
        let (a, b) = (to_chars(&text, at.min(other_at)), to_chars(&text, at.max(other_at)));
        if side == 0 {
            let (_, places) = script::written(&self.row(row)?.text, self.view.devanagari);
            let hit = triveni::lookup::touched(&places, &(a..b + 1))?;
            let words = places[hit.start].start..places[hit.end - 1].end;
            return self.part(side, row, &words).filter(|c| c.text.chars().any(char::is_alphabetic));
        }
        if let Cell::Tibetan { .. } = self.cell(side, row)? {
            let all = tibetan::syllables(&text);
            return self.part(side, row, &over(&all, &all, &(a..b + 1))?);
        }
        self.choice(&notes::words(&self.page, row as usize, self.name(side), a..b + 1)?, side)
    }

    /// Whole rows.
    pub fn choose_rows(&self, side: u32, from: u32, to: u32) -> Option<Choice> {
        let last = self.page.rows.len().checked_sub(1)?;
        self.choice(&Spot::lines((from as usize).min(last), (to as usize).min(last)), side)
    }
}
