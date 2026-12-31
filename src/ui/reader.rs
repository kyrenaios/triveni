//! The text: the Sanskrit and the versions shown, row by row.

use super::rows::{Margins, Rows};
use super::sides::{GAP, NUMBER, Sides, Way, bands, order, widths};
use super::{Ui, grip};
use adw::prelude::*;
use gtk::glib;
use std::ops::Range;
use triveni::markup::{self, escape};
use triveni::notes::{self, Place, Spot};
use triveni::script;
use triveni::settings::{COLUMN, SHARE};
use triveni::store::{Cell, Mark, Page};
use triveni::theme;
use std::cell::{Cell as Held, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

pub struct Reader {
    pub view: adw::ToolbarView,
    pub passages: gtk::DropDown,
    stack: gtk::Stack,
    status: adw::StatusPage,
    scroll: gtk::ScrolledWindow,
    rows: Rows,
    /// The names of the versions, over their columns.
    names: gtk::Box,
    names_clamp: adw::Clamp,
    names_sides: Sides,
    over: gtk::Overlay,
    /// At the left and right of the text, and after the Sanskrit.
    grips: [gtk::Box; 3],
    share: Held<f64>,
    /// The rows made so far, by their numbers.
    lines: RefCell<BTreeMap<usize, Line>>,
    /// How the cells of a row lie.
    way: Rc<Held<Way>>,
    narrow: Held<bool>,
    /// How many cells a row has, with the Sanskrit, and how many are on top.
    cells: Rc<Held<(usize, usize)>>,
    /// The least width of a column, by the size of its letters.
    least: Held<i32>,
    versions: gtk::Popover,
    /// The text whose pages are in the drop-down.
    listed: RefCell<String>,
    filling: Held<bool>,
    /// The row whose number was clicked last without Shift.
    from: Held<Option<usize>>,
}

/// A row of the text on the screen.
struct Line {
    row: gtk::Box,
    sides: Sides,
    texts: Vec<Shown>,
}

/// The Sanskrit or a version in a row.
struct Shown {
    label: gtk::Label,
    /// The name of the version; empty for the Sanskrit.
    side: String,
    /// The name of another hand that this is of.
    by: &'static str,
    markup: String,
    /// The reader's underlines, in the characters of the markup, and their
    /// notes.
    marks: RefCell<Vec<(Range<usize>, i64)>>,
    looks: RefCell<Vec<(Range<usize>, markup::Style)>>,
}

impl Shown {
    /// Its markup with all that lies over it. `named`: without columns, each
    /// says what it is.
    fn markup(&self, named: bool) -> String {
        let name = |n: &str| if n.is_empty() { String::new() } else { format!("<span size=\"70%\" alpha=\"60%\">{}  </span>", escape(n)) };
        format!("{}{}{}", name(if named { &self.side } else { "" }), name(self.by), markup::over(&self.markup, &self.looks.borrow()))
    }
}

/// What stands before the text in a row (margins and number), and after it.
const BEFORE: i32 = 18 + 10 + NUMBER.0 + NUMBER.1;
const AFTER: i32 = 18 + 10;

/// Where the strips to drag go: across a window of this width, where is the
/// text, and where does the Sanskrit end.
fn places(width: i32, column: i32, share: f64, columns: usize) -> (i32, i32, i32) {
    let column = column.min(width);
    let left = (width - column) / 2;
    let middle = left + BEFORE + widths(column - BEFORE - AFTER, columns, Some(share)).first().copied().unwrap_or(0) + GAP / 2;
    (left, left + column, middle)
}

fn button(icon: &str, tip: &str, action: &str) -> gtk::Button {
    gtk::Button::builder().icon_name(icon).tooltip_text(tip).action_name(action).build()
}

impl Reader {
    pub fn new() -> Reader {
        let rows = Rows::new(Margins { top: 28, bottom: 56, side: 18 });
        let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).focusable(true).child(&rows).build();
        let over = gtk::Overlay::builder().child(&scroll).build();
        let grips = ["Drag to resize the text; double-click to reset", "Drag to resize the text; double-click to reset", "Drag to share the width; double-click to reset"].map(grip::grip);
        grips.iter().for_each(|g| over.add_overlay(g));
        let (way, cells) = (Rc::new(Held::new(Way::Stacked)), Rc::new(Held::new((1usize, 0usize))));
        over.connect_get_child_position({
            let (grips, way, rows, cells) = (grips.clone(), way.clone(), rows.clone(), cells.clone());
            move |over, child| {
                let share = if let Way::Beside(share) = way.get() { share } else { 0.5 };
                let (left, right, middle) = places(over.width(), rows.most(), share, cells.get().0);
                let at = grips.iter().position(|g| g == child)?;
                let x = match at {
                    0 => left + 2,
                    1 => right - grip::WIDTH - 2,
                    _ if cells.get().0 < 2 || !matches!(way.get(), Way::Beside(_)) => return Some(gtk::gdk::Rectangle::new(-100, 0, grip::WIDTH, 1)),
                    _ => middle - grip::WIDTH / 2,
                };
                Some(gtk::gdk::Rectangle::new(x, 0, grip::WIDTH, over.height()))
            }
        });
        let names_sides = Sides::new(false);
        let names = gtk::Box::builder().css_classes(["names"]).margin_start(BEFORE).margin_end(AFTER).build();
        names.set_layout_manager(Some(names_sides.clone()));
        let names_clamp = adw::Clamp::builder().unit(adw::LengthUnit::Px).child(&names).build();
        let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
        over.set_vexpand(true);
        text.append(&names_clamp);
        text.append(&over);
        let status = adw::StatusPage::new();
        let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).build();
        stack.add_named(&text, Some("text"));
        stack.add_named(&status, Some("say"));

        let passages = gtk::DropDown::builder()
            .enable_search(true)
            .search_match_mode(gtk::StringFilterMatchMode::Prefix)
            .expression(gtk::PropertyExpression::new(
                gtk::StringObject::static_type(),
                gtk::Expression::NONE,
                "string",
            ))
            .tooltip_text("Passage")
            .css_classes(["flat"])
            .build();
        let middle = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        middle.append(&button("go-previous-symbolic", "Previous passage (Alt+Left)", "win.previous"));
        middle.append(&passages);
        middle.append(&button("go-next-symbolic", "Next passage (Alt+Right)", "win.next"));
        let header = adw::HeaderBar::builder().title_widget(&middle).show_end_title_buttons(super::buttons()).build();
        header.pack_start(&button("sidebar-show-symbolic", "Library (F9)", "win.library"));
        let versions = gtk::Popover::new();
        let menu = gtk::MenuButton::builder().label("Versions").popover(&versions).tooltip_text("Which versions to show").css_classes(["flat"]).build();
        header.pack_start(&menu);
        header.pack_end(&button("sidebar-show-right-symbolic", "Ask, and about the text (F10)", "win.companion"));
        // One letter each, of the script that it turns to or from
        let script = button("", "Sanskrit in Devanagari or Roman letters (Ctrl+D)", "win.script");
        script.set_label("अ");
        script.set_css_classes(&["flat", "script"]);
        let wylie = button("", "Tibetan in its own letters or in Wylie’s (Ctrl+T)", "win.wylie");
        wylie.set_label("ཀ");
        wylie.set_css_classes(&["flat", "script"]);
        header.pack_end(&button("emblem-system-symbolic", "Settings (Ctrl+,)", "win.appearance"));
        header.pack_end(&wylie);
        header.pack_end(&script);
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&stack));
        Reader {
            view,
            passages,
            stack,
            status,
            scroll,
            rows,
            names,
            names_clamp,
            names_sides,
            over,
            grips,
            share: Held::new(0.5),
            lines: RefCell::default(),
            way,
            narrow: Held::new(false),
            cells,
            least: Held::new(170),
            versions,
            listed: RefCell::default(),
            filling: Held::new(false),
            from: Held::new(None),
        }
    }

    pub fn stack_sides(&self, stacked: bool) {
        self.narrow.set(stacked);
        self.arrange_all();
    }

    /// Set the width of the text, the share of it for the original, and the
    /// size of the letters.
    pub fn resize(&self, column: f64, share: f64, size: f64) {
        self.rows.set_most(column as i32);
        self.names_clamp.set_maximum_size(column as i32);
        self.names_clamp.set_tightening_threshold(column as i32);
        self.share.set(share);
        self.least.set((size * 12.5) as i32);
        self.arrange_all();
    }

    /// Put the cells side by side if they have the room, or stacked.
    fn arrange_all(&self) {
        let (n, top) = self.cells.get();
        let width = self.rows.most().min(match self.over.width() {
            0 => i32::MAX,
            width => width,
        });
        let wanted = if top > 0 { Way::OnTop(top) } else { Way::Beside(self.share.get()) };
        let least = bands(width - BEFORE - AFTER, n, wanted).into_iter().flatten().min().unwrap_or(0);
        let way = if n > 1 && (self.narrow.get() || least < self.least.get()) { Way::Stacked } else { wanted };
        self.way.set(way);
        self.lines.borrow().values().for_each(|l| self.arrange(l));
        self.names.set_visible(n > 1 && way != Way::Stacked);
        self.names_sides.set(way);
        self.over.queue_allocate();
    }

    /// Lay out the cells of a row as they now are to be.
    fn arrange(&self, line: &Line) {
        let stacked = self.way.get() == Way::Stacked;
        line.sides.set(self.way.get());
        if line.row.has_css_class("stacked") != stacked {
            if stacked { line.row.add_css_class("stacked") } else { line.row.remove_css_class("stacked") }
        }
        for text in &line.texts {
            let markup = text.markup(stacked);
            if text.label.label() != markup {
                text.label.set_markup(&markup);
            }
        }
    }

    /// Give the text the focus, for the keyboard to scroll it.
    pub fn focus(&self) {
        self.scroll.grab_focus();
    }

    pub fn say(&self, title: &str, more: &str) {
        self.status.set_title(title);
        self.status.set_description(Some(&escape(more)));
        self.stack.set_visible_child_name("say");
    }

    /// Light up the rows chosen by their numbers.
    pub fn choose(&self, spot: Option<&Spot>) {
        for (&i, line) in self.lines.borrow().iter() {
            if spot.is_some_and(|s| s.lines > 0 && s.has_row(i)) { line.row.add_css_class("chosen") } else { line.row.remove_css_class("chosen") }
        }
    }

    /// Scroll to a row and light it up for a while.
    pub fn light(&self, index: usize) {
        self.rows.show_row(index + 1);
        let Some(row) = self.rows.row(index + 1) else { return };
        self.lines.borrow().values().for_each(|l| l.row.remove_css_class("lit"));
        row.add_css_class("lit");
        glib::timeout_add_local_once(Duration::from_secs(4), move || row.remove_css_class("lit"));
    }
}

pub fn connect(ui: &Rc<Ui>) {
    // Stack the columns, or not, as the pane changes its width
    let weak = Rc::downgrade(ui);
    ui.reader.scroll.hadjustment().connect_page_size_notify(move |_| {
        let weak = weak.clone();
        glib::idle_add_local_once(move || {
            if let Some(ui) = weak.upgrade() {
                ui.reader.arrange_all();
            }
        });
    });
    // The dictionary points to a word that scrolling moves away
    let weak = Rc::downgrade(ui);
    ui.reader.scroll.vadjustment().connect_value_changed(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.popup.hide();
        }
    });
    // Where the pointer is across the text, from the middle of its pane
    fn off(ui: &Ui, x: f64) -> Option<f64> {
        let over = &ui.reader.over;
        let at = ui.window.compute_point(over, &gtk::graphene::Point::new(x as f32, 0.0))?;
        Some(at.x() as f64 - over.width() as f64 / 2.0)
    }
    let edge = |ui: &Ui, s: &mut triveni::settings::Settings, x: f64| {
        if let Some(off) = off(ui, x) {
            // No wider than the pane, or dragging back would do nothing at first
            let most = COLUMN.1.min(ui.reader.over.width() as f64).max(COLUMN.0);
            s.column = (2.0 * off.abs() + 14.0).clamp(COLUMN.0, most).round();
        }
    };
    let [left, right, middle] = &ui.reader.grips;
    for side in [left, right] {
        grip::connect(ui, side, edge, |s, d| s.column = d.column);
    }
    grip::connect(
        ui,
        middle,
        |ui, s, x| {
            let width = ui.reader.over.width();
            let column = ui.reader.rows.most().min(width);
            if let Some(off) = off(ui, x) {
                let from = (BEFORE + GAP / 2 - column / 2) as f64;
                let gaps = GAP * (ui.reader.cells.get().0 as i32 - 1);
                s.share = ((off - from) / (column - BEFORE - AFTER - gaps).max(1) as f64).clamp(SHARE.0, SHARE.1);
            }
        },
        |s, d| s.share = d.share,
    );
    let weak = Rc::downgrade(ui);
    ui.reader.passages.connect_selected_notify(move |d| {
        let Some(ui) = weak.upgrade() else { return };
        if ui.reader.filling.get() {
            return;
        }
        let place = format!("{}/{}", ui.reader.listed.borrow(), d.selected());
        ui.go(&place);
    });
}

/// List the pages of the text, with this one selected.
pub fn show_passages(ui: &Rc<Ui>, page: &Page) {
    let reader = &ui.reader;
    reader.filling.set(true);
    if *reader.listed.borrow() != page.work.file {
        let list = ui.store.labels(page.work.id).unwrap_or_default();
        let names: Vec<&str> = list.iter().map(String::as_str).collect();
        reader.passages.set_model(Some(&gtk::StringList::new(&names)));
        reader.listed.replace(page.work.file.clone());
    }
    reader.passages.set_selected(page.n as u32);
    reader.filling.set(false);
}

/// The versions of the page that are shown, in their order.
pub fn shown(ui: &Ui, page: &Page) -> Vec<usize> {
    let settings = ui.settings.borrow();
    let names = settings.versions.get(&page.work.file).cloned().unwrap_or_else(|| page.first_choice());
    (0..page.versions.len()).filter(|&i| names.contains(&page.versions[i].name)).collect()
}

/// Fill the menu of the versions.
fn offer_versions(ui: &Rc<Ui>, page: &Rc<Page>) {
    let list = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).build();
    let on = shown(ui, page);
    list.append(&label("On top", &["heading"]));
    let top = adw::ToggleGroup::new();
    for (name, title, tip) in [("", "None", "All side by side"), ("sa", "Sanskrit", ""), ("en", "English", ""), ("bo", "Tibetan", ""), ("zh", "Chinese", "")] {
        let here = name.is_empty() || name == "sa" || page.versions.iter().any(|v| v.lang == name);
        top.add(adw::Toggle::builder().name(name).label(title).tooltip(tip).enabled(here).build());
    }
    top.set_active_name(Some(&ui.settings.borrow().on_top));
    let weak = Rc::downgrade(ui);
    top.connect_active_name_notify(move |t| {
        if let (Some(ui), Some(name)) = (weak.upgrade(), t.active_name()) {
            ui.change(|s| s.on_top = name.into());
        }
    });
    list.append(&top);
    list.append(&gtk::Separator::builder().margin_top(6).margin_bottom(6).build());
    if page.versions.is_empty() {
        list.append(&label("There is only the Sanskrit here.", &["dim-label"]));
    }
    for (i, v) in page.versions.iter().enumerate() {
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 0);
        lines.append(&label(&format!("{} · {:.0}%", v.name, v.filled * 100.0), &[]));
        let by = if v.kind.is_ai() { format!("AI, {}", v.by) } else { v.by.clone() };
        if !by.is_empty() {
            let by = label(&by, &["caption", "dim-label"]);
            by.set_max_width_chars(44);
            lines.append(&by);
        }
        let check = gtk::CheckButton::builder().child(&lines).active(on.contains(&i)).tooltip_text("The share of the rows it is aligned with").build();
        let (weak, page) = (Rc::downgrade(ui), page.clone());
        check.connect_toggled(move |c| {
            let Some(ui) = weak.upgrade() else { return };
            let mut now = shown(&ui, &page);
            now.retain(|&n| n != i);
            if c.is_active() {
                now.push(i);
            }
            let names = now.into_iter().map(|n| page.versions[n].name.clone()).collect();
            ui.settings.borrow_mut().versions.insert(page.work.file.clone(), names);
            ui.settings.borrow().save();
            rewrite(&ui);
        });
        list.append(&check);
    }
    ui.reader.versions.set_child(Some(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).propagate_natural_width(true).max_content_height(560).child(&list).build()));
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .css_classes(classes.to_vec())
        .build()
}

/// The classes of the label of a cell, and the name before what is of another
/// hand than the version.
fn cell(cell: &Cell, lang: &str, wylie: bool) -> (Vec<&'static str>, &'static str) {
    let class = match lang {
        "bo" if wylie => "wylie",
        "bo" => "bo",
        "zh" => "zh",
        _ => "en",
    };
    match cell {
        Cell::Above | Cell::Unaligned => (vec!["unaligned"], ""),
        Cell::Nexus(_) => (vec![class], "DharmaNexus"),
        _ => (vec![class], ""),
    }
}

/// A quotation of the text or of a version, for a note.
pub fn quoted(ui: &Ui, page: &Page, side: &str, quote: &str) -> gtk::Label {
    let devanagari = ui.settings.borrow().in_devanagari;
    if side.is_empty() {
        return label(&script::written(quote, devanagari).0, &[if devanagari { "devanagari" } else { "sanskrit" }, "strong"]);
    }
    let lang = page.versions.iter().find(|v| v.name == side).map_or("en", |v| &v.lang);
    label(quote, &[cell(&Cell::Text(String::new()), lang, false).0[0], "strong"])
}

/// The words at these places that `chosen` touches, by their numbers.
pub fn touched(words: &[Range<usize>], chosen: &Range<usize>) -> Option<Range<usize>> {
    let meets = |w: &Range<usize>| w.start < chosen.end && chosen.start < w.end;
    // A letter that two words share does not choose both of them
    let own = |i: usize| {
        let before = if i > 0 { words[i - 1].end } else { 0 };
        let after = words.get(i + 1).map_or(usize::MAX, |w| w.start);
        words[i].start.max(before)..words[i].end.min(after)
    };
    let all: Vec<usize> = (0..words.len()).filter(|&i| meets(&words[i])).collect();
    let mut hit = all.iter().filter(|&&i| own(i).is_empty() || meets(&own(i))).peekable();
    let hit: Vec<usize> = if hit.peek().is_some() { hit.copied().collect() } else { all };
    Some(*hit.first()?..hit.last()? + 1)
}

/// From characters of one form of a text to those of another that has the
/// same words, by the places of the words.
fn across(from: &[Range<usize>], to: &[Range<usize>], chosen: &Range<usize>) -> Option<Range<usize>> {
    let words = touched(from, chosen)?;
    Some(to.get(words.start)?.start..to.get(words.end - 1)?.end)
}

/// The characters of the text of a row that are at these on the screen.
fn in_text(ui: &Ui, shown: &gtk::Label, row: usize, side: &str, chosen: Range<usize>) -> Option<Range<usize>> {
    let page = ui.page.borrow().clone()?;
    let text = notes::text(&page, row, side);
    let shown = shown.text();
    if side.is_empty() {
        // A word, whatever of it was chosen
        let point = if chosen.is_empty() { chosen.start..chosen.start + 1 } else { chosen };
        let (_, places) = script::written(&page.rows[row].text, ui.settings.borrow().in_devanagari);
        return across(&places, &markup::word_ranges(&text), &point);
    }
    if !shown.ends_with(&text) || text.is_empty() {
        return None;
    }
    // Its name may stand before it
    let before = shown.chars().count() - text.chars().count();
    Some(chosen.start.checked_sub(before).unwrap_or(0)..chosen.end.saturating_sub(before))
}

/// What is selected in the label of a row, to underline.
pub fn chosen(ui: &Ui, shown: &gtk::Label, row: usize, side: &str) -> Option<Spot> {
    let (a, b) = shown.selection_bounds().filter(|(a, b)| a != b)?;
    let page = ui.page.borrow().clone()?;
    match in_text(ui, shown, row, side, a.min(b) as usize..a.max(b) as usize) {
        Some(words) => notes::words(&page, row, side, words),
        // Tibetan in Wylie's letters: the row
        None if !notes::text(&page, row, side).is_empty() => Some(Spot::lines(row, row)),
        None => None,
    }
}

/// The number shown in the margin: of verses, the last part of it but for the
/// first row.
fn margin(page: &Page, index: usize) -> String {
    let whole = &page.rows[index].reference;
    if page.verse && index > 0 { whole.rsplit('.').next().unwrap_or(whole).into() } else { whole.clone() }
}

/// Show the page again as it is now chosen, at the same place.
pub fn rewrite(ui: &Rc<Ui>) {
    let Some(page) = ui.page.borrow().clone() else { return };
    offer_versions(ui, &page);
    fill(ui, &page, ui.reader.rows.anchor());
}

pub fn show(ui: &Rc<Ui>, page: &Rc<Page>) {
    offer_versions(ui, page);
    fill(ui, page, (0, i32::MAX / 4));
    ui.reader.stack.set_visible_child_name("text");
    // For the keyboard to scroll, and no cursor in the text
    ui.reader.scroll.grab_focus();
}

/// Fill the text with the page; the row `at.0` is to be at `at.1`.
fn fill(ui: &Rc<Ui>, page: &Rc<Page>, at: (usize, i32)) {
    let reader = &ui.reader;
    let versions = shown(ui, page);
    let langs: Vec<&str> = std::iter::once("sa").chain(versions.iter().map(|&v| page.versions[v].lang.as_str())).collect();
    let (order, top) = order(&ui.settings.borrow().on_top, &langs);
    // Of each cell, the number of its version; none for the Sanskrit
    let cells: Vec<Option<usize>> = order.into_iter().map(|i| i.checked_sub(1).map(|i| versions[i])).collect();
    while let Some(child) = reader.names.first_child() {
        reader.names.remove(&child);
    }
    for cell in &cells {
        let name = match cell.map(|v| &page.versions[v]) {
            None => label("Sanskrit", &["version-name"]),
            Some(v) => {
                let name = label(&if v.kind.is_ai() { format!("{} · AI", v.name) } else { v.name.clone() }, &["version-name"]);
                name.set_tooltip_text(Some(v.by.as_str()).filter(|b| !b.is_empty()));
                name
            }
        };
        reader.names.append(&name);
    }
    reader.cells.set((cells.len(), top));
    reader.lines.borrow_mut().clear();
    reader.from.set(None);
    reader.arrange_all();
    let (weak, page) = (Rc::downgrade(ui), page.clone());
    reader.rows.fill(page.rows.len() + 1, at, move |i| match weak.upgrade() {
        Some(ui) if i > 0 => row(&ui, &page, i - 1, &cells).upcast(),
        Some(ui) => heading(&ui, &page).upcast(),
        None => gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
    });
}

/// The title of the text or its author, in Devanagari if `on`; a click
/// changes the script by `turn`.
fn name(ui: &Rc<Ui>, text: &str, classes: &[&str], on: bool, pieces: fn(&str) -> Vec<(String, bool)>, turn: fn(&mut triveni::settings::Settings)) -> gtk::Label {
    let shown = label(text, classes);
    if on {
        let face = escape(&ui.settings.borrow().title_face);
        // Spacing between the letters would tear the line above them
        let piece = |(piece, sanskrit): (String, bool)| match sanskrit {
            true => format!("<span face=\"{face}\" style=\"normal\" letter_spacing=\"0\">{}</span>", escape(&piece).replace('–', "\u{2060}–\u{2060}")),
            false => escape(&piece),
        };
        shown.set_markup(&pieces(text).into_iter().map(piece).collect::<String>());
    }
    shown.set_tooltip_text(Some(if on { "Show in Roman letters" } else { "Show in Devanagari" }));
    // Over the whole width: centred by itself, it gets a width that is a little
    // too small for its spaced letters, and breaks the last one off
    shown.set_cursor_from_name(Some("pointer"));
    let click = gtk::GestureClick::new();
    let weak = Rc::downgrade(ui);
    click.connect_released(move |_, _, _, _| {
        let weak = weak.clone();
        // Not while the label, which goes, is at work
        gtk::glib::idle_add_local_once(move || {
            if let Some(ui) = weak.upgrade() {
                ui.change(turn);
            }
        });
    });
    shown.add_controller(click);
    shown
}

/// What stands over the text.
fn heading(ui: &Rc<Ui>, page: &Page) -> gtk::Box {
    let all = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let add = |w: &gtk::Label, top: i32| {
        w.set_xalign(0.5);
        w.set_justify(gtk::Justification::Center);
        w.set_margin_top(top);
        all.append(w);
    };
    let (title, author) = (ui.settings.borrow().title_in_devanagari, ui.settings.borrow().author_in_devanagari);
    if !page.work.author.is_empty() {
        add(&name(ui, &page.work.author, &["byline"], author, triveni::script::authors, |s| s.author_in_devanagari = !s.author_in_devanagari), 0);
    }
    add(&name(ui, &page.work.title, &["work-title", "strong"], title, triveni::script::title, |s| s.title_in_devanagari = !s.title_in_devanagari), 2);
    add(&label(&page.label, &["marker"]), 4);
    let summary = page.about["summary"].as_str().unwrap_or_default();
    if page.n == 0 && !summary.is_empty() {
        // The rest is in the pane at the side
        let summary = label(summary, &["summary"]);
        summary.set_ellipsize(gtk::pango::EllipsizeMode::End);
        summary.set_lines(3);
        summary.set_max_width_chars(80);
        summary.set_halign(gtk::Align::Center);
        add(&summary, 14);
    }
    all.append(&gtk::Box::builder().css_classes(["rule"]).margin_top(20).margin_bottom(16).halign(gtk::Align::Center).width_request(120).build());
    all
}

/// Lay the marks of the edition and those of the reader over a row.
fn dress(ui: &Ui, page: &Page, i: usize, line: &Line) {
    let palette = ui.settings.borrow().palette.clone();
    let devanagari = ui.settings.borrow().in_devanagari;
    let dark = adw::StyleManager::default().is_dark();
    let (second, accent) = (theme::mark(&palette, dark), theme::accent(&palette, dark));
    let here = ui.desk.here.borrow();
    let spots = || here.iter().filter_map(|(n, p)| if let Place::At(s) = p { Some((n, s)) } else { None });
    let mut whole = spots().any(|(_, s)| s.lines > 0 && s.has_row(i));
    for text in &line.texts {
        let shown = markup::plain(&text.markup);
        let places = if text.side.is_empty() { script::written(&page.rows[i].text, devanagari).1 } else { Vec::new() };
        let mut looks: Vec<(Range<usize>, markup::Style)> = Vec::new();
        let mut marks = Vec::new();
        for (note, spot) in spots().filter(|(_, s)| s.lines == 0 && s.row == i && s.side == text.side) {
            let own = notes::text(page, i, &text.side);
            let range = if text.side.is_empty() { across(&markup::word_ranges(&own), &places, &spot.words) } else { (own == shown).then(|| spot.words.clone()) };
            let Some(range) = range else {
                whole = true;
                continue;
            };
            let mut look: markup::Style = vec![("underline", "single".into()), ("underline_color", accent.into())];
            if !note.body.is_empty() {
                look.extend([("background", accent.into()), ("background_alpha", "18%".into())]);
            }
            looks.push((range.clone(), look));
            marks.push((range, note.id));
        }
        if text.side.is_empty() {
            for (n, mark) in &page.rows[i].marks {
                let look: markup::Style = match mark {
                    Mark::Added => vec![("foreground", second.into())],
                    Mark::Varies => vec![("underline", "single".into()), ("underline_color", second.into())],
                };
                looks.extend(places.get(*n).map(|w| (w.clone(), look)));
            }
            looks.extend(markup::editorial(&shown).into_iter().map(|r| (r, vec![("alpha", "55%".to_string())])));
        }
        text.marks.replace(marks);
        text.looks.replace(looks);
    }
    if whole { line.row.add_css_class("noted") } else { line.row.remove_css_class("noted") }
}

/// Show the reader's underlines as they are now.
pub fn mark(ui: &Ui, page: &Page) {
    for (&i, line) in ui.reader.lines.borrow().iter().filter(|(i, _)| **i < page.rows.len()) {
        dress(ui, page, i, line);
        ui.reader.arrange(line);
    }
}

/// A click on an underline shows its note, unless it starts a selection.
fn follow(ui: &Rc<Ui>, text: &gtk::Label, row: usize, side: String) {
    let click = gtk::GestureClick::builder().button(1).propagation_phase(gtk::PropagationPhase::Capture).build();
    let weak = Rc::downgrade(ui);
    let clicks = Rc::new(Held::new(0u32));
    let label = text.downgrade();
    click.connect_pressed(move |_, count, x, y| {
        clicks.set(clicks.get().wrapping_add(1));
        let (Some(ui), Some(text)) = (weak.upgrade(), label.upgrade()) else { return };
        let (left, top) = text.layout_offsets();
        let scale = gtk::pango::SCALE;
        let (inside, byte, _) = text.layout().xy_to_index((x as i32 - left) * scale, (y as i32 - top) * scale);
        if !inside || count != 1 {
            return;
        }
        let shown = text.text();
        let at = shown.get(..byte as usize).map_or(0, |t| t.chars().count());
        let id = ui.reader.lines.borrow().get(&row).and_then(|line| {
            let of = line.texts.iter().find(|t| t.side == side)?;
            // Past the names before it
            let at = at.checked_sub(shown.chars().count() - markup::plain(&of.markup).chars().count())?;
            of.marks.borrow().iter().filter(|(r, _)| r.contains(&at)).min_by_key(|(r, _)| r.len()).map(|m| m.1)
        });
        let Some(id) = id else { return };
        let (weak, label, clicks, now) = (weak.clone(), label.clone(), clicks.clone(), clicks.get());
        // The pane that opens moves the text: not before a second click
        glib::timeout_add_local_once(Duration::from_millis(350), move || {
            if let (Some(ui), Some(text)) = (weak.upgrade(), label.upgrade())
                && clicks.get() == now
                && text.selection_bounds().is_none_or(|(a, b)| a == b)
            {
                super::annotate::open(&ui, id);
            }
        });
    });
    text.add_controller(click);
}

/// A click on a number chooses its row; with Shift, all from the last one.
fn choose_by(ui: &Rc<Ui>, number: &gtk::Label, row: usize) {
    let click = gtk::GestureClick::new();
    let weak = Rc::downgrade(ui);
    let label = number.downgrade();
    click.connect_released(move |click, _, _, _| {
        let (Some(ui), Some(number)) = (weak.upgrade(), label.upgrade()) else { return };
        let shift = click.current_event_state().contains(gtk::gdk::ModifierType::SHIFT_MASK);
        let from = ui.reader.from.get().filter(|_| shift).unwrap_or(row);
        ui.reader.from.set(Some(from));
        let spot = Spot::lines(from, row);
        let at = gtk::gdk::Rectangle::new(0, 0, number.width(), number.height());
        super::annotate::offer(&ui, &number, at, spot.clone());
        ui.reader.choose(Some(&spot));
    });
    number.add_controller(click);
}

/// Row `i` of the page, with these versions.
fn row(ui: &Rc<Ui>, page: &Rc<Page>, i: usize, order: &[Option<usize>]) -> gtk::Box {
    let (devanagari, wylie) = (ui.settings.borrow().in_devanagari, ui.settings.borrow().in_wylie);
    let row = gtk::Box::builder().css_classes(["row", if page.verse { "verse" } else { "prose" }]).build();
    let number = gtk::Label::builder()
        .label(margin(page, i))
        .css_classes(["marker"])
        .xalign(1.0)
        .ellipsize(gtk::pango::EllipsizeMode::Start)
        .max_width_chars(8)
        .build();
    number.set_tooltip_text(Some("Choose the row; with Shift, several"));
    number.set_cursor_from_name(Some("pointer"));
    choose_by(ui, &number, i);
    row.append(&number);
    let sides = Sides::new(true);
    row.set_layout_manager(Some(sides.clone()));
    let mut texts = Vec::new();
    for v in order {
        let Some(v) = *v else {
            let text = &page.rows[i].text;
            let (shown, _) = script::written(text, devanagari);
            let source = label("", &[if devanagari { "devanagari" } else { "sanskrit" }, "strong"]);
            source.set_selectable(true);
            let readings = page.readings(i);
            if !readings.is_empty() {
                source.set_tooltip_text(Some(&readings.join("\n")));
            }
            super::dictionary::watch(ui, &source, super::dictionary::Words::Row(page.clone(), i), Some((i, String::new())));
            follow(ui, &source, i, String::new());
            row.append(&source);
            texts.push(Shown { label: source, side: String::new(), by: "", markup: escape(&shown), marks: RefCell::default(), looks: RefCell::default() });
            continue;
        };
        let version = &page.versions[v];
        let (classes, by) = cell(&page.cells[v][i], &version.lang, wylie);
        let markup = markup::cell(&page.cells[v][i], version.kind.is_ai(), wylie);
        let text = label("", &classes);
        text.set_selectable(true);
        match page.cells[v][i] {
            Cell::Unaligned => text.set_tooltip_text(Some("The program found nothing to match here; the version may still have it")),
            Cell::Nexus(_) => text.set_tooltip_text(Some("Not translated by us yet: this is DharmaNexus's")),
            Cell::Above => text.set_tooltip_text(Some("Part of the passage above")),
            _ => {}
        }
        super::dictionary::watch(ui, &text, super::dictionary::Words::No, Some((i, version.name.clone())));
        follow(ui, &text, i, version.name.clone());
        row.append(&text);
        texts.push(Shown { label: text, side: version.name.clone(), by, markup, marks: RefCell::default(), looks: RefCell::default() });
    }
    let line = Line { row: row.clone(), sides, texts };
    dress(ui, page, i, &line);
    ui.reader.arrange(&line);
    ui.reader.lines.borrow_mut().insert(i, line);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strips_follow_the_text() {
        // Centred in a wide pane, and as wide as a narrow one
        assert_eq!(places(1400, 1000, 0.5, 2), (200, 1200, 200 + BEFORE + (1000 - BEFORE - AFTER) / 2));
        assert_eq!(places(800, 1000, 0.5, 3).0, 0);
        assert_eq!(places(800, 1000, 0.5, 3).1, 800);
    }

    #[test]
    fn a_choice_goes_from_one_script_to_the_other() {
        let text = "sarvair arhadbhir eva // 3 //";
        let (shown, there) = script::written(text, true);
        let here = markup::word_ranges(text);
        let at = shown.chars().position(|c| c == 'ह').unwrap();
        assert_eq!(across(&there, &here, &(at..at + 1)), Some(8..17));
        let back = across(&here, &there, &(8..17)).unwrap();
        assert_eq!(shown.chars().skip(back.start).take(back.len()).collect::<String>(), "रर्हद्भिरे");
        // Up to the letter that both have, and that letter alone
        assert_eq!(touched(&there, &(0..there[0].end)), Some(0..1));
        assert_eq!(touched(&there, &(there[1].start..there[0].end)), Some(0..2));
    }

    #[test]
    fn a_gap_is_not_called_an_omission() {
        assert_eq!(markup::cell(&Cell::Unaligned, false, false), "not aligned");
        assert_eq!(markup::cell(&Cell::Text("a < b {?}".into()), true, false), "a &lt; b <sup>?</sup>");
        let starred = Cell::Text("a (*caitya*) & a nun".into());
        assert_eq!(markup::cell(&starred, true, false), "a (<i>caitya</i>) &amp; a nun");
        assert_eq!(markup::cell(&starred, false, false), "a (*caitya*) &amp; a nun");
        let both = Cell::Tibetan { wylie: "sangs rgyas".into(), unicode: "སངས་རྒྱས".into() };
        assert_eq!((markup::cell(&both, false, true).as_str(), cell(&both, "bo", true).0), ("sangs rgyas", vec!["wylie"]));
        assert_eq!(cell(&both, "bo", false).0, ["bo"]);
    }
}
