//! What the Android app asks of the library. Offsets go out and come in as
//! Kotlin counts them, in UTF-16; the library counts characters.

mod font;
mod lexicon;
mod load;
mod notebook;
mod passage;
mod service;
mod shelves;
mod talk;

pub use font::*;
pub use lexicon::*;
pub use load::*;
pub use notebook::*;
pub use passage::*;
pub use shelves::*;
pub use talk::*;

uniffi::setup_scaffolding!();

/// Something that did not work, said for the reader.
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum Problem {
    Said(String),
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Problem::Said(what) = self;
        f.write_str(what)
    }
}

impl std::error::Error for Problem {}

/// Any error of the library's, for the reader.
fn said(e: impl ToString) -> Problem {
    Problem::Said(e.to_string())
}

/// What a lock guards is only read, or kept by SQLite: a panic leaves it whole.
fn lock<T>(of: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// How many characters come before this place in UTF-16.
fn to_chars(s: &str, utf16: u32) -> usize {
    let mut units = 0;
    s.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= utf16 as usize
        })
        .count()
}

fn to_utf16(s: &str, chars: usize) -> u32 {
    s.chars().take(chars).map(|c| c.len_utf16() as u32).sum()
}

/// A run of text in one style.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Default)]
pub struct Span {
    pub text: String,
    /// Words of the original, in an answer.
    pub original: bool,
    pub bold: bool,
    pub italic: bool,
    /// Of less weight.
    pub aside: bool,
    /// Raised above the line.
    pub raised: bool,
    /// A page that it leads to.
    pub link: Option<String>,
    /// The place in the passage that it refers to.
    pub cites: Option<String>,
    /// That place is not in the passage.
    pub unknown: bool,
}

/// The runs of a text in the markup that the library gives to GTK.
fn spans(markup: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut open: Vec<(String, Span)> = Vec::new();
    let mut now = Span::default();
    let mut rest = markup;
    while !rest.is_empty() {
        let end = rest.find('<').unwrap_or(rest.len());
        if end > 0 {
            out.push(Span { text: triveni::markup::plain(&rest[..end]), ..now.clone() });
            rest = &rest[end..];
            continue;
        }
        let Some(close) = rest.find('>') else { break };
        let tag = &rest[1..close];
        rest = &rest[close + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if let Some(at) = open.iter().rposition(|(n, _)| n == name) {
                now = open.drain(at..).next().map(|(_, before)| before).unwrap_or_default();
            }
            continue;
        }
        let name = tag.split(' ').next().unwrap_or_default();
        open.push((name.into(), now.clone()));
        match name {
            "b" => now.bold = true,
            "i" => now.italic = true,
            "small" => now.aside = true,
            "sup" => now.raised = true,
            "span" => now.original = true,
            "s" => now.unknown = true,
            "a" => {
                let to = tag.split_once("href=\"").and_then(|(_, t)| t.split_once('"')).map(|(t, _)| triveni::markup::plain(t));
                match to.as_deref().and_then(|t| t.strip_prefix("cite:")) {
                    Some(place) => now.cites = Some(place.into()),
                    None => now.link = to,
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_becomes_runs() {
        let all = spans("a &amp; <b>b <i>c</i></b> <a href=\"cite:1.2\"><small>[1.2]</small></a><small><s>[9]</s> ⚠</small><sup>?</sup>");
        let of = |t: &str| all.iter().find(|s| s.text == t).unwrap().clone();
        assert_eq!(all.iter().map(|s| s.text.as_str()).collect::<String>(), "a & b c [1.2][9] ⚠?");
        assert!(of("b ").bold && !of("b ").italic && of("c").bold && of("c").italic);
        assert_eq!(of("[1.2]").cites.as_deref(), Some("1.2"));
        assert!(of("[9]").unknown && !of(" ⚠").unknown && of("?").raised);
        assert_eq!(spans("<a href=\"https://84000.co/\">x</a>")[0].link.as_deref(), Some("https://84000.co/"));
    }

    #[test]
    fn places_go_over_to_utf16_and_back() {
        let s = "𤦲a";
        assert_eq!((to_utf16(s, 1), to_chars(s, 2)), (2, 1));
    }
}
