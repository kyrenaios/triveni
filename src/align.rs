//! Which of the words of an analysis, where sandhi is undone and compounds are
//! split, are in each word as it is written.

/// The letters alone, those that sandhi makes alike as one.
fn letters(s: &str) -> Vec<char> {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphabetic())
        .map(|c| match c {
            'ṃ' | 'ṁ' | 'ṅ' | 'ñ' | 'ṇ' | 'n' => 'm',
            'ā' => 'a',
            'ī' | 'y' => 'i',
            'ū' | 'v' => 'u',
            'd' | 'j' | 'c' => 't',
            'ḥ' | 'ś' | 'ṣ' | 'r' => 's',
            'g' => 'k',
            c => c,
        })
        .collect()
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = change.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

/// For each of `written`, the range of `words` it is made of; an empty one
/// for a mark or a number.
pub fn align(written: &[&str], words: &[&str]) -> Vec<std::ops::Range<usize>> {
    const FAR: usize = usize::MAX / 4;
    let tokens: Vec<Vec<char>> = written.iter().map(|w| letters(w)).collect();
    let words: Vec<Vec<char>> = words.iter().map(|w| letters(w)).collect();
    let n = words.len();
    // How many letters are before each: the two texts run side by side
    let before = |list: &[Vec<char>]| {
        let mut sum = 0;
        let mut out = vec![0];
        out.extend(list.iter().map(|w| {
            sum += w.len();
            sum
        }));
        out
    };
    let (token_at, word_at) = (before(&tokens), before(&words));
    let scale = word_at[n] as f64 / token_at[tokens.len()].max(1) as f64;
    // best[j]: the least cost of the tokens so far with the first j words
    let mut best = vec![FAR; n + 1];
    best[0] = 0;
    let mut from: Vec<Vec<usize>> = Vec::with_capacity(tokens.len());
    for (i, token) in tokens.iter().enumerate() {
        let mut next = vec![FAR; n + 1];
        let mut came = vec![0; n + 1];
        let due = (token_at[i] as f64 * scale) as i64;
        for j in 0..=n {
            if best[j] >= FAR || (word_at[j] as i64 - due).abs() > 60 {
                continue;
            }
            let mut joined: Vec<char> = Vec::new();
            for k in j..=n {
                if k > j {
                    joined.extend(&words[k - 1]);
                }
                if k > j && (token.is_empty() || joined.len() > token.len() + 9) {
                    break;
                }
                let cost = best[j] + distance(token, &joined);
                if cost < next[k] {
                    next[k] = cost;
                    came[k] = j;
                }
            }
        }
        best = next;
        from.push(came);
    }
    let mut out = vec![0..0; tokens.len()];
    // The words left over at the end are of no token
    let mut end = (0..=n).min_by_key(|&j| best[j].saturating_add(word_at[n] - word_at[j])).unwrap_or(n);
    if best[end] >= FAR {
        return out;
    }
    for i in (0..tokens.len()).rev() {
        let start = from[i][end];
        out[i] = start..end;
        end = start;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(written: &str, words: &str) -> Vec<String> {
        let (written, words): (Vec<_>, Vec<_>) = (written.split_whitespace().collect(), words.split_whitespace().collect());
        align(&written, &words).into_iter().map(|r| words[r].join(" ")).collect()
    }

    #[test]
    fn a_written_word_has_the_words_joined_in_it() {
        assert_eq!(
            parts("tena khalu punaḥ samayenāyuṣmān subhutistasyāmeva parṣadi", "tena khalu punar samayena āyuṣmān subhutiḥ tasyām eva parṣadi"),
            ["tena", "khalu", "punar", "samayena āyuṣmān", "subhutiḥ tasyām eva", "parṣadi"]
        );
        assert_eq!(parts("bodhisattvairmahāsattvaiḥ / 3 //", "bodhisattvaiḥ mahāsattvaiḥ"), ["bodhisattvaiḥ mahāsattvaiḥ", "", "", ""]);
    }

    #[test]
    fn compounds_and_marks_between() {
        assert_eq!(
            parts("vāgarthāviva sampṛktau / jagataḥ pitarau vande", "vāc- arthau iva sampṛktau jagataḥ pitarau vande"),
            ["vāc- arthau iva", "sampṛktau", "", "jagataḥ", "pitarau", "vande"]
        );
    }

    #[test]
    fn a_word_that_the_analysis_lost_leaves_the_others_in_place() {
        assert_eq!(parts("Vimalakīrtinirdeśa namaḥ sarvabuddhebhyaḥ", "kīrti- nirdeśa namaḥ sarva- buddhebhyaḥ"), ["kīrti- nirdeśa", "namaḥ", "sarva- buddhebhyaḥ"]);
        assert_eq!(parts("a b c", ""), ["", "", ""]);
    }
}
