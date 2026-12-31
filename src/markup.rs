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
}
