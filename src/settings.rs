//! What the user chose, kept in ~/.config/triveni/settings.json.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub palette: String,
    /// The typeface of the interface, and its size in points.
    pub ui: String,
    pub ui_size: f64,
    /// Square corners everywhere, not only for the window.
    pub square: bool,
    /// The typefaces of each script, and the size of each language.
    pub devanagari: String,
    /// That of a text's title above it, when in Devanagari.
    pub title_face: String,
    pub roman: String,
    pub tibetan: String,
    pub chinese: String,
    pub sanskrit_size: f64,
    pub english_size: f64,
    /// Of the title above the text.
    pub title_size: f64,
    /// Of the author's name above the text.
    pub author_size: f64,
    pub tibetan_size: f64,
    pub chinese_size: f64,
    /// The language above the others: "sa", "en", "bo", "zh", or "" for all
    /// side by side.
    pub on_top: String,
    /// Sanskrit in Devanagari, not in Roman letters.
    pub in_devanagari: bool,
    /// Show the sandhi that AI added where an edition has none.
    pub own_sandhi: bool,
    pub title_in_devanagari: bool,
    pub author_in_devanagari: bool,
    /// Tibetan in Wylie's Roman letters.
    pub in_wylie: bool,
    pub leading: f64,
    /// Between two passages, in pixels.
    pub spacing: f64,
    /// The widths of the side panes and of the text, in pixels.
    pub library_width: f64,
    pub companion_width: f64,
    pub column: f64,
    /// The share of the text that the original takes.
    pub share: f64,
    /// The size of the dictionary card, at most.
    pub card_width: f64,
    pub card_height: f64,
    pub model: String,
    /// Whether to offer the orchestrator models of agy too.
    pub orchestrators: bool,
    /// Show how much of the limits of the model is used.
    pub usage: bool,
    /// The names of the favorite categories and works in the library.
    pub favorite_categories: Vec<String>,
    pub favorite_works: Vec<String>,
    /// The texts that were opened, the last one first.
    pub recent: Vec<String>,
    /// The versions shown of a text, where they were chosen: by its name.
    pub versions: BTreeMap<String, Vec<String>>,
    /// The page read last: the text and the number of the page.
    pub last: String,
}

/// The least and the most of each width.
pub const LIBRARY: (f64, f64) = (180.0, 700.0);
pub const COMPANION: (f64, f64) = (260.0, 1100.0);
pub const COLUMN: (f64, f64) = (420.0, 2600.0);
pub const CARD_WIDTH: (f64, f64) = (300.0, 2000.0);
pub const CARD_HEIGHT: (f64, f64) = (160.0, 2000.0);
pub const SPACING: (f64, f64) = (0.0, 120.0);
pub const SHARE: (f64, f64) = (0.15, 0.75);

impl Default for Settings {
    fn default() -> Self {
        Settings {
            palette: "solarized-dark".into(),
            ui: "Fira Sans".into(),
            ui_size: 10.0,
            square: false,
            devanagari: "Chandas".into(),
            title_face: "Chandas".into(),
            roman: "EB Garamond".into(),
            tibetan: "Noto Serif Tibetan".into(),
            chinese: "Noto Serif CJK TC".into(),
            sanskrit_size: 14.5,
            english_size: 13.5,
            title_size: 24.5,
            author_size: 13.5,
            tibetan_size: 13.5,
            chinese_size: 13.0,
            on_top: "sa".into(),
            in_devanagari: false,
            own_sandhi: true,
            title_in_devanagari: false,
            author_in_devanagari: false,
            in_wylie: false,
            leading: 1.3,
            spacing: 28.0,
            library_width: 280.0,
            companion_width: 360.0,
            column: 1400.0,
            share: 0.32,
            card_width: 640.0,
            card_height: 600.0,
            model: "gemini-4-hydrogen-low".into(),
            orchestrators: false,
            usage: true,
            favorite_categories: Vec::new(),
            favorite_works: Vec::new(),
            recent: Vec::new(),
            versions: BTreeMap::new(),
            last: "SA_K06_bsu051_u/0".into(),
        }
    }
}

fn path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("triveni/settings.json")
}

impl Settings {
    pub fn from_json(v: &Value) -> Settings {
        let d = Settings::default();
        let text = |key: &str, or: String| v[key].as_str().map_or(or, String::from);
        let number = |key: &str, or: f64, low: f64, high: f64| v[key].as_f64().map_or(or, |n| n.clamp(low, high));
        let list = |key: &str| -> Vec<String> {
            v[key].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()
        };
        // Until 0.2 one size for all but the Sanskrit
        let other = v["other_size"].as_f64();
        Settings {
            palette: text("palette", d.palette),
            ui: text("ui", d.ui),
            ui_size: number("ui_size", d.ui_size, 6.0, 24.0),
            square: v["square"].as_bool().unwrap_or(d.square),
            title_face: text("title_face", text("devanagari", d.title_face)),
            devanagari: text("devanagari", d.devanagari),
            roman: text("roman", d.roman),
            tibetan: text("tibetan", d.tibetan),
            chinese: text("chinese", d.chinese),
            sanskrit_size: number("sanskrit_size", d.sanskrit_size, 6.0, 48.0),
            // It was 1.7 times the Sanskrit before it had a size of its own
            title_size: number("title_size", (number("sanskrit_size", d.sanskrit_size, 6.0, 48.0) * 3.4).round() / 2.0, 6.0, 100.0),
            author_size: number("author_size", number("english_size", other.unwrap_or(d.author_size), 6.0, 48.0), 6.0, 60.0),
            english_size: number("english_size", other.unwrap_or(d.english_size), 6.0, 48.0),
            tibetan_size: number("tibetan_size", other.unwrap_or(d.tibetan_size), 6.0, 48.0),
            chinese_size: number("chinese_size", other.unwrap_or(d.chinese_size), 6.0, 48.0),
            on_top: text("on_top", d.on_top),
            own_sandhi: v["own_sandhi"].as_bool().unwrap_or(d.own_sandhi),
            in_devanagari: v["in_devanagari"].as_bool().unwrap_or(d.in_devanagari),
            author_in_devanagari: v["author_in_devanagari"].as_bool().unwrap_or(d.author_in_devanagari),
            title_in_devanagari: v["title_in_devanagari"].as_bool().unwrap_or(d.title_in_devanagari),
            in_wylie: v["in_wylie"].as_bool().unwrap_or(d.in_wylie),
            leading: number("leading", d.leading, 1.0, 2.5),
            spacing: number("spacing", d.spacing, SPACING.0, SPACING.1),
            library_width: number("library_width", d.library_width, LIBRARY.0, LIBRARY.1),
            companion_width: number("companion_width", d.companion_width, COMPANION.0, COMPANION.1),
            column: number("column", d.column, COLUMN.0, COLUMN.1),
            share: number("share", d.share, SHARE.0, SHARE.1),
            card_width: number("card_width", d.card_width, CARD_WIDTH.0, CARD_WIDTH.1),
            card_height: number("card_height", d.card_height, CARD_HEIGHT.0, CARD_HEIGHT.1),
            model: text("model", d.model),
            usage: v["usage"].as_bool().unwrap_or(d.usage),
            orchestrators: v["orchestrators"].as_bool().unwrap_or(d.orchestrators),
            favorite_categories: list("favorite_categories"),
            favorite_works: list("favorite_works"),
            recent: list("recent"),
            versions: v["versions"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, l)| (k.clone(), l.as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect()))
                .collect(),
            last: text("last", d.last),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "palette": self.palette, "ui": self.ui, "ui_size": self.ui_size,
            "square": self.square, "devanagari": self.devanagari, "roman": self.roman,
            "tibetan": self.tibetan, "chinese": self.chinese, "sanskrit_size": self.sanskrit_size,
            "english_size": self.english_size, "tibetan_size": self.tibetan_size, "chinese_size": self.chinese_size,
            "on_top": self.on_top, "leading": self.leading, "spacing": self.spacing,
            "in_devanagari": self.in_devanagari, "own_sandhi": self.own_sandhi, "title_in_devanagari": self.title_in_devanagari, "author_in_devanagari": self.author_in_devanagari, "author_size": self.author_size, "title_size": self.title_size, "title_face": self.title_face, "in_wylie": self.in_wylie,
            "library_width": self.library_width, "companion_width": self.companion_width,
            "column": self.column, "share": self.share,
            "card_width": self.card_width, "card_height": self.card_height,
            "model": self.model, "orchestrators": self.orchestrators, "usage": self.usage, "last": self.last,
            "favorite_categories": self.favorite_categories, "favorite_works": self.favorite_works, "recent": self.recent,
            "versions": self.versions,
        })
    }

    /// Add to a list of favorites, or take away. Whether it is there now.
    pub fn toggle(list: &mut Vec<String>, key: &str) -> bool {
        let before = list.len();
        list.retain(|k| k != key);
        let added = list.len() == before;
        if added {
            list.push(key.into());
        }
        added
    }

    pub fn load() -> Settings {
        let text = std::fs::read_to_string(path()).unwrap_or_default();
        Settings::from_json(&serde_json::from_str(&text).unwrap_or_default())
    }

    pub fn save(&self) {
        let path = path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = serde_json::to_string_pretty(&self.to_json()).unwrap_or_default();
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("triveni: {}: {e}", path.display());
        }
    }
}

impl Settings {
    /// Note that a text was opened.
    pub fn opened(&mut self, file: &str) {
        self.recent.retain(|f| f != file);
        self.recent.insert(0, file.into());
        self.recent.truncate(100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_favorite_comes_and_goes() {
        let mut list = vec!["x".to_string()];
        assert!(Settings::toggle(&mut list, "y"));
        assert!(!Settings::toggle(&mut list, "x"));
        assert_eq!(list, ["y"]);
    }

    #[test]
    fn settings_survive_a_round_trip_and_bad_values() {
        let s = Settings { devanagari: "Lohit".into(), sanskrit_size: 20.0, versions: [("a".into(), vec!["b".into()])].into(), favorite_works: vec!["a.b".into()], ..Default::default() };
        assert_eq!(Settings::from_json(&s.to_json()), s);
        let old = Settings::from_json(&json!({"other_size": 15.0, "tibetan_size": 18.0}));
        assert_eq!((old.english_size, old.tibetan_size, old.chinese_size), (15.0, 18.0, 15.0));
        assert_eq!(Settings::from_json(&Value::Null), Settings::default());
        assert_eq!(Settings::from_json(&json!({"sanskrit_size": 900})).sanskrit_size, 48.0);
        assert_eq!(Settings::from_json(&json!({"share": 7, "column": -1})).share, SHARE.1);
        assert_eq!(Settings::from_json(&json!({"share": 7, "column": -1})).column, COLUMN.0);
    }

    #[test]
    fn the_last_text_opened_is_first() {
        let mut s = Settings::default();
        ["a", "b", "c", "a"].iter().for_each(|f| s.opened(f));
        assert_eq!(s.recent, ["a", "c", "b"]);
    }
}
