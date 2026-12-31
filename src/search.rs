//! Finding texts by their titles and authors, however they are typed: in
//! Devanagari, or in Roman letters with or without the marks on them.

use crate::script;
use crate::store::Work;

/// Small plain letters and digits, in words with one space between them.
fn bare(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in script::from_devanagari(text).to_lowercase().chars() {
        out.push(match c {
            'ā' => 'a', 'ī' => 'i', 'ū' => 'u', 'ṛ' | 'ṝ' => 'r', 'ḷ' | 'ḹ' => 'l', 'ṃ' | 'ṁ' => 'm', 'ḥ' => 'h',
            'ṅ' | 'ñ' | 'ṇ' => 'n', 'ṭ' => 't', 'ḍ' => 'd', 'ś' | 'ṣ' => 's', 'ē' | 'è' | 'é' => 'e', 'ō' => 'o',
            // Marks typed apart from their letters, and the avagraha
            '\u{300}'..='\u{36f}' | '\'' | '’' => continue,
            c if c.is_alphanumeric() => c,
            _ => ' ',
        });
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What is left of bare letters where the ways to spell Sanskrit differ:
/// "Shankara" and "Śaṃkara", "Krishna" and "Kṛṣṇa".
fn loose(bare: &str) -> String {
    let mut text = bare.to_string();
    for (from, to) in [("sh", "s"), ("chh", "c"), ("ch", "c"), ("x", "ks"), ("w", "v"), ("ee", "i"), ("oo", "u"), ("gy", "jn"), ("ri", "r"), ("m", "n")] {
        text = text.replace(from, to);
    }
    // One letter for two, but "zzz" is no way to spell "z"
    let letters: Vec<char> = text.chars().collect();
    letters.chunk_by(|a, b| a == b).flat_map(|same| if same.len() == 2 { &same[..1] } else { same }).collect()
}

/// One way to spell the title of a text, and its authors before it.
struct Spelling {
    title: String,
    all: String,
}

impl Spelling {
    /// How well it has what was typed; the least is the best.
    fn rank(&self, typed: &str) -> Option<u8> {
        let begins = |w: &str| self.all.split(' ').any(|k| k.starts_with(w));
        if self.title.starts_with(typed) {
            Some(0)
        } else if typed.split(' ').all(begins) {
            Some(1)
        } else if typed.split(' ').all(|w| self.all.contains(w)) || self.all.replace(' ', "").contains(&typed.replace(' ', "")) {
            Some(2)
        } else {
            None
        }
    }
}

/// The titles and authors of the library, made ready to be searched.
pub struct Index(Vec<[Spelling; 2]>);

impl Index {
    pub fn new(works: &[Work]) -> Index {
        let spellings = |w: &Work| {
            let title = bare(&w.title);
            // The reader shows the names in the genitive
            let all = format!("{} {} {title}", bare(&w.author), bare(&script::genitives(&w.author)));
            [Spelling { title: loose(&title), all: loose(&all) }, Spelling { title, all }]
        };
        Index(works.iter().map(spellings).collect())
    }

    /// The numbers of the works that have what was typed, the best first.
    pub fn find(&self, typed: &str) -> Vec<usize> {
        let exact = bare(&script::unfinished(typed));
        let about = loose(&exact);
        if exact.is_empty() {
            return if typed.trim().is_empty() { (0..self.0.len()).collect() } else { Vec::new() };
        }
        let rank = |[loosely, exactly]: &[Spelling; 2]| exactly.rank(&exact).or_else(|| Some(3 + loosely.rank(&about)?));
        let mut found: Vec<(u8, usize)> = self.0.iter().enumerate().filter_map(|(i, s)| Some((rank(s)?, i))).collect();
        found.sort();
        found.into_iter().map(|(_, i)| i).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Index {
        let work = |(author, title): (&str, &str)| Work {
            id: 0, file: String::new(), shelf: 0, category: String::new(), author: author.into(), title: title.into(), english: None,
        };
        Index::new(
            &[
                ("Kālidāsa", "Meghadūta"),
                ("Śaṅkara", "Bhagavadgītābhāṣya"),
                ("", "Vajracchedikā Prajñāpāramitā"),
                ("Aśvaghoṣa", "Buddhacarita (canto 15)"),
                ("", "Kṛṣṇayajurveda"),
                ("Mallinātha", "Commentary on the Meghadūta"),
                ("Daṇḍin", "Daśakumāracarita"),
            ]
            .map(work),
        )
    }

    #[test]
    fn any_way_of_typing_finds_it() {
        let index = index();
        for (typed, found) in [
            ("meghaduta", vec![0, 5]), ("Meghadūta", vec![0, 5]), ("मेघदूत", vec![0, 5]), ("Meghadu\u{304}ta", vec![0, 5]),
            ("kalidasa", vec![0]), ("कालिदास", vec![0]), ("कालिदासस्य", vec![0]), ("dandinah", vec![6]),
            ("Shankara", vec![1]), ("शंकर", vec![1]), ("शङ्कर", vec![1]), ("bhagavad gita", vec![1]),
            ("vajracchedika", vec![2]), ("vajrachedika", vec![2]), ("वज्रच्छेदिका प्रज्ञा", vec![2]), ("vajra paramita", vec![2]),
            ("Krishna", vec![4]), ("krsna", vec![4]), ("vajrachchhedika", vec![2]), ("कृष्ण", vec![4]),
            ("asvaghosa buddha", vec![3]), ("ashvaghosha", vec![3]), ("carita", vec![3, 6]), ("१५", vec![3]), ("xyz", vec![]), ("ddd", vec![]), ("?", vec![]),
        ] {
            assert_eq!(index.find(typed), found, "{typed}");
        }
        assert_eq!(index.find(" ").len(), 7);
    }

    #[test]
    fn a_word_is_found_from_its_first_letters_on() {
        let index = index();
        for word in ["कालिदास", "मेघदूत", "kalidasa", "Kālidāsa", "meghaduta"] {
            for (end, c) in word.char_indices() {
                let typed = &word[..end + c.len_utf8()];
                assert!(index.find(typed).contains(&0), "{typed}");
            }
        }
    }
}
