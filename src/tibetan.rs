//! Tibetan words: which they are in a text that divides only its syllables,
//! and their entries in the dictionaries. Their databases are made by
//! tools/tibetan.py.

use crate::dictionary::Entry;
use flate2::read::ZlibDecoder;
use rusqlite::{Connection, OpenFlags};
use std::io::Read;
use std::ops::Range;
use std::path::Path;

/// The most syllables of a word.
const LONGEST: usize = 8;

/// A dictionary, in a file of its own.
#[derive(Debug, PartialEq, Eq)]
pub struct Source {
    pub file: &'static str,
    /// Its name and its terms, in Pango markup.
    pub credit: &'static str,
    /// It is mostly of names, and many are of no more than a syllable or look
    /// like a particle and the word after it.
    names: bool,
}

/// In the order in which a word's entries are shown.
pub const SOURCES: [Source; 3] = [
    Source {
        file: "hopkins.sqlite",
        credit: "<b>Hopkins</b> · <a href=\"https://glossaries.dila.edu.tw/glossaries/JHK?locale=en\">DILA</a>, \
                 <a href=\"https://creativecommons.org/licenses/by-sa/3.0/\">CC BY-SA 3.0</a>",
        names: false,
    },
    Source {
        file: "84000.sqlite",
        credit: "<b>84000</b> · <a href=\"https://84000.co/\">84000.co</a>, February 2024, \
                 <a href=\"https://creativecommons.org/licenses/by/4.0/\">CC BY 4.0</a>",
        names: true,
    },
    Source {
        file: "mahavyutpatti.sqlite",
        credit: "<b>Mahāvyutpatti</b> · <a href=\"https://glossaries.dila.edu.tw/glossaries/MVP?locale=en\">DILA</a>, public domain",
        names: false,
    },
];

/// What hardly begins a word inside a phrase.
const PARTICLES: [&str; 13] = ["ni", "pa", "po", "ba", "bo", "la", "kyi", "gyi", "gi", "kyis", "gyis", "gis", "dang"];

/// A syllable of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Syllable {
    /// Its characters in the text.
    pub at: Range<usize>,
    pub text: String,
    /// A stroke or another mark is between it and the one before.
    pub apart: bool,
}

/// The syllables of a text, in Tibetan letters or in Wylie's.
pub fn syllables(text: &str) -> Vec<Syllable> {
    let letter = |c: char| matches!(c, '\u{f00}' | '\u{f40}'..='\u{f84}' | '\u{f90}'..='\u{fbc}') || c.is_ascii_alphabetic() || "'’+.~-^".contains(c);
    let mut out: Vec<Syllable> = Vec::new();
    let mut apart = true;
    let mut inside = false;
    for (i, c) in text.chars().enumerate() {
        if letter(c) {
            if !inside {
                out.push(Syllable { at: i..i, text: String::new(), apart });
                (inside, apart) = (true, false);
            }
            if let Some(last) = out.last_mut() {
                last.text.push(c);
                last.at.end = i + 1;
            }
        } else {
            inside = false;
            apart |= !matches!(c, ' ' | '\u{f0b}' | '\u{f0c}');
        }
    }
    // Marks alone are none
    out.retain(|s| s.text.chars().any(char::is_alphabetic));
    out
}

/// A word as the dictionary has it: the same as `fold` in tools/tibetan.py.
pub fn fold(word: &str) -> String {
    let word: String = word
        .chars()
        .filter(|c| *c != '+')
        .map(|c| match c {
            '’' | '‘' | 'ʼ' | '`' => '\'',
            '/' | '|' | '_' => ' ',
            c => c,
        })
        .collect();
    word.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A syllable, then without what grammar may have added to it: pa'i and pas
/// are pa, dga'i is dga'.
fn plain(syllable: &str) -> Vec<String> {
    let mut out = vec![syllable.to_string()];
    let mut add = |stem: &str| {
        if stem.contains(['a', 'i', 'u', 'e', 'o']) {
            out.extend([stem.to_string(), format!("{stem}'")]);
        }
    };
    for end in ["'i", "'o", "'ang", "'am"] {
        if let Some(stem) = syllable.strip_suffix(end) {
            add(stem);
        }
    }
    if let Some(stem) = syllable.strip_suffix(['s', 'r']).filter(|s| s.ends_with(['a', 'i', 'u', 'e', 'o'])) {
        add(stem);
    }
    out
}

/// What follows a word, though a dictionary may have the two together.
const AFTER: [&str; 9] = ["la", "na", "las", "nas", "du", "tu", "su", "dang", "ni"];

/// A word found in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Its syllables, by their numbers.
    pub at: Range<usize>,
    /// As the dictionaries have it.
    pub key: String,
}

pub struct Tibetan {
    books: Vec<(&'static Source, Connection)>,
}

impl Tibetan {
    /// Those that are in this folder; none if none is.
    pub fn open(folder: &Path) -> Option<Tibetan> {
        let open = |source: &'static Source| {
            let db = Connection::open_with_flags(folder.join(source.file), OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
            db.query_row("SELECT id FROM entries LIMIT 1", [], |_| Ok(())).ok()?;
            Some((source, db))
        };
        let books: Vec<_> = SOURCES.iter().filter_map(open).collect();
        (!books.is_empty()).then_some(Tibetan { books })
    }

    /// Whether a dictionary has it; with `names`, those of names count too.
    fn has(&self, key: &str, names: bool) -> rusqlite::Result<bool> {
        for (_, db) in self.books.iter().filter(|(source, _)| names || !source.names) {
            if db.prepare_cached("SELECT 1 FROM entries WHERE key = ?1")?.exists([key])? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The entry for just these syllables.
    fn word(&self, text: &[Syllable], at: Range<usize>, names: bool) -> rusqlite::Result<Option<Match>> {
        let Some((last, before)) = text[at.clone()].split_last() else { return Ok(None) };
        let before: String = before.iter().map(|s| format!("{} ", s.text)).collect();
        let mut tries: Vec<String> = plain(&fold(&last.text)).iter().map(|end| fold(&format!("{before}{end}"))).collect();
        if at.len() == 1 {
            // A word may lose its second syllable in a compound: lag for lag pa
            tries.extend(["pa", "ba", "po", "ma"].map(|end| fold(&format!("{} {end}", last.text))));
        }
        // A syllable alone is sooner a common word, even one cut short, than a
        // name: lag is a hand, and not the star
        let rounds: &[bool] = match (names, at.len()) {
            (true, 1) => &[false, true],
            (true, _) => &[true],
            (false, _) => &[false],
        };
        for &names in rounds {
            for key in &tries {
                if self.has(key, names)? {
                    return Ok(Some(Match { at, key: key.clone() }));
                }
            }
        }
        Ok(None)
    }

    /// The words that the syllables `chosen` are in: first the one they are of
    /// if the phrase is cut into the longest words from its start, then the
    /// others, the longest first.
    pub fn words(&self, text: &[Syllable], chosen: Range<usize>) -> rusqlite::Result<Vec<Match>> {
        if chosen.is_empty() || chosen.end > text.len() {
            return Ok(Vec::new());
        }
        let start = (0..=chosen.start).rev().find(|&i| text[i].apart).unwrap_or(0);
        let end = (chosen.start + 1..text.len()).find(|&i| text[i].apart).unwrap_or(text.len());
        let chosen = chosen.start..chosen.end.min(end);
        let covers = |at: &Range<usize>| at.start <= chosen.start && chosen.end <= at.end;
        let mut out: Vec<Match> = Vec::new();
        let mut from = start;
        while from <= chosen.start {
            let mut found = None;
            // Not Nimi in "ni mi": such a name only follows, as one it may be
            let names = from == start || !PARTICLES.contains(&text[from].text.as_str());
            for to in (from + 1..=end.min(from + LONGEST)).rev() {
                found = self.word(text, from..to, names)?;
                if found.is_some() {
                    // "All" and not "to all"; but "then" is a word of its own
                    if to - from > 2 && AFTER.contains(&text[to - 1].text.as_str()) {
                        found = self.word(text, from..to - 1, names)?.or(found);
                    }
                    break;
                }
            }
            from = found.as_ref().map_or(from + 1, |m| m.at.end);
            out.extend(found.filter(|m| covers(&m.at)));
        }
        // What is chosen of several syllables may be a word itself
        if chosen.len() > 1 {
            if let Some(exact) = self.word(text, chosen.clone(), true)?.filter(|m| !out.contains(m)) {
                out.insert(0, exact);
            }
        }
        for size in (chosen.len()..=LONGEST.min(end - start)).rev() {
            for from in (start.max((chosen.start + 1).saturating_sub(size))..=chosen.start).filter(|f| f + size <= end) {
                if covers(&(from..from + size)) {
                    out.extend(self.word(text, from..from + size, true)?.filter(|m| !out.contains(m)));
                }
            }
        }
        // Of two words, then: a click on the edge of a syllable selects both
        if out.is_empty() && chosen.len() > 1 {
            for one in chosen {
                for word in self.words(text, one..one + 1)? {
                    if !out.contains(&word) {
                        out.push(word);
                    }
                }
            }
            out.sort_by_key(|m| std::cmp::Reverse(m.at.len()));
        }
        Ok(out)
    }

    /// How these syllables are said, after THL. A long term is written as the
    /// words of up to three syllables that it is made of: the fewest, and of
    /// those the most even.
    pub fn phonetics(&self, text: &[Syllable], at: Range<usize>) -> rusqlite::Result<String> {
        let wylie = |at: Range<usize>| text[at].iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
        if at.len() <= 3 {
            return Ok(crate::thl::convert(&wylie(at)));
        }
        // For each end: how many words, the sum of their squares, and where the last begins
        let mut best: Vec<(usize, usize, usize)> = vec![(0, 0, at.start)];
        for to in at.start + 1..=at.end {
            let mut least = (usize::MAX, 0, 0);
            for from in (at.start.max(to.saturating_sub(3))..to).rev() {
                if to - from == 1 || self.word(text, from..to, false)?.is_some() {
                    let (words, squares, _) = best[from - at.start];
                    least = least.min((words + 1, squares + (to - from).pow(2), from));
                }
            }
            best.push(least);
        }
        let (mut words, mut to) = (Vec::new(), at.end);
        while to > at.start {
            let from = best[to - at.start].2;
            words.push(wylie(from..to));
            to = from;
        }
        words.reverse();
        Ok(crate::thl::convert(&words.join("|")))
    }

    /// The entries of a word in each dictionary that has it.
    pub fn entries(&self, key: &str) -> rusqlite::Result<Vec<(&'static Source, Vec<Entry>)>> {
        let mut out = Vec::new();
        for (source, db) in &self.books {
            let entries: Vec<Entry> = db
                .prepare_cached("SELECT head, senses FROM entries WHERE key = ?1 ORDER BY id")?
                .query_map([key], |r| {
                    let mut senses = String::new();
                    let _ = ZlibDecoder::new(&r.get::<_, Vec<u8>>(1)?[..]).read_to_string(&mut senses);
                    Ok(Entry { head: r.get(0)?, senses: senses.lines().map(String::from).collect() })
                })?
                .collect::<Result<_, _>>()?;
            if !entries.is_empty() {
                out.push((*source, entries));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small(words: &[&str]) -> Tibetan {
        Tibetan { books: vec![(&SOURCES[0], book(words))] }
    }

    fn book(words: &[&str]) -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute("CREATE TABLE entries(id INTEGER PRIMARY KEY, key TEXT, head TEXT, senses BLOB)", []).unwrap();
        for word in words {
            db.execute("INSERT INTO entries(key, head, senses) VALUES (?1, ?1, x'')", [word]).unwrap();
        }
        db
    }

    fn found(d: &Tibetan, text: &str, chosen: Range<usize>) -> Vec<String> {
        d.words(&syllables(text), chosen).unwrap().into_iter().map(|m| m.key).collect()
    }

    #[test]
    fn both_scripts_have_the_same_syllables() {
        let wylie = syllables("bod skad du/ 'phags pa'i mdo/ /");
        let own = syllables("བོད་སྐད་དུ། འཕགས་པའི་མདོ། །");
        assert_eq!(wylie.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["bod", "skad", "du", "'phags", "pa'i", "mdo"]);
        assert_eq!(wylie.iter().map(|s| s.apart).collect::<Vec<_>>(), [true, false, false, true, false, false]);
        assert_eq!(own.iter().map(|s| s.apart).collect::<Vec<_>>(), wylie.iter().map(|s| s.apart).collect::<Vec<_>>());
        assert_eq!(own[1].at, 4..7);
        assert_eq!(syllables("lci ba 17yang / - ' /").len(), 3);
    }

    #[test]
    fn the_longest_word_is_first_and_the_shorter_ones_follow() {
        let d = small(&["byang chub", "byang chub sems dpa'", "sems dpa'", "sems", "dpa' ba"]);
        assert_eq!(found(&d, "byang chub sems dpa'i", 2..3), ["byang chub sems dpa'", "sems dpa'", "sems"]);
        assert_eq!(found(&d, "byang chub sems dpa'i", 0..2), ["byang chub", "byang chub sems dpa'"]);
        // Not over a stroke
        assert_eq!(found(&d, "byang chub/ sems dpa'", 2..3), ["sems dpa'", "sems"]);
    }

    #[test]
    fn a_phrase_is_cut_from_its_start() {
        // Not "pa dang", though it is as long as "thos pa"
        let d = small(&["thos pa", "pa dang", "dang"]);
        assert_eq!(found(&d, "thos pa dang", 1..2), ["thos pa", "pa dang"]);
        assert_eq!(found(&d, "thos pa dang", 2..3), ["dang", "pa dang"]);
    }

    #[test]
    fn endings_are_taken_off() {
        let d = small(&["dga'", "chen po", "lag pa", "padma", "rta", "las"]);
        for (text, key) in [("dga'i", "dga'"), ("chen po'i", "chen po"), ("chen por", "chen po"), ("lag", "lag pa"), ("pad+ma", "padma"), ("rtas", "rta"), ("las", "las"), ("rta’ang", "rta")] {
            assert_eq!(found(&d, text, 0..1).first().map(String::as_str), Some(key), "{text}");
        }
        assert!(found(&d, "hUM", 0..1).is_empty());
        assert!(found(&d, "", 0..1).is_empty());
    }

    #[test]
    fn names_do_not_take_the_place_of_common_words() {
        let d = Tibetan { books: vec![(&SOURCES[0], book(&["lag pa", "mi", "gzugs", "mi rtag pa"])), (&SOURCES[1], book(&["lag", "ni mi", "po", "kun dga' bo", "mi", "rtse"]))] };
        assert_eq!(found(&d, "lag", 0..1), ["lag pa"]);
        assert_eq!(found(&d, "rtse", 0..1), ["rtse"]);
        assert_eq!(found(&d, "gzugs ni mi rtag pa", 2..3), ["mi rtag pa", "ni mi", "mi"]);
        // But where the phrase begins with it
        assert_eq!(found(&d, "ni mi", 0..1), ["ni mi"]);
        assert_eq!(found(&d, "tshe dang ldan pa kun dga' bo", 5..6), ["kun dga' bo"]);
        let from: Vec<_> = d.entries("mi").unwrap().iter().map(|(s, e)| (s.file, e.len())).collect();
        assert_eq!(from, [("hopkins.sqlite", 1), ("84000.sqlite", 1)]);
    }

    #[test]
    fn a_click_between_two_words_finds_both() {
        // A double click on the edge of a syllable selects the one beside it too
        let d = small(&["thams cad", "la", "phyag 'tshal", "phyag"]);
        assert_eq!(found(&d, "thams cad la phyag 'tshal lo", 2..4), ["phyag 'tshal", "la", "phyag"]);
    }

    #[test]
    fn a_long_term_is_said_in_words() {
        let d = small(&["byang chub", "byang chub sems", "sems dpa'", "pha rol", "pha rol tu", "phyin pa", "chen po"]);
        for (wylie, thl) in [("byang chub sems dpa'", "jangchup sempa"), ("pha rol tu phyin pa", "paröltu chinpa"), ("byang chub sems dpa' chen po'i", "jangchup sempa chenpö"), ("bcom ldan 'das", "chomdendé")] {
            let text = syllables(wylie);
            assert_eq!(d.phonetics(&text, 0..text.len()).unwrap(), thl);
        }
    }

    #[test]
    fn a_word_is_sooner_without_the_particle_after_it() {
        let d = small(&["thams cad", "thams cad la", "de nas", "de", "nas"]);
        assert_eq!(found(&d, "thams cad la", 1..2), ["thams cad", "thams cad la"]);
        assert_eq!(found(&d, "thams cad la", 2..3), ["thams cad la"]);
        assert_eq!(found(&d, "de nas", 0..1), ["de nas", "de"]);
    }

    /// Needs the library and the dictionaries of this computer.
    #[test]
    #[ignore]
    fn nearly_all_of_a_sutra_is_found() {
        use crate::store::{Cell, Store, default_path};
        let d = Tibetan::open(&crate::store::data_dir()).unwrap();
        let store = Store::open(&default_path()).unwrap();
        let page = store.page("SA_K06_bsu051_u", 0).unwrap().unwrap();
        let (mut all, mut hit) = (0, 0);
        for cell in page.cells.iter().flatten() {
            let Cell::Tibetan { wylie, unicode } = cell else { continue };
            let text = syllables(wylie);
            assert_eq!(text.len(), syllables(unicode).len(), "{wylie}");
            for i in 0..text.len() {
                all += 1;
                hit += !d.words(&text, i..i + 1).unwrap().is_empty() as usize;
            }
        }
        println!("{hit} of {all}");
        assert!(all > 1000 && hit * 100 > all * 97, "{hit} of {all}");
    }
}
