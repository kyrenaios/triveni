//! The palettes, and the style sheet made of one and of the typefaces.

use crate::settings::Settings;

pub struct Palette {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    /// The page, the panes at its sides, and what stands out of them.
    pub page: &'static str,
    pub pane: &'static str,
    pub raised: &'static str,
    pub text: &'static str,
    pub strong: &'static str,
    pub accent: &'static str,
    pub on_accent: &'static str,
    pub second: &'static str,
}

pub const PALETTES: &[Palette] = &[
    Palette { id: "solarized-dark", name: "Solarized Dark", dark: true, page: "#002b36", pane: "#073642", raised: "#0d4452", text: "#a3b1b1", strong: "#fdf6e3", accent: "#2aa198", on_accent: "#002b36", second: "#b58900" },
    Palette { id: "solarized-light", name: "Solarized Light", dark: false, page: "#fdf6e3", pane: "#eee8d5", raised: "#fffbf0", text: "#4f646c", strong: "#073642", accent: "#1f7d76", on_accent: "#fdf6e3", second: "#956f00" },
    Palette { id: "sepia", name: "Sepia", dark: false, page: "#f6ecd9", pane: "#ecdfc6", raised: "#fcf5e8", text: "#4b3a2a", strong: "#2e2116", accent: "#9c4a2f", on_accent: "#fcf5e8", second: "#7a6426" },
    Palette { id: "nord", name: "Nord", dark: true, page: "#2e3440", pane: "#353c4a", raised: "#434c5e", text: "#d8dee9", strong: "#eceff4", accent: "#88c0d0", on_accent: "#2e3440", second: "#ebcb8b" },
    Palette { id: "gruvbox", name: "Gruvbox", dark: true, page: "#282828", pane: "#32302f", raised: "#45403d", text: "#ebdbb2", strong: "#fbf1c7", accent: "#8ec07c", on_accent: "#282828", second: "#fabd2f" },
];

/// Solarized, dark or light as the system is.
pub const FOLLOWING: &str = "solarized";

/// The palette called `id`, on a system that is `dark` or not; none for the
/// system's own colours.
pub fn palette(id: &str, dark: bool) -> Option<&'static Palette> {
    let id = match id {
        FOLLOWING if dark => "solarized-dark",
        FOLLOWING => "solarized-light",
        _ => id,
    };
    PALETTES.iter().find(|p| p.id == id)
}

/// The colour of what is marked in a text, as #rrggbb.
pub fn mark(id: &str, dark: bool) -> &'static str {
    match palette(id, dark) {
        Some(p) => p.second,
        None if dark => "#e5b567",
        None => "#8a5a00",
    }
}

/// The colour of the reader's own marks.
pub fn accent(id: &str, dark: bool) -> &'static str {
    match palette(id, dark) {
        Some(p) => p.accent,
        None if dark => "#78aeed",
        None => "#1c71d8",
    }
}

fn quoted(family: &str) -> String {
    format!("\"{}\"", family.replace(['"', '\\', '\n'], ""))
}

/// The dots per inch of the fonts. GTK 4 applies both GDK_SCALE and the
/// Xft.dpi set for it: a screen described by both gets text twice too big.
/// (GTK 3 had GDK_DPI_SCALE against that, which GTK 4 ignores.)
pub fn font_dpi(xft: f64, scale: Option<&str>) -> f64 {
    let scale = scale.and_then(|s| s.parse::<u32>().ok()).unwrap_or(1).max(1) as f64;
    if xft / scale >= 72.0 { xft / scale } else { xft }
}

/// The style sheet. `tiled`: the window manager draws the borders, square.
/// `dark`: as the system is now.
pub fn css(s: &Settings, tiled: bool, dark: bool) -> String {
    let mut css = String::new();
    let second = match palette(&s.palette, dark) {
        Some(p) => {
            css.push_str(&format!(
                ":root {{
                    --window-bg-color: {page}; --window-fg-color: {text};
                    --view-bg-color: {page}; --view-fg-color: {text};
                    --headerbar-bg-color: {page}; --headerbar-fg-color: {text};
                    --headerbar-backdrop-color: {page};
                    --sidebar-bg-color: {pane}; --sidebar-fg-color: {text};
                    --sidebar-backdrop-color: {pane};
                    --secondary-sidebar-bg-color: {pane}; --secondary-sidebar-fg-color: {text};
                    --secondary-sidebar-backdrop-color: {pane};
                    --card-bg-color: {raised}; --card-fg-color: {text};
                    --dialog-bg-color: {pane}; --dialog-fg-color: {text};
                    --popover-bg-color: {raised}; --popover-fg-color: {text};
                    --accent-bg-color: {accent}; --accent-fg-color: {on}; --accent-color: {accent};
                }}\n",
                page = p.page, pane = p.pane, raised = p.raised, text = p.text,
                accent = p.accent, on = p.on_accent,
            ));
            css.push_str(&format!(".strong {{ color: {}; }}\n", p.strong));
            p.second
        }
        None => "var(--accent-color)",
    };
    css.push_str(&format!(
        ".row {{ padding: {above}px 10px {below}px 10px; }}
        .sanskrit {{ font-family: {roman}; font-size: {ss}pt; line-height: {lead}; }}
        .devanagari {{ font-family: {deva}, {roman}; font-size: {ds}pt; line-height: {dl}; }}
        .en, .wylie {{ font-family: {roman}; font-size: {os}pt; line-height: {lead}; }}
        .bo {{ font-family: {tibetan}, {roman}; font-size: {bs}pt; line-height: {tl:.2}em; }}
        .zh {{ font-family: {chinese}, {roman}; font-size: {cs}pt; line-height: {cl}; }}
        .answer .en {{ font-size: {as_}pt; line-height: 1.35; }}
        .work-title {{ font-family: {roman}; font-size: {ts}pt; letter-spacing: 0.04em; font-weight: normal; }}
        .byline {{ font-family: {roman}; font-style: italic; font-size: {aus}pt; }}
        .summary {{ font-family: {roman}; font-size: {us}pt; line-height: 1.4; opacity: 0.85; }}
        .dictionary .en {{ font-size: {ws}pt; line-height: 1.3; }}
        .dictionary .looked-up {{ font-size: {lu}pt; line-height: 1.2; }}
        .dictionary .bo {{ line-height: 1.7em; }}
        .marker {{ font-family: {roman}; font-size: {ms}pt; color: {second}; font-feature-settings: \"onum\"; opacity: 0.85; }}
        .version-name {{ font-size: {ms}pt; color: {second}; }}
        ",
        roman = quoted(&s.roman), deva = quoted(&s.devanagari), tibetan = quoted(&s.tibetan), chinese = quoted(&s.chinese),
        above = (s.spacing / 2.0).floor(), below = (s.spacing / 2.0).ceil(),
        aus = s.author_size,
        ss = s.sanskrit_size, ds = s.sanskrit_size + 0.5, os = s.english_size, bs = s.tibetan_size, cs = s.chinese_size, lead = s.leading,
        tl = s.leading + 0.75, dl = (s.leading - 0.35).max(0.8), cl = (s.leading + 0.2), as_ = (s.english_size - 1.0).max(9.0),
        ts = s.title_size, us = (s.english_size - 0.5).max(9.0), ws = (s.english_size - 1.5).max(8.0),
        lu = s.sanskrit_size + 3.0, ms = (s.english_size - 3.0).max(7.5),
    ));
    css.push_str(STYLE);
    if tiled {
        css.push_str(TILED);
    }
    if s.square {
        css.push_str(SQUARE);
    }
    css
}

/// No rounding or shadow where the window manager puts its own around: at the
/// window and the menus.
const TILED: &str = "
window, window.csd, window.solid-csd { border-radius: 0; box-shadow: none; outline: none; margin: 0; padding: 0; }
.dictionary-card { border-radius: 0; }
popover > contents, tooltip { border-radius: 0; box-shadow: none; border: 1px solid alpha(currentColor, 0.25); }
popover > arrow { box-shadow: none; }
";

const SQUARE: &str = "
* { border-radius: 0; }
.row, .question, .composer, .swatch, .proposal { border-radius: 0; }
";

const STYLE: &str = "
.dictionary-card { border-radius: 12px; background: var(--popover-bg-color); color: var(--popover-fg-color); border: 1px solid alpha(currentColor, 0.25); box-shadow: 0 4px 18px alpha(black, 0.35); }
.dictionary { padding: 12px 14px; background-image: linear-gradient(135deg, transparent 50%, alpha(currentColor, 0.35) 50%, alpha(currentColor, 0.35) 60%, transparent 60%, transparent 75%, alpha(currentColor, 0.35) 75%, alpha(currentColor, 0.35) 85%, transparent 85%); background-repeat: no-repeat; background-size: 10px 10px; background-position: calc(100% - 3px) calc(100% - 3px); }
.dictionary .parse { font-size: 0.9em; color: var(--accent-color); }
.dictionary .sense { color: var(--accent-color); }
.dictionary .choice { padding: 2px 10px; }
.grip { background: transparent; }
.star { min-width: 26px; min-height: 26px; padding: 0; opacity: 0; transition: opacity 120ms; }
row:hover .star, .star:focus-visible { opacity: 0.55; }
row .star.on, row:hover .star.on { opacity: 1; color: var(--accent-color); }
.shelf { font-size: 0.85em; font-weight: bold; opacity: 0.6; padding: 10px 14px 4px 14px; }
.grip:hover, .grip.dragging { background: linear-gradient(to right, transparent 4px, var(--accent-bg-color) 4px, var(--accent-bg-color) 6px, transparent 6px); }
.row { border-radius: 8px; transition: background 150ms; }
.filter { font-size: 0.85em; }
.pie { color: var(--accent-bg-color); }
.pie.low { color: var(--error-color); }
.filter toggle { padding-left: 6px; padding-right: 6px; }
.names { padding: 4px 0; }
.names .version-name { font-weight: bold; }
.face { padding: 5px 12px; border-radius: 0; font-weight: normal; }
.face.chosen { background: alpha(var(--accent-bg-color), 0.3); }
.row:hover { background: alpha(currentColor, 0.05); }
.row.lit { background: alpha(var(--accent-bg-color), 0.22); }
.row.chosen { background: alpha(var(--accent-bg-color), 0.16); }
.row.noted { background-image: linear-gradient(to right, var(--accent-bg-color) 3px, transparent 3px); border-top-left-radius: 0; border-bottom-left-radius: 0; }
.marker.quiet { opacity: 0; transition: opacity 120ms; }
.row:hover .marker.quiet, .row.chosen .marker.quiet { opacity: 0.6; }
.few { padding: 4px; }
.act { padding: 2px 8px; font-size: 0.9em; }
.proposal { background: alpha(currentColor, 0.05); border-radius: 10px; padding: 8px 10px; }
.saved { color: var(--accent-color); }
.rule { background: alpha(currentColor, 0.18); min-height: 1px; }
.script { font-weight: normal; min-width: 30px; padding: 4px 4px 0 4px; }
.unaligned { opacity: 0.45; font-size: 0.85em; }
.ai { font-size: 0.85em; color: var(--warning-color); }
.credit { font-size: 0.85em; opacity: 0.6; }
.question { background: alpha(var(--accent-bg-color), 0.16); border-radius: 14px 14px 4px 14px; padding: 9px 13px; }
.heading-block { font-weight: bold; margin-top: 6px; }
.quote { border-left: 2px solid var(--accent-color); padding-left: 10px; }
.composer { background: var(--card-bg-color); border-radius: 16px; padding: 10px 10px 8px 14px; box-shadow: 0 1px 4px alpha(black, 0.18); }
.composer textview, .composer textview text { background: transparent; }
.swatch { border-radius: 12px; padding: 12px; min-width: 104px; border: 2px solid transparent; }
.swatch.chosen { border-color: var(--accent-color); }
.sync { font-size: 0.85em; opacity: 0.7; }
.warn { font-size: 0.85em; color: var(--warning-color); }
progressbar.thin trough, progressbar.thin progress { min-height: 3px; }
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solarized_follows_the_system() {
        let s = Settings { palette: FOLLOWING.into(), ..Default::default() };
        for (dark, id) in [(true, "solarized-dark"), (false, "solarized-light")] {
            let same = Settings { palette: id.into(), ..Default::default() };
            assert_eq!(css(&s, true, dark), css(&same, true, !dark), "{id}");
            assert_eq!(mark(FOLLOWING, dark), mark(id, !dark));
        }
    }

    fn luminance(hex: &str) -> f64 {
        let channel = |i: usize| {
            let v = u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_palette_is_readable() {
        for p in PALETTES {
            for back in [p.page, p.pane] {
                assert!(contrast(p.text, back) >= 4.5, "{} text {:.2}", p.id, contrast(p.text, back));
                assert!(contrast(p.accent, back) >= 3.0, "{} accent {:.2}", p.id, contrast(p.accent, back));
                assert!(contrast(p.second, back) >= 3.0, "{} second {:.2}", p.id, contrast(p.second, back));
            }
        }
    }

    #[test]
    fn the_scale_of_the_screen_counts_once() {
        assert_eq!(font_dpi(220.0, Some("2")), 110.0);
        assert_eq!(font_dpi(220.0, None), 220.0);
        assert_eq!(font_dpi(96.0, Some("2")), 96.0);
        assert_eq!(font_dpi(96.0, Some("x")), 96.0);
    }

    #[test]
    fn tibetan_lines_are_apart_whatever_the_typeface() {
        // A bare number would be of the height that the typeface gives itself,
        // from 1.6 to 2.8 times its size
        let css = |leading| css(&Settings { leading, ..Default::default() }, true, true);
        assert!(css(1.3).contains("font-size: 13.5pt; line-height: 2.05em; }\n        .zh"), "{}", css(1.3));
        assert!(css(1.0).contains("line-height: 1.75em;"));
    }

    #[test]
    fn a_family_cannot_break_out_of_the_style_sheet() {
        let s = Settings { roman: "X\"; } * { color: red".into(), ..Default::default() };
        assert!(css(&s, true, true).contains("font-family: \"X; } * { color: red\";"));
    }
}
