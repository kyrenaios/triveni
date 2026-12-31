//! Sanskrit from Roman letters (IAST) to Devanagari, and back.

use std::collections::HashMap;
use std::sync::LazyLock;

const VOWELS: &[(&str, char, char)] = &[
    ("ai", 'ऐ', 'ै'), ("au", 'औ', 'ौ'), ("a", 'अ', '\0'), ("ā", 'आ', 'ा'), ("i", 'इ', 'ि'), ("ī", 'ई', 'ी'),
    ("u", 'उ', 'ु'), ("ū", 'ऊ', 'ू'), ("ṛ", 'ऋ', 'ृ'), ("ṝ", 'ॠ', 'ॄ'), ("ḷ", 'ऌ', 'ॢ'), ("ḹ", 'ॡ', 'ॣ'),
    ("e", 'ए', 'े'), ("o", 'ओ', 'ो'),
];
const CONSONANTS: &[(&str, char)] = &[
    ("kh", 'ख'), ("gh", 'घ'), ("ch", 'छ'), ("jh", 'झ'), ("ṭh", 'ठ'), ("ḍh", 'ढ'), ("th", 'थ'), ("dh", 'ध'),
    ("ph", 'फ'), ("bh", 'भ'), ("k", 'क'), ("g", 'ग'), ("ṅ", 'ङ'), ("c", 'च'), ("j", 'ज'), ("ñ", 'ञ'),
    ("ṭ", 'ट'), ("ḍ", 'ड'), ("ṇ", 'ण'), ("t", 'त'), ("d", 'द'), ("n", 'न'), ("p", 'प'), ("b", 'ब'),
    ("m", 'म'), ("y", 'य'), ("r", 'र'), ("l", 'ल'), ("v", 'व'), ("ś", 'श'), ("ṣ", 'ष'), ("s", 'स'), ("h", 'ह'),
];
const VIRAMA: char = '्';

/// Words of the titles that are not Sanskrit.
const ENGLISH: &str = " a an and anonymous anthology appended bower buddhist chapter chapters citations collection commentaries commentary \
    diplomatic dramatic dutt edition english extracts fragments from in index inscription larger manual manuscript ms of on other part rup sastri \
    selected sithor sanskrit s tamil text texts the tradition translation treatises two unidentified vat vavilla verses with work ritual prè ";

/// A title in pieces, and whether each is Sanskrit and now in Devanagari.
/// English words stay, and all that is in brackets.
pub fn title(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut add = |piece: &str, sanskrit: bool| {
        let piece = if sanskrit { devanagari(piece) } else { piece.to_string() };
        match out.last_mut() {
            Some((last, same)) if *same == sanskrit => last.push_str(&piece),
            _ => out.push((piece, sanskrit)),
        }
    };
    let mut depth = 0;
    let mut word = String::new();
    for c in text.chars().chain(['\0']) {
        // The marks that are written over letters belong to the word
        if c.is_alphabetic() || ('\u{300}'..='\u{36f}').contains(&c) {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            let english = ENGLISH.contains(&format!(" {} ", word.to_lowercase()));
            add(&word, depth == 0 && !english);
            word.clear();
        }
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ => {}
        }
        if c != '\0' {
            add(c.encode_utf8(&mut [0; 4]), false);
        }
    }
    out
}

/// The authors and the genitives of their names, written by hand. Those in
/// Roman letters are to be put in Devanagari.
const AUTHORS: &str = include_str!("authors.tsv");

/// The names of authors in the genitive, in pieces as in a title. One that has
/// no Sanskrit genitive in the list stays as it is.
pub fn authors(names: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for name in names.split(", ") {
        if !out.is_empty() {
            out.push((", ".to_string(), false));
        }
        out.push(genitive(name).map_or_else(|| (name.to_string(), false), |g| (devanagari(g), true)));
    }
    out
}

fn genitive(name: &str) -> Option<&'static str> {
    static ALL: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| AUTHORS.lines().filter_map(|l| l.split_once('\t')).collect());
    ALL.get(name).copied()
}

/// The genitives of the names that have one, in Roman letters.
pub fn genitives(names: &str) -> String {
    names.split(", ").filter_map(genitive).collect::<Vec<_>>().join(" ")
}

/// `text` in Devanagari. What is no letter of Sanskrit stays; the spaces do,
/// so that words can be counted in both.
pub fn devanagari(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut rest = lower.as_str();
    let mut out = String::with_capacity(text.len() * 2);
    // After a consonant that has no vowel yet
    let mut open = false;
    while let Some(c) = rest.chars().next() {
        if let Some((roman, whole, sign)) = VOWELS.iter().find(|v| rest.starts_with(v.0)) {
            match (open, sign) {
                (true, '\0') => {}
                (true, sign) => out.push(*sign),
                (false, _) => out.push(*whole),
            }
            open = false;
            rest = &rest[roman.len()..];
            continue;
        }
        if open {
            out.push(VIRAMA);
            open = false;
        }
        if let Some((roman, letter)) = CONSONANTS.iter().find(|k| rest.starts_with(k.0)) {
            out.push(*letter);
            open = true;
            rest = &rest[roman.len()..];
            continue;
        }
        if rest.starts_with("//") || rest.starts_with("||") {
            out.push('॥');
            rest = &rest[2..];
            continue;
        }
        out.push(match c {
            'ṃ' | 'ṁ' => 'ं',
            'ḥ' => 'ः',
            '\'' | '’' => 'ऽ',
            '/' | '|' => '।',
            '0'..='9' => char::from_u32('०' as u32 + (c as u32 - '0' as u32)).unwrap_or(c),
            c => c,
        });
        rest = &rest[c.len_utf8()..];
    }
    if open {
        out.push(VIRAMA);
    }
    out
}

/// `text` with its Devanagari in Roman letters. All else stays.
pub fn from_devanagari(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // After a consonant, which has an "a" unless something says otherwise
    let mut open = false;
    for c in text.chars() {
        let sign = VOWELS.iter().find(|v| v.2 == c && c != '\0');
        if std::mem::take(&mut open) && sign.is_none() && c != VIRAMA {
            out.push('a');
        }
        if let Some((roman, _)) = CONSONANTS.iter().find(|k| k.1 == c) {
            out.push_str(roman);
            open = true;
        } else if let Some((roman, ..)) = sign.or_else(|| VOWELS.iter().find(|v| v.1 == c)) {
            out.push_str(roman);
        } else {
            match c {
                VIRAMA => {}
                'ं' | 'ँ' => out.push('ṃ'),
                'ः' => out.push('ḥ'),
                'ऽ' => out.push('\''),
                '।' => out.push('/'),
                '॥' => out.push_str("//"),
                '०'..='९' => out.push((b'0' + (c as u32 - '०' as u32) as u8) as char),
                c => out.push(c),
            }
        }
    }
    if open {
        out.push('a');
    }
    out
}

/// What is being typed, in Roman letters: a word that ends in a consonant of
/// Devanagari may go on with any vowel, so it has no "a" there.
pub fn unfinished(text: &str) -> String {
    let word = |w: &str| {
        let mut roman = from_devanagari(w);
        if w.ends_with(|c| CONSONANTS.iter().any(|k| k.1 == c)) {
            roman.pop();
        }
        roman
    };
    text.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

/// Sanskrit in Roman letters as it is printed: bars for slashes. (Dandas are
/// in no Roman typeface, and those of another would push the lines apart.)
pub fn roman(text: &str) -> String {
    text.replace('/', "|")
}

/// `text` with its dandas and verse numbers bound to the word before them, so
/// that no line starts with them.
pub fn bound(text: &str) -> String {
    let mark = |word: &str| !word.is_empty() && word.chars().count() < 9 && word.chars().all(|c| "।॥/|.,".contains(c) || c.is_numeric());
    let mut out = String::with_capacity(text.len() + 8);
    for (i, word) in text.split(' ').enumerate() {
        if i > 0 {
            out.push(if mark(word) { '\u{a0}' } else { ' ' });
        }
        out.push_str(word);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dandas_stay_with_their_word() {
        assert_eq!(bound("धर्मः । । एवं ॥ १२ ॥ + + +"), "धर्मः\u{a0}।\u{a0}। एवं\u{a0}॥\u{a0}१२\u{a0}॥ + + +");
        assert_eq!(bound("tathā | evam"), "tathā\u{a0}| evam");
    }

    #[test]
    fn authors_are_in_the_genitive() {
        let shown = |t: &str| authors(t).into_iter().map(|(p, _)| p).collect::<String>();
        assert_eq!(shown("Kālidāsa"), "कालिदासस्य");
        assert_eq!(shown("Bhartṛhari, Daṇḍin"), "भर्तृहरेः, दण्डिनः");
        assert_eq!(shown("D. T. Tātācārya"), "डि. टि. ताताचार्यस्य");
        assert_eq!(shown("Patrick Olivelle"), "Patrick Olivelle");
        // Nothing of the list is left in Roman letters
        for line in AUTHORS.lines() {
            let (name, genitive) = line.split_once('\t').unwrap();
            assert!(!devanagari(genitive).chars().any(|c| c.is_alphabetic() && c < '\u{900}'), "{name}");
        }
    }

    #[test]
    fn a_title_keeps_its_english() {
        let shown = |t: &str| title(t).into_iter().map(|(p, _)| p).collect::<String>();
        assert_eq!(shown("Vinayasūtra"), "विनयसूत्र");
        assert_eq!(shown("Daśarūpaka with Avaloka (chapters 1–2: Rasa)"), "दशरूपक with अवलोक (chapters 1–2: Rasa)");
        assert_eq!(title("Buddhacarita (canto 15)")[1], (" (canto 15)".to_string(), false));
    }

    #[test]
    fn devanagari_becomes_roman_again() {
        for text in ["evaṃ mayā śrutam // 12 //", "vāgarthāviva", "so 'pi kaiḥ aiśvarya", "kṛṣṇa ṛṣi kḷpta pūjā jñāna aṣṭādaśa"] {
            assert_eq!(from_devanagari(&devanagari(text)), text);
        }
        assert_eq!(from_devanagari("Diamond सूत्र"), "Diamond sūtra");
        assert_eq!(unfinished("काल"), "kāl");
        assert_eq!(unfinished("कालि मेघ"), "kāli megh");
    }

    #[test]
    fn words_become_devanagari() {
        assert_eq!(devanagari("evaṃ mayā śrutam /"), "एवं मया श्रुतम् ।");
        assert_eq!(devanagari("dharmakṣetre kurukṣetre"), "धर्मक्षेत्रे कुरुक्षेत्रे");
        assert_eq!(devanagari("Vajracchedikā // 12 //"), "वज्रच्छेदिका ॥ १२ ॥");
        assert_eq!(devanagari("so 'pi kaiḥ aiśvarya"), "सो ऽपि कैः ऐश्वर्य");
        assert_eq!(devanagari("vāgarthāviva"), "वागर्थाविव");
    }

    #[test]
    fn the_words_can_still_be_counted() {
        let text = "tat kasya hetoḥ? // 3 //";
        assert_eq!(devanagari(text).split_whitespace().count(), text.split_whitespace().count());
        assert_eq!(roman("iti // 3 //"), "iti || 3 ||");
        assert_eq!(roman(text).split_whitespace().count(), text.split_whitespace().count());
    }
}
