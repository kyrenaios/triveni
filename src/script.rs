//! Sanskrit from Roman letters (IAST) to Devanagari, and back.

use std::collections::HashMap;
use std::sync::LazyLock;

use std::ops::Range;

use crate::markup::word_ranges;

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

/// What stands in the brackets of titles, in English and in Sanskrit, written
/// by hand: # is a number, and ~ joins to the word before.
const BRACKETS: &str = include_str!("brackets.tsv");

/// What stands in brackets after a title, in Devanagari: "chapters 1–2" as
/// अध्यायाः १–२. None if there is English in it that the list does not have.
fn bracket(text: &str) -> Option<String> {
    static ALL: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| BRACKETS.lines().filter_map(|l| l.split_once('\t')).collect());
    let number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || ".,–-abcd".contains(c));
    let longest = ALL.keys().map(|k| k.split(' ').count()).max().unwrap_or(1);
    // Words, and the marks after them
    let words: Vec<(&str, &str)> = text.split_whitespace().map(|w| w.split_at(w.trim_end_matches([',', ';', ':']).len())).collect();
    let mut out = String::new();
    let mut at = 0;
    let mut joins = false;
    // The books of the epics have names of their own
    let book = if text.contains("parvan") || text.contains("Harivaṃśa") { "parva #" } else if text.contains("kāṇḍa") { "kāṇḍam #" } else { "granthaḥ #" };
    while at < words.len() {
        let phrase = (1..=longest.min(words.len() - at)).rev().find_map(|n| {
            let these = &words[at..at + n];
            // No mark but at the end
            these[..n - 1].iter().all(|w| w.1.is_empty()).then_some(())?;
            let key = these.iter().map(|w| if number(w.0) { "#" } else { w.0 }).collect::<Vec<_>>().join(" ").to_lowercase();
            let found = if key == "book #" { book } else { ALL.get(key.as_str())? };
            let mut found = found.to_string();
            for w in these.iter().filter(|w| number(w.0)) {
                found = found.replacen('#', w.0, 1);
            }
            Some((n, found))
        });
        let word = words[at].0;
        let (n, found, name) = match phrase {
            Some((n, found)) => (n, found, false),
            // A name; a word that has no marks on its letters may be English
            None if number(word) || !word.is_ascii() => (1, word.to_string(), !number(word)),
            None => return None,
        };
        let (found, join) = found.strip_prefix('~').map_or((found.as_str(), false), |f| (f, true));
        if !out.is_empty() && !(join && joins) {
            out.push(' ');
        }
        // The letters of quarters: 12ab
        let letters = |w: &str| if number(w) { w.replace('a', "ka").replace('b', "kha").replace('c', "ga").replace('d', "gha") } else { w.into() };
        out.push_str(&found.split(' ').map(letters).collect::<Vec<_>>().join(" "));
        let mark = words[at + n - 1].1;
        out.push_str(mark);
        joins = name && mark.is_empty();
        at += n;
    }
    Some(devanagari(&out))
}

/// Titles with English in them, and the same in Sanskrit, by Gemini:
/// tools/titles.py.
const TITLES: &str = include_str!("titles.tsv");

/// A title in pieces, and whether each is Sanskrit and now in Devanagari.
/// English words stay, and what is in brackets if the list lacks some of it.
pub fn title(text: &str) -> Vec<(String, bool)> {
    static WHOLE: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| TITLES.lines().filter_map(|l| l.split_once('\t')).collect());
    if let Some(sanskrit) = WHOLE.get(text) {
        return vec![(joined(sanskrit), true)];
    }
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
    let mut skip = 0;
    for (at, c) in text.char_indices().chain([(text.len(), '\0')]) {
        if at < skip {
            continue;
        }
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
        if let Some((inside, _)) = text[at..].strip_prefix('(').and_then(|t| t.split_once(')'))
            && let Some(sanskrit) = bracket(inside)
        {
            add("(", false);
            // It is in Devanagari already, which stays
            add(&sanskrit, true);
            add(")", false);
            skip = at + inside.len() + 2;
            continue;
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

/// A Sanskrit title in Devanagari, with its numbers in the digits of that
/// script. The members of its compounds are written together, but names stay
/// apart, and so do letters that sandhi would change.
fn joined(title: &str) -> String {
    let letters: Vec<char> = title.chars().collect();
    let vowel = |c: char| "aāiīuūṛṝeo".contains(c);
    let together = |i: usize| {
        let (Some(&before), Some(&after)) = (i.checked_sub(1).and_then(|i| letters.get(i)), letters.get(i + 1)) else { return false };
        vowel(before) && after.is_lowercase() && !vowel(after)
    };
    let kept: String = letters.iter().enumerate().filter(|&(i, &c)| c != '-' || !together(i)).map(|(_, &c)| c).collect();
    devanagari(&kept).chars().map(|c| c.to_digit(10).and_then(|d| char::from_u32('०' as u32 + d)).unwrap_or(c)).collect()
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
        // The commands of a typesetter are no Sanskrit
        if c == '\\' {
            if std::mem::take(&mut open) {
                out.push(VIRAMA);
            }
            let end = rest[1..].find(|c: char| !c.is_ascii_alphabetic()).map_or(rest.len(), |n| n + 1);
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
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

/// `text` without the hyphens between the members of its compounds, but where
/// two vowels would meet.
fn compounds(text: &str) -> String {
    let vowel = |c: char| "aāiīuūṛṝḷeo".contains(c);
    let chars: Vec<char> = text.chars().collect();
    let stays = |i: usize| match (i.checked_sub(1).map(|b| chars[b]), chars.get(i + 1)) {
        (Some(a), Some(&b)) => !a.is_alphabetic() || !b.is_alphabetic() || (vowel(a) && vowel(b)),
        _ => true,
    };
    chars.iter().enumerate().filter(|&(i, &c)| c != '-' || stays(i)).map(|(_, c)| c).collect()
}

/// The Sanskrit of a row as it is shown, and where each word of `text` is in
/// it, in characters.
///
/// Roman letters keep words apart that Devanagari writes together: "sarvair
/// arhadbhiḥ" is सर्वैरर्हद्भिः. The spaces of `text` record the words, and two
/// of them may share a letter here.
pub fn written(text: &str, in_devanagari: bool) -> (String, Vec<Range<usize>>) {
    let shown = bound(&if in_devanagari { devanagari(&compounds(text)) } else { roman(text) });
    let words = word_ranges(&shown);
    if !in_devanagari {
        return (shown, words);
    }
    let shown: Vec<char> = shown.chars().collect();
    let letter = |c: char| VOWELS.iter().any(|v| v.1 == c) || CONSONANTS.iter().any(|k| k.1 == c);
    let mut out: Vec<char> = Vec::with_capacity(shown.len());
    let mut places: Vec<Range<usize>> = Vec::with_capacity(words.len());
    let mut before = 0;
    for word in words {
        let (gap, first) = (&shown[before..word.start], shown[word.start]);
        before = word.end;
        let joined = gap == [' '] && out.last() == Some(&VIRAMA) && letter(first);
        if !joined {
            out.extend(gap);
        }
        let mut start = out.len();
        let mut rest = &shown[word];
        if let Some(vowel) = VOWELS.iter().find(|v| joined && v.1 == first) {
            // The consonant takes the vowel, and is of both words
            out.pop();
            start = out.len() - 1;
            if vowel.2 != '\0' {
                out.push(vowel.2);
            }
            if let Some(last) = places.last_mut() {
                last.end = out.len();
            }
            rest = &rest[1..];
        }
        out.extend(rest);
        places.push(start..out.len());
    }
    out.extend(&shown[before..]);
    (out.into_iter().collect(), places)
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
    fn devanagari_joins_what_roman_keeps_apart() {
        let see = |text: &str| {
            let (shown, places) = written(text, true);
            assert_eq!(places.len(), text.split_whitespace().count());
            let words: Vec<String> = places.iter().map(|p| shown.chars().skip(p.start).take(p.len()).collect()).collect();
            (shown, words.join(" "))
        };
        assert_eq!(see("sarvair arhadbhiḥ kṣīṇa"), ("सर्वैरर्हद्भिः क्षीण".into(), "सर्वैर रर्हद्भिः क्षीण".into()));
        assert_eq!(see("evam eva tat sarvam"), ("एवमेव तत्सर्वम्".into(), "एवमे मेव तत् सर्वम्".into()));
        assert_eq!(see("svānubhūty-eka-mānāya dik-kāla").0, "स्वानुभूत्येकमानाय दिक्काल");
        assert_eq!(compounds("mahā-asura - a"), "mahā-asura - a");
        // One vowel between two consonants; the ends of lines and sentences
        assert_eq!(see("tad u ha").0, "तदु ह");
        assert_eq!(see("āsīt / tat\nevam // 3 //").0, "आसीत्\u{a0}। तत्\nएवम्\u{a0}॥\u{a0}३\u{a0}॥");
        assert_eq!(written("tat sarvam", false), ("tat sarvam".into(), vec![0..3, 4..10]));
    }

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
        assert_eq!(shown("Daśarūpaka with a Commentary (chapters 1–2: Rasa)"), "दशरूपक with a commentary (chapters 1–2: Rasa)".replace("commentary", "Commentary"));
        assert_eq!(shown("Amarakoṣa with Amaraviveka"), "अमरकोष, अमरविवेकसहित");
        assert_eq!(joined("X, Śrīdharasvāmin-Jīva-kṛta-vyākhyā-sahita (adhyāyaḥ 14)").split_once(' ').unwrap().1, "श्रीधरस्वामिन्-जीवकृतव्याख्यासहित (अध्यायः १४)");
        assert_eq!(shown("Buddhacarita (cantos 1–14)"), "बुद्धचरित (सर्गाः १–१४)");
        assert_eq!(shown("Mahābhārata (book 11: Strīparvan)"), "महाभारत (पर्व ११: स्त्रीपर्वन्)");
        assert_eq!(shown("Rāmāyaṇa (book 1: Bālakāṇḍa)"), "रामायण (काण्डम् १: बालकाण्ड)");
        assert_eq!(shown("X (Kāśīkhaṇḍa only)").split_once(' ').unwrap().1, "(काशीखण्डमात्रम्)");
        assert_eq!(shown("Kośa (chapter 9, verses 1–12ab)"), "कोश (अध्यायः ९, श्लोकाः १–१२कख)");
        assert_eq!(shown("Kośa (Cambridge University Library Ms. Add. 1)"), "कोश (Cambridge University Library Ms. Add. 1)");
        assert_eq!(devanagari("ta \\eme{t}"), "त \\eme{त्}");
    }

    /// Lists the titles with English left in them, for tools/titles.py:
    /// TRIVENI_LIBRARY=… cargo test --lib titles_left -- --ignored --nocapture
    #[test]
    #[ignore]
    fn titles_left() {
        let db = rusqlite::Connection::open_with_flags(std::env::var("TRIVENI_LIBRARY").unwrap(), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let mut query = db.prepare("SELECT DISTINCT title FROM works ORDER BY id").unwrap();
        for t in query.query_map([], |r| r.get::<_, String>(0)).unwrap().flatten() {
            if title(&t).iter().any(|(piece, sanskrit)| !sanskrit && piece.chars().any(char::is_alphabetic)) {
                println!("left\t{t}");
            }
        }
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
