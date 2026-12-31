//! Text to Pango markup: answers' Markdown, and citations as links.

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Is it of a script that needs a typeface of its own?
fn is_foreign(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{97f}' | '\u{f00}'..='\u{fff}' | '\u{3000}'..='\u{303f}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

/// A paragraph, heading or item of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(String),
    Item(String),
    Quote(String),
    Text(String),
}

pub struct Answer {
    pub blocks: Vec<Block>,
    pub cited: usize,
    /// References that are nowhere in the passage.
    pub unknown: Vec<String>,
}

/// Something that looks like a reference to a place: 7.143, 38a, praef.2.
fn reference(s: &str) -> bool {
    s.len() < 40
        && s.chars().any(|c| c.is_ascii_digit())
        && !s.contains(' ')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '–' | '§' | '#'))
}

/// How answers show the words of the originals.
pub struct Look<'a> {
    pub colour: &'a str,
}

/// The markup of an answer in Markdown. `exists` tells whether a reference is
/// in the text; others are flagged. The words between backticks are of the
/// original.
pub fn answer(markdown: &str, look: &Look, exists: impl Fn(&str) -> bool) -> Answer {
    let mut out = Answer { blocks: Vec::new(), cited: 0, unknown: Vec::new() };
    let mut paragraph = String::new();
    let mut raw: Vec<(fn(String) -> Block, String)> = Vec::new();
    let flush = |paragraph: &mut String, raw: &mut Vec<(fn(String) -> Block, String)>| {
        if !paragraph.is_empty() {
            raw.push((Block::Text, std::mem::take(paragraph)));
        }
    };
    for line in markdown.lines() {
        let t = line.trim();
        let item = t
            .strip_prefix("- ")
            .or_else(|| t.strip_prefix("* "))
            .or_else(|| {
                let (n, rest) = t.split_once(". ")?;
                (n.len() < 3 && n.chars().all(|c| c.is_ascii_digit())).then_some(rest)
            });
        if t.starts_with("```") {
            // A fence says nothing; what is in it is text
            flush(&mut paragraph, &mut raw);
        } else if t.is_empty() || t.chars().all(|c| c == '-') {
            flush(&mut paragraph, &mut raw);
        } else if t.starts_with('#') {
            flush(&mut paragraph, &mut raw);
            raw.push((Block::Heading, t.trim_start_matches('#').trim().into()));
        } else if let Some(item) = item {
            flush(&mut paragraph, &mut raw);
            raw.push((Block::Item, item.into()));
        } else if let Some(quote) = t.strip_prefix('>') {
            flush(&mut paragraph, &mut raw);
            raw.push((Block::Quote, quote.trim().into()));
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(t);
        }
    }
    flush(&mut paragraph, &mut raw);
    for (kind, text) in raw {
        let (text, quoted) = take_quoted(&text);
        let mut markup = inline(&text, &exists, &mut out);
        for (i, words) in quoted.iter().enumerate() {
            // Only Roman letters have italics
            let shown = if words.chars().any(is_foreign) { escape(words) } else { format!("<i>{}</i>", escape(words)) };
            let shown = format!("<span foreground=\"{}\">{shown}</span>", escape(look.colour));
            markup = markup.replace(held(i), &shown);
        }
        out.blocks.push(kind(markup));
    }
    out
}

/// Stands for a quotation while the Markdown around it is read: a character
/// for private use.
fn held(i: usize) -> char {
    char::from_u32(0xf0000 + i as u32).unwrap_or(' ')
}

/// Take out what is between backticks, and drop the backticks: also those
/// around what is no word, and those without a partner.
fn take_quoted(text: &str) -> (String, Vec<String>) {
    let mut plain = String::new();
    for c in text.chars() {
        // Two or more backticks are as good as one
        if !matches!(c as u32, 0xf0000..=0xffffd) && !(c == '`' && plain.ends_with('`')) {
            plain.push(c);
        }
    }
    let mut quoted = Vec::new();
    let mut out = String::new();
    let mut rest = plain.as_str();
    while let Some((before, after)) = rest.split_once('`') {
        out.push_str(before);
        rest = after;
        // As in Markdown's emphasis, no space next to the marks inside
        let Some((inside, beyond)) = after.split_once('`') else { continue };
        if inside.starts_with(' ') || inside.ends_with(' ') {
            continue;
        }
        let words = inside.trim_matches('*');
        let citation = inside.starts_with('[') && inside.ends_with(']');
        if !citation && words.chars().any(char::is_alphabetic) {
            out.push(held(quoted.len()));
            quoted.push(words.to_string());
        } else {
            out.push_str(inside);
        }
        rest = beyond;
    }
    out.push_str(rest);
    (out, quoted)
}

fn inline(text: &str, exists: &impl Fn(&str) -> bool, answer: &mut Answer) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        let Some(len) = rest[at..].find(']') else { break };
        let inside = &rest[at + 1..at + len];
        let parts: Vec<&str> = inside.split([',', ';']).map(str::trim).collect();
        out.push_str(&emphasis(&rest[..at]));
        if parts.iter().all(|p| reference(p)) {
            for p in parts {
                let shown = escape(p.trim_start_matches('§'));
                if exists(p) {
                    answer.cited += 1;
                    out.push_str(&format!("<a href=\"cite:{shown}\"><small>[{shown}]</small></a>"));
                } else {
                    answer.unknown.push(p.into());
                    out.push_str(&format!("<small><s>[{shown}]</s> ⚠</small>"));
                }
            }
        } else {
            out.push_str(&emphasis(&rest[at..at + len + 1]));
        }
        rest = &rest[at + len + 1..];
    }
    out.push_str(&emphasis(rest));
    out
}

/// **Bold** and *italics*; a lone star stays.
pub fn emphasis(text: &str) -> String {
    for (mark, tag) in [("**", "b"), ("*", "i")] {
        if let Some((before, rest)) = text.split_once(mark)
            && let Some((inside, after)) = rest.split_once(mark)
            && !inside.is_empty()
            && !inside.starts_with(' ')
        {
            return format!(
                "{}<{tag}>{}</{tag}>{}",
                emphasis(before),
                emphasis(inside),
                emphasis(after)
            );
        }
    }
    escape(text)
}

/// How a part of a text is to look: the attributes of a Pango span.
pub type Style = Vec<(&'static str, String)>;

/// Lay looks over parts of a text in markup, counted in the characters that
/// are seen. Where two set the same thing, the first has it.
pub fn over(markup: &str, looks: &[(std::ops::Range<usize>, Style)]) -> String {
    if looks.is_empty() {
        return markup.into();
    }
    let open_at = |at: usize| {
        let mut set: Style = Vec::new();
        for (name, value) in looks.iter().filter(|l| l.0.contains(&at)).flat_map(|l| &l.1) {
            if !set.iter().any(|s| s.0 == *name) {
                set.push((name, value.clone()));
            }
        }
        set.iter().map(|(name, value)| format!(" {name}=\"{}\"", escape(value))).collect::<String>()
    };
    let mut out = String::with_capacity(markup.len() * 2);
    let (mut at, mut now) = (0, String::new());
    let mut rest = markup;
    while let Some(c) = rest.chars().next() {
        let len = match c {
            '<' => rest.find('>').map_or(rest.len(), |n| n + 1),
            '&' => rest.find(';').map_or(1, |n| n + 1),
            c => c.len_utf8(),
        };
        let wanted = if c == '<' { String::new() } else { open_at(at) };
        if wanted != now {
            if !now.is_empty() {
                out.push_str("</span>");
            }
            if !wanted.is_empty() {
                out.push_str(&format!("<span{wanted}>"));
            }
            now = wanted;
        }
        out.push_str(&rest[..len]);
        at += (c != '<') as usize;
        rest = &rest[len..];
    }
    if !now.is_empty() {
        out.push_str("</span>");
    }
    out
}

/// What is seen of a text in markup.
pub fn plain(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut tag = false;
    for c in markup.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    for (entity, c) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")] {
        out = out.replace(entity, c);
    }
    out
}

/// A reference of the e-text, such as BharSt_1.4 or "BhP_08.24.017/1.
fn is_reference(word: &str) -> bool {
    let word = word.trim_matches(|c: char| "/|॥\"“”'()[].,;:".contains(c));
    let Some((name, number)) = word.split_once('_') else { return false };
    name.starts_with(|c: char| c.is_uppercase())
        && name.chars().count() < 16
        && name.chars().all(|c| c.is_alphanumeric() || c == '-')
        && number.starts_with(|c: char| c.is_ascii_digit())
        && number.chars().all(|c| c.is_ascii_alphanumeric() || "._,:-–*/|{}".contains(c))
}

/// A translation without the references and verse numbers that it took over
/// from the end of its Sanskrit. Numbers between verses stay, and so do
/// citations: what is in brackets goes only with `own`, the verse's number.
pub fn untagged(text: &str, own: &str) -> String {
    let text = unbarred(text);
    let end = text.trim_end_matches([' ', '.']);
    let inside = end.strip_suffix([')', ']']).and_then(|t| t.rfind(['(', '[']).map(|at| (at, &t[at + 1..])));
    if let Some((at, inside)) = inside
        && !own.is_empty()
        && inside.chars().count() < 40
        && let Some(name) = inside.trim_end_matches(|c: char| c.is_ascii_lowercase()).replace(',', ".").strip_suffix(own)
        && !name.ends_with(|c: char| c.is_ascii_digit() || c == '.')
        && !text[..at].trim().is_empty()
    {
        return unbarred(text[..at].trim_end());
    }
    text
}

fn unbarred(text: &str) -> String {
    let bar = |c: char| "/|॥".contains(c);
    let bars = |w: &str| !w.is_empty() && w.chars().all(bar);
    let mut out: Vec<&str> = Vec::new();
    let mut after = false;
    for word in text.split(' ') {
        if is_reference(word) {
            while out.last().is_some_and(|w| bars(w)) {
                out.pop();
            }
            // A quotation may start or end at it
            out.extend(word.chars().next().filter(|c| "\"“".contains(*c)).map(|c| &word[..c.len_utf8()]));
            after = true;
        } else if !(after && bars(word)) {
            out.push(word);
            after = false;
        }
    }
    let kept = out.join(" ");
    let kept = kept.trim_end();
    let closed = kept.trim_end_matches(bar);
    let count = kept[closed.len()..].chars().count();
    if count == 0 || (count == 1 && !closed.ends_with(' ') && !kept.ends_with('॥')) {
        return if kept.is_empty() { text.to_string() } else { kept.to_string() };
    }
    let number = closed.trim_end().trim_end_matches(|c: char| c.is_ascii_digit() || ".,-–".contains(c));
    let opened = number.trim_end();
    // Without bars before it, a number is of the sentence
    let bare = if number.len() < closed.trim_end().len() && opened.ends_with(bar) { opened.trim_end_matches(bar) } else { closed };
    let bare = bare.trim_end();
    if bare.is_empty() || ["||", "//", "॥"].iter().any(|b| bare.contains(b)) { kept.to_string() } else { bare.to_string() }
}

/// The words of a text, as ranges of its characters.
pub fn word_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut space = true;
    for (i, c) in text.chars().enumerate() {
        if !c.is_whitespace() {
            if space {
                out.push(i..i);
            }
            if let Some(last) = out.last_mut() {
                last.end = i + 1;
            }
        }
        space = c.is_whitespace();
    }
    out
}

/// What the editor or the typist says in between: all that is in square,
/// curly or pointed brackets, and the commands of a typesetter.
pub fn editorial(text: &str) -> Vec<std::ops::Range<usize>> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let end = match chars[i] {
            '[' => Some(']'),
            '{' => Some('}'),
            '<' => Some('>'),
            '⟨' => Some('⟩'),
            _ => None,
        }
        .and_then(|close| (i..chars.len()).find(|&k| chars[k] == close))
        .map(|k| k + 1);
        let command = || (chars[i] == '\\').then(|| (i + 1..chars.len()).find(|&k| !chars[k].is_ascii_alphabetic()).unwrap_or(chars.len()));
        match end.or_else(command) {
            Some(end) => {
                out.push(i..end);
                i = end;
            }
            None => i += 1,
        }
    }
    out
}

/// What a cell shows. The AI marks *italics*; in a printed translation, a star
/// is that of a footnote.
pub fn cell(cell: &crate::store::Cell, ai: bool, wylie: bool) -> String {
    use crate::store::Cell;
    match cell {
        Cell::Text(t) => if ai { emphasis(t) } else { escape(t) }.replace("{?}", "<sup>?</sup>"),
        Cell::Nexus(t) => emphasis(t).replace("{?}", "<sup>?</sup>"),
        Cell::Tibetan { wylie: w, unicode } => escape(if wylie { w } else { unicode }),
        Cell::Above => "↑".into(),
        Cell::Unaligned => "not aligned".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Look = Look { colour: "#123456" };

    fn one(markdown: &str) -> String {
        match answer(markdown, &LOOK, |r| r == "7.1").blocks.remove(0) {
            Block::Text(t) | Block::Item(t) | Block::Heading(t) | Block::Quote(t) => t,
        }
    }

    #[test]
    fn words_of_the_original_are_marked_without_their_backticks() {
        const LATIN: &str = "<span foreground=\"#123456\"><i>arma virum</i></span>";
        const DEVA: &str = "<span foreground=\"#123456\">धर्म</span>";
        assert_eq!(one("See `arma virum` & `धर्म`."), format!("See {LATIN} &amp; {DEVA}."));
        assert_eq!(one("`धर्म`, or **`arma virum`**"), format!("{DEVA}, or <b>{LATIN}</b>"));
        assert_eq!(one("``arma virum`` and धर्म"), format!("{LATIN} and धर्म"));
        assert_eq!(one("`*arma virum*`"), LATIN);
        // Lone ones go, and a citation stays one
        assert_eq!(one("a lone ` here"), "a lone  here");
        assert_eq!(one("a lone ` before `arma virum`"), format!("a lone  before {LATIN}"));
        assert!(one("wins `[7.1]`").contains("<a href=\"cite:7.1\">"));
        assert_eq!(one("```\n`arma virum`\n```"), LATIN);
    }

    #[test]
    fn citations_are_links_and_unknown_ones_are_flagged() {
        let a = answer("Ajax wins [7.1, 9.9]. See [sic].", &LOOK, |r| r == "7.1");
        assert_eq!((a.cited, a.unknown), (1, vec!["9.9".to_string()]));
        let Block::Text(t) = &a.blocks[0] else { panic!() };
        assert!(t.contains("<a href=\"cite:7.1\">") && t.contains("<s>[9.9]</s>") && t.contains("[sic]"));
    }

    #[test]
    fn looks_go_over_markup() {
        let look = |name, value: &str| vec![(name, value.to_string())];
        let out = over("a <i>b &amp; c</i> d", &[(2..5, look("alpha", "50%")), (4..8, look("alpha", "9%"))]);
        assert_eq!(out, "a <i><span alpha=\"50%\">b &amp;</span><span alpha=\"9%\"> c</span></i><span alpha=\"9%\"> </span>d");
        assert_eq!(plain(&out), "a b & c d");
        assert_eq!(word_ranges(" ab\u{a0}| c"), [1..3, 4..5, 6..7]);
        assert_eq!(editorial("a [sic] \\eme{b} (c) ["), [2..7, 8..12, 12..15]);
    }

    #[test]
    fn markdown_blocks() {
        let a = answer("# One\ntwo **b**\nthree\n\n- *four*\n2. five * six", &LOOK, |_| false);
        assert_eq!(
            a.blocks,
            [
                Block::Heading("One".into()),
                Block::Text("two <b>b</b> three".into()),
                Block::Item("<i>four</i>".into()),
                Block::Item("five * six".into()),
            ]
        );
    }

    #[test]
    fn a_bracket_with_the_number_of_the_verse_is_a_tag() {
        assert_eq!(untagged("within his body. (BharŚt 1.2)", "1.2"), "within his body.");
        assert_eq!(untagged("within his body. (BharSt 1,2ab). //", "1.2"), "within his body.");
        assert_eq!(untagged("daughter’s husband. (26) [Verse 22]", "22"), "daughter’s husband. (26)");
        for cited in ["he said (Pāṇini 7.2.76).", "he said (BhG 11.2)", "(BharSt 1.2)", "a (king) 1.2"] {
            assert_eq!(untagged(cited, "1.2"), cited);
        }
        assert_eq!(untagged("he said (Rām 1.2)", ""), "he said (Rām 1.2)");
    }

    #[test]
    fn a_translation_has_no_tags() {
        for (tagged, bare) in [
            ("he is adorned. // BharSt_1.4 //", "he is adorned."),
            ("this aspiration: Rm_1.195{85} // Thus", "this aspiration: Thus"),
            ("no doubt in this. || 20.7 ||", "no doubt in this."),
            ("miserable rebirths. //62//", "miserable rebirths."),
            ("three persons. //", "three persons."),
            ("relatively. // Abhidh-d_304 //", "relatively."),
            ("in a press. // GRhtCM_2.17:3 //", "in a press."),
            ("no equal. // 1.1 //", "no equal."),
            ("Now three. || 3 || And four. || 4 ||", "Now three. || 3 || And four. || 4 ||"),
            ("In the year 1900", "In the year 1900"),
            ("he and/or she, snake_case", "he and/or she, snake_case"),
            ("||| 1 ||", "||| 1 ||"),
        ] {
            assert_eq!(untagged(tagged, ""), bare);
        }
    }
}
