//! THL Simplified Phonetic Transcription of Tibetan, from Extended Wylie
//! (Germano & Tournadre, 2003): bsgrubs is "drup", bka' 'gyur "kangyur".
//!
//! Syllables are separated by spaces, words by | or two or more spaces: a
//! run of syllables is one word. The output is in lower case, its words
//! separated by one space. A syllable that is not Tibetan is kept as is, and so
//! is Sanskrit in Tibetan letters: shAkya is "shakya".
//!
//! From aidict, which has the same author.

/// The words the rules get wrong: THL's list of exceptions.
const EXCEPTIONS: &[(&str, &str)] = &[
    ("skyabs 'gro", "kyamdro"),
    ("dga' ldan", "ganden"),
    ("rgyal rtse", "gyantsé"),
    ("chab mdo", "chamdo"),
    ("rta mgrin", "tamdrin"),
    ("rten 'brel", "temdrel"),
    ("rdo rje", "dorjé"),
    ("dpal ldan", "penden"),
    ("bla brang", "labrang"),
    ("'bras ljongs", "drenjong"),
    ("'bri ru", "biru"),
    ("sbra nag zhol", "banakzhöl"),
    ("me mda'", "menda"),
    ("lam 'bras", "lamdré"),
    ("lha rje", "lharjé"),
    ("lha bris pa", "lhapripa"),
    ("a mdo", "amdo"),
    ("u rgyan", "urgyen"),
    ("o rgyan", "orgyen"),
];

/// A Wylie syllable, slot by slot.
#[derive(Debug, Default, PartialEq)]
struct Syllable {
    prefix: Option<String>,
    superscript: Option<String>,
    root: String,
    subscripts: Vec<String>,
    vowel: char,
    suffix: Option<String>,
    post_suffix: Option<String>,
    /// The vowels after an a-chung: ba'i, le'u'i, pa'ang.
    tails: Vec<char>,
}

/// The Wylie consonants, longest first where one begins another.
const CONSONANTS: [&str; 29] = [
    "tsh", "ts", "dz", "kh", "ng", "ch", "th", "ph", "zh", "sh", "ny", "k", "g", "c", "j", "t",
    "d", "n", "p", "b", "m", "w", "z", "'", "y", "r", "l", "s", "h",
];

#[derive(Debug, PartialEq)]
enum Tok {
    C(&'static str),
    V(char),
    Dot,
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if c == '.' {
            out.push(Tok::Dot);
        } else if "aiueo".contains(c) {
            out.push(Tok::V(c));
        } else {
            // None for a capital or a +, which only write Sanskrit
            let cons = CONSONANTS.iter().find(|k| rest.starts_with(*k))?;
            out.push(Tok::C(cons));
            rest = &rest[cons.len()..];
            continue;
        }
        rest = &rest[1..];
    }
    Some(out)
}

/// Whether `sub` can be written under `root`.
fn takes_subscript(root: &str, sub: &str) -> bool {
    match sub {
        "y" => ["k", "kh", "g", "p", "ph", "b", "m", "h"].contains(&root),
        "r" => [
            "k", "kh", "g", "t", "th", "d", "p", "ph", "b", "m", "s", "h", "n",
        ]
        .contains(&root),
        "l" => ["k", "g", "b", "z", "r", "s"].contains(&root),
        _ => false,
    }
}

/// `s` slot by slot, or None if it is not a Tibetan syllable.
fn parse_syllable(s: &str) -> Option<Syllable> {
    let toks = tokenize(s)?;
    let vi = toks.iter().position(|t| matches!(t, Tok::V(_)))?;
    let Tok::V(vowel) = toks[vi] else {
        unreachable!()
    };
    let mut syl = Syllable {
        vowel,
        ..Default::default()
    };

    // The onset. A '.' marks what is before it as a prefix (g.yag, not gyag).
    let dot = toks[..vi].contains(&Tok::Dot);
    let mut on: Vec<String> = toks[..vi]
        .iter()
        .filter_map(|t| {
            if let Tok::C(c) = t {
                Some(c.to_string())
            } else {
                None
            }
        })
        .collect();
    if dot && on.len() >= 2 {
        syl.prefix = Some(on.remove(0));
    }
    if on.len() > 1 && on.last().unwrap() == "w" {
        syl.subscripts.insert(0, on.pop().unwrap());
    }
    if on.len() > 1 && takes_subscript(&on[on.len() - 2], on.last().unwrap()) {
        syl.subscripts.insert(0, on.pop().unwrap());
    }
    match on.len() {
        0 => syl.root = "a".into(),
        1 => syl.root = on.remove(0),
        2 => {
            let first = on.remove(0);
            if syl.prefix.is_none() && !["r", "l", "s"].contains(&first.as_str()) {
                syl.prefix = Some(first);
            } else {
                syl.superscript = Some(first);
            }
            syl.root = on.remove(0);
        }
        3 => {
            syl.prefix = Some(on.remove(0));
            syl.superscript = Some(on.remove(0));
            syl.root = on.remove(0);
        }
        _ => return None,
    }

    // The coda: a suffix and a second suffix, or an a-chung and a vowel.
    let mut i = vi + 1;
    while i < toks.len() {
        match (&toks[i], toks.get(i + 1)) {
            (Tok::C("'"), Some(Tok::V(v))) => {
                syl.tails.push(*v);
                syl.suffix = None;
                i += 1;
            }
            // A second vowel, but for an a-chung: Sanskrit, such as badzra
            (Tok::V(_), _) => return None,
            (Tok::C(c), _) if syl.suffix.is_none() => syl.suffix = Some(c.to_string()),
            (Tok::C(c), _) if syl.post_suffix.is_none() => syl.post_suffix = Some(c.to_string()),
            _ => return None,
        }
        i += 1;
    }
    let ends = |s: &Option<String>, all: &[&str]| s.as_deref().is_none_or(|s| all.contains(&s));
    if !ends(&syl.suffix, &["g", "ng", "d", "n", "b", "m", "'", "r", "l", "s"]) || !ends(&syl.post_suffix, &["s", "d"]) {
        return None;
    }
    Some(syl)
}

/// The THL onset of `s`; `ending` if it ends a word of several syllables.
fn onset(s: &Syllable, ending: bool) -> String {
    let sub = |x: &str| s.subscripts.iter().any(|t| t == x);
    let r = s.root.as_str();
    let bare = s.prefix.is_none() && s.superscript.is_none() && s.subscripts.is_empty();
    let weak_coda = matches!(s.suffix.as_deref(), None | Some("'" | "r"));
    let out = if s.prefix.as_deref() == Some("d") && r == "b" && s.superscript.is_none() {
        // Rule 12: db is w, dby y, dbr r (and dbu u, as in dbus "Ü").
        match (sub("y"), sub("r"), s.vowel) {
            (true, _, _) => "y",
            (_, true, _) => "r",
            (_, _, 'u') => "",
            _ => "w",
        }
    } else if sub("l") {
        // Rule 10.
        if r == "z" { "d" } else { "l" }
    } else if sub("r") && ["k", "kh", "t", "th", "p", "ph"].contains(&r) {
        // Rule 9; other r subscripts are silent.
        "tr"
    } else if sub("r") && ["g", "d", "b"].contains(&r) {
        "dr"
    } else if sub("y") && ["p", "ph"].contains(&r) {
        // Rules 7 and 8.
        "ch"
    } else if sub("y") && r == "b" {
        "j"
    } else if sub("y") && r == "m" {
        "ny"
    } else if s.superscript.as_deref() == Some("l") && r == "h" {
        // Rule 11.
        "lh"
    } else if ending && bare && r == "b" && matches!(s.vowel, 'a' | 'o') && weak_coda {
        // Rule 6: ba, bo, bar, ba'i as the final syllable only.
        "w"
    } else {
        // The general principle: the root letter, in THL's spelling.
        let base = match r {
            "c" => "ch",
            "th" => "t",
            "ph" => "p",
            "tsh" => "ts",
            "'" | "a" => "",
            other => other,
        };
        return if sub("y") {
            format!("{base}y")
        } else {
            base.to_string()
        };
    };
    out.to_string()
}

/// The THL vowels and final consonant of `s`.
fn rime(s: &Syllable) -> (String, &'static str) {
    let mut vowels: Vec<char> = std::iter::once(s.vowel)
        .chain(s.tails.iter().copied())
        .collect();
    // Rule 15: like vowels joined by an a-chung are one.
    vowels.dedup();
    let suffix = s.suffix.as_deref().unwrap_or("");
    // Rules 3 and 4: d, n, l and s front a, o and u; so does a final 'i (rule 16).
    let mut front = matches!(suffix, "d" | "n" | "l" | "s");
    if vowels.len() > 1 && vowels.last() == Some(&'i') {
        vowels.pop();
        front = true;
    }
    if front && let Some(last) = vowels.pop() {
        vowels.push(match last {
            'a' => 'e',
            'o' => 'ö',
            'u' => 'ü',
            other => other,
        });
    }
    let vowels: String = vowels.into_iter().collect();
    // Rule 5, and the silent suffixes.
    let coda = match suffix {
        "g" => "k",
        "b" => "p",
        "ng" => "ng",
        "n" => "n",
        "m" => "m",
        "r" => "r",
        "l" => "l",
        "d" | "s" | "'" | "" => "",
        other => return (vowels + other, ""),
    };
    (vowels, coda)
}

/// THL for one word, its syllables in Wylie.
fn convert_word(syllables: &[&str]) -> String {
    let parsed: Vec<Option<Syllable>> = syllables.iter().map(|s| parse_syllable(s)).collect();
    let mut out = String::new();
    let mut i = 0;
    'syllables: while i < syllables.len() {
        for (wylie, thl) in EXCEPTIONS {
            let exception: Vec<&str> = wylie.split(' ').collect();
            if syllables[i..].starts_with(&exception) {
                out.push_str(thl);
                i += exception.len();
                continue 'syllables;
            }
        }
        let Some(s) = &parsed[i] else {
            out.push_str(&syllables[i].replace('+', "").to_lowercase());
            i += 1;
            continue;
        };
        let (vowels, mut coda) = rime(s);
        // Rule 13: before an a-chung prefix, the coda is a nasal: m before
        // a plain b or ph, n otherwise. A nasal coda (ng, m) is kept.
        if let Some(Some(next)) = parsed.get(i + 1)
            && next.prefix.as_deref() == Some("'")
            && !matches!(coda, "ng" | "m")
        {
            let medial = next.subscripts.iter().any(|t| t == "y" || t == "r");
            coda = if matches!(next.root.as_str(), "b" | "ph") && !medial {
                "m"
            } else {
                "n"
            };
        }
        out.push_str(&onset(s, i > 0 && i + 1 == syllables.len()));
        out.push_str(&vowels);
        out.push_str(coda);
        i += 1;
    }
    // Rule 4: an e that ends the word is é.
    if out.ends_with('e') {
        out.pop();
        out.push('é');
    }
    out
}

/// The THL phonetics of `wylie` (syllables separated by spaces; words by
/// more than one, or by |).
pub fn convert(wylie: &str) -> String {
    let norm: String = wylie
        .chars()
        .filter(|&c| c != 'H')
        .map(|c| match c {
            '\u{2019}' | '\u{2018}' | '\u{02bc}' => '\'',
            '\u{0f0b}' => ' ',
            c => c,
        })
        .collect();
    norm.split('|')
        .flat_map(|w| w.split("  "))
        .map(|w| w.split_whitespace().collect::<Vec<_>>())
        .filter(|w| !w.is_empty())
        .map(|w| convert_word(&w))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    type Slots = (
        Option<String>,
        Option<String>,
        String,
        Vec<String>,
        Option<String>,
    );

    fn slots(s: &str) -> Slots {
        let p = parse_syllable(s).unwrap();
        (p.prefix, p.superscript, p.root, p.subscripts, p.suffix)
    }

    fn o(x: &str) -> Option<String> {
        Some(x.to_string())
    }

    #[test]
    fn parses_hard_syllables() {
        let r = |x: &str| vec![x.to_string()];
        assert_eq!(
            slots("bsgrubs"),
            (o("b"), o("s"), "g".into(), r("r"), o("b"))
        );
        assert_eq!(parse_syllable("bsgrubs").unwrap().post_suffix, o("s"));
        assert_eq!(slots("dga'"), (o("d"), None, "g".into(), vec![], o("'")));
        assert_eq!(slots("g.yag"), (o("g"), None, "y".into(), vec![], o("g")));
        assert_eq!(slots("gyag"), (None, None, "g".into(), r("y"), o("g")));
        assert_eq!(
            slots("'khrungs"),
            (o("'"), None, "kh".into(), r("r"), o("ng"))
        );
        assert_eq!(
            slots("brgyad"),
            (o("b"), o("r"), "g".into(), r("y"), o("d"))
        );
    }

    #[test]
    fn parses_achung_and_vowel() {
        assert_eq!(parse_syllable("le'u'i").unwrap().tails, vec!['u', 'i']);
        let p = parse_syllable("pa'ang").unwrap();
        assert_eq!((p.tails, p.suffix), (vec!['a'], o("ng")));
    }

    #[test]
    fn splits_words_and_keeps_what_is_not_tibetan() {
        assert_eq!(convert("lha sa xq"), "lhasaxq");
        assert_eq!(convert("rin chen  bzang po|bod"), "rinchen zangpo bö");
        assert_eq!(convert("bsgrubs"), "drup");
    }

    #[test]
    fn sanskrit_is_kept() {
        assert_eq!(convert("shAkya thub pa"), "shakyatuppa");
        assert_eq!(convert("badzra"), "badzra");
        assert_eq!(convert("pad+ma"), "padma");
        assert_eq!(convert("oM"), "om");
    }

    #[test]
    fn words_of_the_sutras() {
        for (wylie, thl) in [("sangs rgyas", "sanggyé"), ("byang chub", "jangchup"), ("sems dpa'", "sempa"), ("bcom ldan 'das", "chomdendé"), ("kun dga' bo", "küngawo"), ("chos", "chö"), ("dbang po", "wangpo"), ("bka' 'gyur", "kangyur"), ("chen po'i", "chenpö")] {
            assert_eq!(convert(wylie), thl, "{wylie}");
        }
    }

    #[test]
    fn ba_is_wa_only_at_the_end_of_a_word() {
        assert_eq!(convert("lha sa ba"), "lhasawa");
        assert_eq!(convert("lha sa ba tshang"), "lhasabatsang");
        assert_eq!(convert("ba"), "ba");
    }
}
