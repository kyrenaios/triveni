//! The palette, the typefaces and their sizes.

use super::Ui;
use super::rows::{Margins, Rows};
use adw::prelude::*;
use gtk::pango;
use triveni::settings::{CARD_HEIGHT, CARD_WIDTH, COLUMN, COMPANION, LIBRARY, SHARE, SPACING, Settings};
use triveni::theme::{self, PALETTES};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

/// The typefaces: all, and those of Devanagari, Tibetan and Chinese.
static FACES: OnceLock<[Vec<String>; 4]> = OnceLock::new();

fn faces() -> &'static [Vec<String>; 4] {
    FACES.get_or_init(|| [":", ":charset=915", ":charset=f40", ":lang=zh-tw"].map(families))
}

/// Look for the typefaces before the settings are asked for.
pub fn prepare() {
    std::thread::spawn(faces);
}

/// The families that `pattern` of fontconfig finds. It has an index of the
/// letters: to load thousands of typefaces and look would take minutes.
fn families(pattern: &str) -> Vec<String> {
    let found = std::process::Command::new("fc-list").args([pattern, "family"]).output();
    let mut names: Vec<String> = found
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
        .lines()
        // The first name is of the family, others are of its members
        .filter_map(|l| l.split(',').next())
        .map(|n| n.trim().replace('\\', ""))
        .filter(|n| !n.is_empty() && !n.starts_with('.'))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

fn preview(text: &str, family: &str, size: i32) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build();
    let attributes = pango::AttrList::new();
    let mut font = pango::FontDescription::new();
    font.set_family(family);
    font.set_size(size * pango::SCALE);
    attributes.insert(pango::AttrFontDesc::new(&font));
    label.set_attributes(Some(&attributes));
    label
}

/// A list of typefaces, each showing `sample`; `set` keeps the chosen one.
fn typefaces(ui: &Rc<Ui>, height: i32, names: &'static [String], sample: &'static str, current: &str, set: fn(&mut Settings, String)) -> gtk::Widget {
    let list = Rows::new(Margins::default());
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .min_content_height(height)
        .css_classes(["card"])
        .child(&list)
        .build();
    let at = names.iter().position(|n| n == current);
    let chosen = Rc::new(RefCell::new(current.to_string()));
    let (weak, all) = (Rc::downgrade(ui), list.downgrade());
    // Only those in view are made: some typefaces are of many megabytes
    list.fill(names.len(), (at.unwrap_or(0), if at.is_some() { 100 } else { 0 }), move |i| {
        let name = names[i].clone();
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 1);
        lines.append(&preview(sample, &name, 17));
        lines.append(&gtk::Label::builder().label(&name).xalign(0.0).css_classes(["caption", "dim-label"]).build());
        let face = gtk::Button::builder().child(&lines).css_classes(["flat", "face"]).build();
        if *chosen.borrow() == name {
            face.add_css_class("chosen");
        }
        let (weak, all, chosen) = (weak.clone(), all.clone(), chosen.clone());
        face.connect_clicked(move |face| {
            let (Some(ui), Some(all)) = (weak.upgrade(), all.upgrade()) else { return };
            all.made().iter().for_each(|(_, w)| w.remove_css_class("chosen"));
            face.add_css_class("chosen");
            chosen.replace(name.clone());
            ui.change(|s| set(s, name.clone()));
        });
        face.upcast()
    });
    scroll.upcast()
}

fn group(title: &str, more: &str, child: &impl IsA<gtk::Widget>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).description(more).build();
    group.add(child);
    group
}

fn swatches(ui: &Rc<Ui>) -> gtk::FlowBox {
    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .column_spacing(8)
        .row_spacing(8)
        .max_children_per_line(3)
        .min_children_per_line(2)
        .homogeneous(true)
        .build();
    let following = (theme::FOLLOWING, "Solarized, follow system", None);
    let system = ("system", "Follow system", None);
    for (id, name, palette) in PALETTES.iter().map(|p| (p.id, p.name, Some(p))).chain([following, system]) {
        let face = gtk::Label::builder().use_markup(true).justify(gtk::Justification::Center).build();
        let sample = "<span size=\"18pt\">अ a</span>";
        let button = gtk::Button::builder().child(&face).css_classes(["swatch"]).build();
        match palette {
            Some(p) => {
                face.set_markup(&format!(
                    "<span color=\"{}\">{sample}</span>  <span color=\"{}\">●</span><span color=\"{}\">●</span>\n<span color=\"{}\" size=\"small\">{name}</span>",
                    p.strong, p.accent, p.second, p.text
                ));
                let css = gtk::CssProvider::new();
                css.load_from_string(&format!("button.{id} {{ background: {}; }}", p.page));
                button.add_css_class(id);
                gtk::style_context_add_provider_for_display(&button.display(), &css, gtk::STYLE_PROVIDER_PRIORITY_USER + 1);
            }
            // Both of its palettes, one over the other
            None if id == theme::FOLLOWING => {
                let [dark, light] = [true, false].map(|dark| theme::palette(id, dark).unwrap());
                face.set_markup(&format!(
                    "<span color=\"{}\">{sample}</span>  <span color=\"{}\">●</span><span color=\"{}\">●</span>\n<span color=\"{}\" size=\"small\">{name}</span>",
                    dark.strong, dark.accent, dark.second, light.text
                ));
                let css = gtk::CssProvider::new();
                css.load_from_string(&format!("button.{id} {{ background: linear-gradient(to bottom, {} 62%, {} 62%); }}", dark.page, light.page));
                button.add_css_class(id);
                gtk::style_context_add_provider_for_display(&button.display(), &css, gtk::STYLE_PROVIDER_PRIORITY_USER + 1);
            }
            None => face.set_markup(&format!("{sample}\n<span size=\"small\">{name}</span>")),
        }
        if ui.settings.borrow().palette == id {
            button.add_css_class("chosen");
        }
        let (weak, all) = (Rc::downgrade(ui), flow.downgrade());
        button.connect_clicked(move |button| {
            let (Some(ui), Some(flow)) = (weak.upgrade(), all.upgrade()) else { return };
            let mut child = flow.first_child();
            while let Some(c) = child {
                if let Some(b) = c.first_child() {
                    b.remove_css_class("chosen");
                }
                child = c.next_sibling();
            }
            button.add_css_class("chosen");
            ui.change(|s| s.palette = id.into());
        });
        flow.append(&button);
    }
    flow
}

fn spin(ui: &Rc<Ui>, title: &str, value: f64, (low, high, step): (f64, f64, f64), set: fn(&mut Settings, f64)) -> adw::SpinRow {
    let row = adw::SpinRow::with_range(low, high, step);
    row.set_title(title);
    row.set_digits(if step < 0.5 { 2 } else if step < 1.0 { 1 } else { 0 });
    row.set_value(value);
    let weak = Rc::downgrade(ui);
    row.connect_value_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            let value = row.value();
            ui.change(|s| set(s, value));
        }
    });
    row
}

/// All the families, to pick one from by typing.
fn family(ui: &Rc<Ui>, title: &str, names: &'static [String], current: &str, set: fn(&mut Settings, String)) -> adw::ComboRow {
    let list: Vec<&str> = names.iter().map(String::as_str).collect();
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(&list))
        .expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string"))
        .enable_search(true)
        .search_match_mode(gtk::StringFilterMatchMode::Substring)
        .build();
    let at = names.iter().position(|n| n == current);
    row.set_selected(at.map_or(gtk::INVALID_LIST_POSITION, |i| i as u32));
    let weak = Rc::downgrade(ui);
    row.connect_selected_notify(move |row| {
        if let (Some(ui), Some(name)) = (weak.upgrade(), names.get(row.selected() as usize)) {
            ui.change(|s| set(s, name.clone()));
        }
    });
    row
}

pub fn show(ui: &Rc<Ui>) {
    let s = ui.settings.borrow().clone();

    // As large as the window allows; in a wide one the typefaces are beside the rest
    let (width, height) = (ui.window.width(), ui.window.height());
    let wide = width >= 1000;
    let content_width = if wide { (width * 4 / 5).min(1240) } else { (width * 9 / 10).min(640) };
    let content_height = (height * 9 / 10).min(1500);
    // Two lists, their headings, and the bar
    let list = if wide { ((content_height - 260) / 2).max(270) } else { 270 };

    let names = &faces()[0];
    let page = adw::PreferencesPage::new();
    let beside = if wide { adw::PreferencesPage::new() } else { page.clone() };
    page.add(&group("Colours", "", &swatches(ui)));
    let interface = adw::PreferencesGroup::builder().title("Interface").build();
    interface.add(&family(ui, "Typeface", names, &s.ui, |s, v| s.ui = v));
    interface.add(&spin(ui, "Size", s.ui_size, (6.0, 24.0, 0.5), |s, v| s.ui_size = v));
    let square = adw::SwitchRow::builder().title("Square corners").active(s.square).build();
    let weak = Rc::downgrade(ui);
    square.connect_active_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            ui.change(|s| s.square = row.is_active());
        }
    });
    interface.add(&square);
    page.add(&interface);
    beside.add(&group("Devanagari", "", &typefaces(ui, list, &faces()[1], "धर्मक्षेत्रे कुरुक्षेत्रे", &s.devanagari, |s, v| s.devanagari = v)));
    let text = adw::PreferencesGroup::builder().title("Text").build();
    for (title, on, set) in [
        ("Sanskrit in Devanagari", s.in_devanagari, (|s, v| s.in_devanagari = v) as fn(&mut Settings, bool)),
        ("Sandhi added by AI where the edition leaves it out", s.own_sandhi, |s, v| s.own_sandhi = v),
        ("Title in Devanagari; a click on the title changes it too", s.title_in_devanagari, |s, v| s.title_in_devanagari = v),
        ("Author in Devanagari, in the genitive; a click on the name changes it too", s.author_in_devanagari, |s, v| s.author_in_devanagari = v),
        ("Tibetan in Wylie’s Roman letters, in the size of the English", s.in_wylie, |s, v| s.in_wylie = v),
    ] {
        let row = adw::SwitchRow::builder().title(title).active(on).build();
        let weak = Rc::downgrade(ui);
        row.connect_active_notify(move |row| {
            if let Some(ui) = weak.upgrade() {
                ui.change(|s| set(s, row.is_active()));
            }
        });
        text.add(&row);
    }
    text.add(&family(ui, "Title and author", &faces()[1], &s.title_face, |s, v| s.title_face = v));
    text.add(&family(ui, "Roman letters", names, &s.roman, |s, v| s.roman = v));
    text.add(&spin(ui, "Sanskrit size", s.sanskrit_size, (6.0, 40.0, 0.5), |s, v| s.sanskrit_size = v));
    text.add(&spin(ui, "English size", s.english_size, (6.0, 40.0, 0.5), |s, v| s.english_size = v));
    text.add(&spin(ui, "Title size", s.title_size, (6.0, 100.0, 0.5), |s, v| s.title_size = v));
    text.add(&spin(ui, "Author size", s.author_size, (6.0, 60.0, 0.5), |s, v| s.author_size = v));
    text.add(&spin(ui, "Tibetan size", s.tibetan_size, (6.0, 40.0, 0.5), |s, v| s.tibetan_size = v));
    text.add(&spin(ui, "Chinese size", s.chinese_size, (6.0, 40.0, 0.5), |s, v| s.chinese_size = v));
    text.add(&spin(ui, "Line spacing", s.leading, (1.0, 2.5, 0.05), |s, v| s.leading = v));
    text.add(&spin(ui, "Space between passages", s.spacing, (SPACING.0, SPACING.1, 2.0), |s, v| s.spacing = v));
    page.add(&text);
    let widths = adw::PreferencesGroup::builder().title("Widths").description("Or drag the edges of the panes and of the text").build();
    widths.add(&spin(ui, "Library", s.library_width, (LIBRARY.0, LIBRARY.1, 10.0), |s, v| s.library_width = v));
    widths.add(&spin(ui, "Ask, and about the text", s.companion_width, (COMPANION.0, COMPANION.1, 10.0), |s, v| s.companion_width = v));
    widths.add(&spin(ui, "Text", s.column, (COLUMN.0, COLUMN.1, 20.0), |s, v| s.column = v));
    widths.add(&spin(ui, "Share of the Sanskrit, %", s.share * 100.0, (SHARE.0 * 100.0, SHARE.1 * 100.0, 1.0), |s, v| s.share = v / 100.0));
    page.add(&widths);
    let card = adw::PreferencesGroup::builder().title("Dictionary card").description("Or drag its edges and corners").build();
    card.add(&spin(ui, "Width", s.card_width, (CARD_WIDTH.0, CARD_WIDTH.1, 20.0), |s, v| s.card_width = v));
    card.add(&spin(ui, "Height, at most", s.card_height, (CARD_HEIGHT.0, CARD_HEIGHT.1, 20.0), |s, v| s.card_height = v));
    page.add(&card);
    beside.add(&group("Tibetan", "", &typefaces(ui, list, &faces()[2], "སངས་རྒྱས་ཀྱི་བཀའ", &s.tibetan, |s, v| s.tibetan = v)));
    beside.add(&group("Chinese", "", &typefaces(ui, list, &faces()[3], "如是我聞一時佛在", &s.chinese, |s, v| s.chinese = v)));

    let ai = adw::PreferencesGroup::builder().title("AI").description("The models are those agy offers, asked at each start").build();
    let orchestrators = adw::SwitchRow::builder()
        .title("Hide orchestrator models")
        .subtitle("They direct other agents: slow for a question on a passage")
        .active(!s.orchestrators)
        .build();
    let weak = Rc::downgrade(ui);
    orchestrators.connect_active_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            ui.change(|s| s.orchestrators = !row.is_active());
            super::ask::offer_models(&ui);
        }
    });
    ai.add(&orchestrators);
    let usage = adw::SwitchRow::builder()
        .title("Show usage beside the question")
        .subtitle("What is used of the 5-hour and the weekly limit of the chosen model")
        .active(s.usage)
        .build();
    let weak = Rc::downgrade(ui);
    usage.connect_active_notify(move |row| {
        if let Some(ui) = weak.upgrade() {
            ui.change(|s| s.usage = row.is_active());
            super::ask::show_usage(&ui);
        }
    });
    ai.add(&usage);
    page.add(&ai);

    let bars = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    let about = gtk::Button::builder().label("About").css_classes(["flat"]).tooltip_text("About Triveṇī").build();
    let weak = Rc::downgrade(ui);
    about.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            super::about::show(&ui);
        }
    });
    let help = gtk::Button::builder().label("Help").css_classes(["flat"]).tooltip_text("How to use it, its sources, and what is by AI (F1)").action_name("win.help").build();
    header.pack_start(&help);
    header.pack_start(&about);
    bars.add_top_bar(&header);
    if wide {
        let both = gtk::Box::builder().homogeneous(true).build();
        both.append(&page);
        both.append(&beside);
        bars.set_content(Some(&both));
    } else {
        bars.set_content(Some(&page));
    }
    adw::Dialog::builder().title("Settings").content_width(content_width).content_height(content_height).child(&bars).build().present(Some(&ui.window));
}
