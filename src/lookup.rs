//! From what is touched in a text to the words to look up.

use crate::store::{Page, Word};
use crate::tibetan::Syllable;
use std::ops::Range;

/// The words at these places that `chosen` touches, by their numbers.
pub fn touched(words: &[Range<usize>], chosen: &Range<usize>) -> Option<Range<usize>> {
    let meets = |w: &Range<usize>| w.start < chosen.end && chosen.start < w.end;
    // A letter that two words share does not choose both of them
    let own = |i: usize| {
        let before = if i > 0 { words[i - 1].end } else { 0 };
        let after = words.get(i + 1).map_or(usize::MAX, |w| w.start);
        words[i].start.max(before)..words[i].end.min(after)
    };
    let all: Vec<usize> = (0..words.len()).filter(|&i| meets(&words[i])).collect();
    let mut hit = all.iter().filter(|&&i| own(i).is_empty() || meets(&own(i))).peekable();
    let hit: Vec<usize> = if hit.peek().is_some() { hit.copied().collect() } else { all };
    Some(*hit.first()?..hit.last()? + 1)
}

/// From characters of one form of a text to those of another that has the
/// same words, by the places of the words.
pub fn across(from: &[Range<usize>], to: &[Range<usize>], chosen: &Range<usize>) -> Option<Range<usize>> {
    let words = touched(from, chosen)?;
    Some(to.get(words.start)?.start..to.get(words.end - 1)?.end)
}

/// What is looked up: the word as it is written, and the words in it.
#[derive(Default, Clone)]
pub struct Asked {
    pub written: String,
    pub words: Vec<Word>,
    pub parsed: bool,
    /// What another edition has here.
    pub readings: Vec<String>,
}

/// The words of these numbers in the row, which may be written together, and
/// those that the analysis has for them.
pub fn words_at(page: &Page, row: usize, numbers: Range<usize>) -> Option<Asked> {
    let at = row;
    let row = &page.rows[row];
    let written: Vec<&str> = row.text.split_whitespace().collect();
    let forms: Vec<&str> = row.words.iter().map(|w| w.form.as_str()).collect();
    let word = written.get(numbers.clone())?.join(" ");
    let word = word.trim_matches(|c: char| !c.is_alphabetic() && c != '\'');
    if !word.contains(char::is_alphabetic) {
        return None;
    }
    let words: Vec<Word> = crate::align::align(&written, &forms).into_iter().skip(numbers.start).take(numbers.len()).flat_map(|r| row.words[r].to_vec()).collect();
    let marked = row.marks.iter().any(|m| numbers.contains(&m.0));
    let readings = page.readings(at).into_iter().filter(|r| marked && (word.split(' ').any(|w| r.contains(w)) || r.starts_with("Only"))).collect();
    Some(Asked { written: word.into(), parsed: !words.is_empty(), words, readings })
}

/// Another way to cut a word: after a long a, "not" may hide.
pub fn negated(before: &Word, word: &Word) -> Option<String> {
    // "Great" is nearly always that
    if before.form == "mahā-" {
        return None;
    }
    let (last, first) = (before.form.trim_end_matches('-').chars().last()?, word.form.chars().next()?);
    let vowel = "aāiīuūṛeo".contains(first);
    match last {
        'ā' if !vowel => Some(format!("a-{}", word.form)),
        'n' if vowel => Some(format!("an-{}", word.form)),
        _ => None,
    }
}

/// The syllables that what is selected touches; none if it is more than a word
/// can be, which is to copy.
pub fn chosen_syllables(text: &[Syllable], chosen: Range<usize>) -> Option<Range<usize>> {
    let hit: Vec<usize> = (0..text.len()).filter(|&i| text[i].at.start < chosen.end && chosen.start < text[i].at.end).collect();
    let all = *hit.first()?..hit.last()? + 1;
    (all.len() <= 8 && !text[all.start + 1..all.end].iter().any(|s| s.apart)).then_some(all)
}

/// The number shown in the margin: of verses, the last part of it but for the
/// first row.
pub fn margin(page: &Page, index: usize) -> String {
    let whole = &page.rows[index].reference;
    if page.verse && index > 0 { whole.rsplit('.').next().unwrap_or(whole).into() } else { whole.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{markup, script, tibetan};

    fn a(form: &str) -> Word {
        Word { form: form.into(), lemma: form.into(), tag: String::new(), checked: false }
    }

    #[test]
    fn a_hidden_negation_is_pointed_out() {
        assert_eq!(negated(&a("vāsanā-"), &a("prahīṇā")).as_deref(), Some("a-prahīṇā"));
        assert_eq!(negated(&a("vaṃśān"), &a("upacchetṛbhiḥ")).as_deref(), Some("an-upacchetṛbhiḥ"));
        assert_eq!(negated(&a("sarva-"), &a("buddha")), None);
        assert_eq!(negated(&a("mahā-"), &a("nagaryām")), None);
        assert_eq!(negated(&a("vāsanā-"), &a("arthaḥ")), None);
    }

    #[test]
    fn a_long_selection_of_tibetan_is_to_copy() {
        let text = tibetan::syllables("byang chub sems dpa'/ de skad ces bdag gis thos pa dus gcig na");
        assert_eq!(chosen_syllables(&text, 7..8), Some(1..2));
        assert_eq!(chosen_syllables(&text, 0..12), Some(0..3));
        assert_eq!(chosen_syllables(&text, 12..25), None);
        assert_eq!(chosen_syllables(&text, 22..62), None);
        assert_eq!(chosen_syllables(&text, 5..6), None);
    }

    #[test]
    fn a_choice_goes_from_one_script_to_the_other() {
        let text = "sarvair arhadbhir eva // 3 //";
        let (shown, there) = script::written(text, true);
        let here = markup::word_ranges(text);
        let at = shown.chars().position(|c| c == 'ह').unwrap();
        assert_eq!(across(&there, &here, &(at..at + 1)), Some(8..17));
        let back = across(&here, &there, &(8..17)).unwrap();
        assert_eq!(shown.chars().skip(back.start).take(back.len()).collect::<String>(), "रर्हद्भिरे");
        // Up to the letter that both have, and that letter alone
        assert_eq!(touched(&there, &(0..there[0].end)), Some(0..1));
        assert_eq!(touched(&there, &(there[1].start..there[0].end)), Some(0..2));
    }
}
