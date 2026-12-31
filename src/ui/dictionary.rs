//! The dictionary, on a card that floats by the word selected. It is part of
//! the window, not a popover: GTK gives the clicks on a popover to what is
//! below it, unless it grabs the pointer, and then another word could not be
//! selected while it is open.

use super::Ui;
use adw::prelude::*;
use gtk::{gdk, glib};
use triveni::dictionary::{self, Dictionary};
use std::ops::Range;
use triveni::markup::escape;
use triveni::notes::Spot;
use triveni::store::{Page, Word};
use triveni::settings::{CARD_HEIGHT, CARD_WIDTH, Settings};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The card's distance from the word and from the edges of the window.
const GAP: i32 = 6;
const EDGE: i32 = 8;
/// How near an edge or a corner of the card is a place to drag it by.
const GRAB: i32 = 9;
const CORNER: i32 = 20;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// Where a card of this size goes in the window: below the word, above it,
/// or beside it, wherever it fits whole; else where there is most room.
fn place(window: (i32, i32), word: Rect, w: i32, h: i32) -> Rect {
    let w = w.min(window.0 - 2 * EDGE);
    let h = h.min(window.1 - 2 * EDGE);
    let x = (word.x + word.w / 2 - w / 2).min(window.0 - EDGE - w).max(EDGE);
    let (above, below) = (word.y - GAP - EDGE, window.1 - EDGE - word.y - word.h - GAP);
    let under = |h| Rect { x, y: word.y + word.h + GAP, w, h };
    let over = |h| Rect { x, y: word.y - GAP - h, w, h };
    if h <= below {
        return under(h);
    }
    if h <= above {
        return over(h);
    }
    let y = word.y.min(window.1 - EDGE - h).max(EDGE);
    let (left, right) = (word.x - GAP - w, word.x + word.w + GAP);
    if right + w <= window.0 - EDGE {
        return Rect { x: right, y, w, h };
    }
    if left >= EDGE {
        return Rect { x: left, y, w, h };
    }
    if below >= above { under(below.max(1)) } else { over(above.max(1)) }
}

/// The sides of the card dragged from a point on it: -1 the left or the top,
/// 1 the right or the bottom, 0 neither.
fn sides(card: Rect, x: i32, y: i32) -> (i32, i32) {
    let (x, y) = (x - card.x, y - card.y);
    if x < 0 || y < 0 || x > card.w || y > card.h {
        return (0, 0);
    }
    let side = |at: i32, size: i32, reach: i32| if at < reach { -1 } else if at > size - reach { 1 } else { 0 };
    let (across, down) = (side(x, card.w, GRAB), side(y, card.h, GRAB));
    if across == 0 && down == 0 {
        return (0, 0);
    }
    // Near a corner an edge is dragged both ways
    (if across == 0 { side(x, card.w, CORNER) } else { across }, if down == 0 { side(y, card.h, CORNER) } else { down })
}

/// The card with those sides moved so far, within the window.
fn stretch(window: (i32, i32), card: Rect, sides: (i32, i32), by: (i32, i32)) -> Rect {
    let along = |at: i32, size: i32, side: i32, by: i32, room: i32, least: i32| match side {
        -1 => {
            let start = (at + by).min(at + size - least).max(EDGE);
            (start, at + size - start)
        }
        1 => (at, (size + by).min(room - EDGE - at).max(least)),
        _ => (at, size),
    };
    let (x, w) = along(card.x, card.w, sides.0, by.0, window.0, CARD_WIDTH.0 as i32);
    let (y, h) = along(card.y, card.h, sides.1, by.1, window.1, CARD_HEIGHT.0 as i32);
    Rect { x, y, w, h }
}

pub struct Popup {
    /// Floats the card over the whole of the window.
    pub overlay: gtk::Overlay,
    card: gtk::Box,
    /// The word's place in the overlay.
    at: Rc<Cell<Rect>>,
    /// The size to have, where there is room.
    size: Rc<Cell<(i32, i32)>>,
    /// Where dragging has put it, until the next word.
    held: Rc<Cell<Option<Rect>>>,
    content: gtk::Box,
    db: RefCell<Option<Dictionary>>,
    /// What a note would be on, if it is in the text.
    spot: RefCell<Option<Spot>>,
    /// The card has only a few buttons, and no size of its own.
    small: Rc<Cell<bool>>,
}

impl Popup {
    pub fn new() -> Popup {
        let content = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).css_classes(["dictionary"]).build();
        let card = gtk::Box::builder().css_classes(["dictionary-card"]).visible(false).build();
        content.set_hexpand(true);
        card.append(&content);
        let overlay = gtk::Overlay::new();
        overlay.add_overlay(&card);
        let at = Rc::new(Cell::new(Rect::default()));
        let size = Rc::new(Cell::new((0, 0)));
        let held: Rc<Cell<Option<Rect>>> = Rc::default();
        let small: Rc<Cell<bool>> = Rc::default();
        let (word, wanted, kept, tight) = (at.clone(), size.clone(), held.clone(), small.clone());
        overlay.connect_get_child_position(move |overlay, card| {
            let window = (overlay.width(), overlay.height());
            let least = card.measure(gtk::Orientation::Horizontal, -1).0;
            let r = match kept.get() {
                // The window may have shrunk since
                Some(r) => {
                    let (w, h) = (r.w.min(window.0 - 2 * EDGE), r.h.min(window.1 - 2 * EDGE));
                    Rect { x: r.x.min(window.0 - EDGE - w).max(EDGE), y: r.y.min(window.1 - EDGE - h).max(EDGE), w, h }
                }
                None => {
                    let (w, h) = if tight.get() { (0, 100) } else { wanted.get() };
                    let w = w.min(window.0 - 2 * EDGE).max(least);
                    place(window, word.get(), w, h.min(card.measure(gtk::Orientation::Vertical, w).1))
                }
            };
            let w = r.w.max(least);
            Some(gdk::Rectangle::new(r.x, r.y, w, r.h.max(card.measure(gtk::Orientation::Vertical, w).0)))
        });
        Popup { overlay, card, at, size, held, content, db: RefCell::default(), spot: RefCell::default(), small }
    }

    pub fn hide(&self) {
        self.card.set_visible(false);
    }

    /// What the card is about, while it shows.
    pub fn spot(&self) -> Option<Spot> {
        self.spot.borrow().clone().filter(|_| self.card.is_visible())
    }

    /// Where the card is in the overlay.
    fn rect(&self) -> Option<Rect> {
        let b = self.card.compute_bounds(&self.overlay).filter(|_| self.card.is_visible())?;
        Some(Rect { x: b.x() as i32, y: b.y() as i32, w: b.width() as i32, h: b.height() as i32 })
    }

    fn sides_at(&self, x: f64, y: f64) -> (i32, i32) {
        self.rect().filter(|_| !self.small.get()).map_or((0, 0), |card| sides(card, x as i32, y as i32))
    }
}

fn label(markup: &str, classes: &[&str]) -> gtk::Label {
    let label = gtk::Label::builder()
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .css_classes(classes.to_vec())
        .build();
    label.set_markup(markup);
    label
}

pub fn connect(ui: &Rc<Ui>) {
    let weak = Rc::downgrade(ui);
    ui.popup.card.connect_visible_notify(move |card| {
        if let Some(ui) = weak.upgrade().filter(|_| !card.is_visible()) {
            ui.reader.choose(None);
        }
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(ui);
    keys.connect_key_pressed(move |_, key, _, _| match weak.upgrade() {
        Some(ui) if key == gdk::Key::Escape && ui.popup.card.is_visible() => {
            ui.popup.hide();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    });
    ui.window.add_controller(keys);

    // A click anywhere else puts it away
    let click = gtk::GestureClick::builder().button(0).propagation_phase(gtk::PropagationPhase::Capture).build();
    let weak = Rc::downgrade(ui);
    click.connect_pressed(move |_, count, x, y| {
        let Some(ui) = weak.upgrade() else { return };
        let on = ui.popup.overlay.pick(x, y, gtk::PickFlags::DEFAULT);
        if on.is_some_and(|w| w != ui.popup.card && !w.is_ancestor(&ui.popup.card)) {
            ui.popup.hide();
        } else if count == 2 && ui.popup.sides_at(x, y) != (0, 0) {
            let d = Settings::default();
            ui.popup.held.set(None);
            ui.popup.size.set((d.card_width as i32, d.card_height as i32));
            ui.popup.overlay.queue_allocate();
            {
                let mut s = ui.settings.borrow_mut();
                (s.card_width, s.card_height) = (d.card_width, d.card_height);
            }
            ui.settings.borrow().save();
        }
    });
    ui.popup.overlay.add_controller(click);
    resizable(ui);
}

/// Let the edges and the corners of the card be dragged.
fn resizable(ui: &Rc<Ui>) {
    let popup = &ui.popup;
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(ui);
    motion.connect_motion(move |_, x, y| {
        let Some(ui) = weak.upgrade() else { return };
        let card = ui.popup.card.compute_point(&ui.popup.overlay, &gtk::graphene::Point::new(x as f32, y as f32));
        let Some(at) = card else { return };
        ui.popup.card.set_cursor_from_name(match ui.popup.sides_at(at.x() as f64, at.y() as f64) {
            (0, 0) => None,
            (0, _) => Some("ns-resize"),
            (_, 0) => Some("ew-resize"),
            (a, b) if a == b => Some("nwse-resize"),
            _ => Some("nesw-resize"),
        });
    });
    popup.card.add_controller(motion);

    // On the overlay, which stays put as the card changes
    let drag = gtk::GestureDrag::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
    let start: Rc<Cell<Option<(Rect, (i32, i32))>>> = Rc::default();
    let (weak, begun) = (Rc::downgrade(ui), start.clone());
    drag.connect_drag_begin(move |_, x, y| {
        let Some(ui) = weak.upgrade() else { return };
        let sides = ui.popup.sides_at(x, y);
        begun.set(ui.popup.rect().filter(|_| sides != (0, 0)).map(|r| (r, sides)));
    });
    let (weak, begun) = (Rc::downgrade(ui), start.clone());
    drag.connect_drag_update(move |drag, dx, dy| {
        let (Some(ui), Some((card, sides))) = (weak.upgrade(), begun.get()) else { return };
        let popup = &ui.popup;
        // A click that shakes a little is no drag
        if popup.held.get().is_none() && dx.abs().max(dy.abs()) < 3.0 {
            return;
        }
        drag.set_state(gtk::EventSequenceState::Claimed);
        let window = (popup.overlay.width(), popup.overlay.height());
        let card = stretch(window, card, sides, (dx as i32, dy as i32));
        popup.held.set(Some(card));
        popup.overlay.queue_allocate();
        // Only what was dragged: a brief entry has a low card
        let mut s = ui.settings.borrow_mut();
        if sides.0 != 0 {
            s.card_width = card.w as f64;
        }
        if sides.1 != 0 {
            s.card_height = card.h as f64;
        }
    });
    let weak = Rc::downgrade(ui);
    drag.connect_drag_end(move |_, _, _| {
        if let Some(ui) = weak.upgrade().filter(|ui| start.take().is_some() && ui.popup.held.get().is_some()) {
            ui.settings.borrow().save();
        }
    });
    popup.overlay.add_controller(drag);
}

/// Which words of a label to look up.
#[derive(Clone)]
pub enum Words {
    /// All, of this row of the page.
    Row(Rc<Page>, usize),
    /// Those with a colour of their own, among others that are of no
    /// dictionary here.
    Marked,
    /// None.
    No,
}

/// What is looked up: the word as it is written, and the words in it.
#[derive(Default, Clone)]
struct Asked {
    written: String,
    words: Vec<Word>,
    parsed: bool,
    /// What another edition has here.
    readings: Vec<String>,
}

/// The words of these numbers in the row, which may be written together, and
/// those that the analysis has for them.
fn words_at(page: &Page, row: usize, numbers: Range<usize>) -> Option<Asked> {
    let at = row;
    let row = &page.rows[row];
    let written: Vec<&str> = row.text.split_whitespace().collect();
    let forms: Vec<&str> = row.words.iter().map(|w| w.form.as_str()).collect();
    let word = written.get(numbers.clone())?.join(" ");
    let word = word.trim_matches(|c: char| !c.is_alphabetic() && c != '\'');
    if !word.contains(char::is_alphabetic) {
        return None;
    }
    let words: Vec<Word> = triveni::align::align(&written, &forms).into_iter().skip(numbers.start).take(numbers.len()).flat_map(|r| row.words[r].to_vec()).collect();
    let marked = row.marks.iter().any(|m| numbers.contains(&m.0));
    let readings = page.readings(at).into_iter().filter(|r| marked && (word.split(' ').any(|w| r.contains(w)) || r.starts_with("Only"))).collect();
    Some(Asked { written: word.into(), parsed: !words.is_empty(), words, readings })
}

/// Another way to cut a word: after a long a, "not" may hide.
fn negated(before: &Word, word: &Word) -> Option<String> {
    // "Great" is nearly always that
    if before.form == "mahā-" {
        return None;
    }
    let (last, first) = (before.form.trim_end_matches('-').chars().last()?, word.form.chars().next()?);
    let vowel = "aāiīuūṛeo".contains(first);
    match last {
        'ā' if !vowel => Some(format!("a-{}", word.form)),
        'n' if vowel => Some(format!("an-{}", word.form)),
        _ => None,
    }
}

/// Is the character at this byte of the label in a colour of its own?
fn is_marked(text: &gtk::Label, byte: i32) -> bool {
    let Some(attributes) = text.layout().attributes() else { return false };
    let mut runs = attributes.iterator();
    loop {
        let (start, end) = runs.range();
        if (start..end).contains(&byte) {
            return runs.get(gtk::pango::AttrType::Foreground).is_some();
        }
        if !runs.next_style_change() {
            return false;
        }
    }
}

/// Look up the words selected in this label; or if it is this side of a row
/// of the text, offer to underline them.
pub fn watch(ui: &Rc<Ui>, text: &gtk::Label, words: Words, of_text: Option<(usize, String)>) {
    // The label's own gestures take the clicks: see the events themselves
    let events = gtk::EventControllerLegacy::new();
    events.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(ui);
    let of = text.downgrade();
    events.connect_event(move |_, event| {
        if event.event_type() == gdk::EventType::ButtonRelease {
            let (weak, of, words, of_text) = (weak.clone(), of.clone(), words.clone(), of_text.clone());
            glib::idle_add_local_once(move || {
                let (Some(ui), Some(text)) = (weak.upgrade(), of.upgrade()) else { return };
                let spot = of_text.and_then(|(row, side)| super::reader::chosen(&ui, &text, row, &side));
                let devanagari = ui.settings.borrow().in_devanagari;
                let found = selected(&text).and_then(|(word, chosen, byte, at)| {
                    let asked = match &words {
                        Words::Row(page, row) => {
                            let (_, places) = triveni::script::written(&page.rows[*row].text, devanagari);
                            words_at(page, *row, super::reader::touched(&places, &chosen)?)?
                        },
                        Words::Marked if is_marked(&text, byte) => Asked { written: word, ..Default::default() },
                        Words::Marked | Words::No => return None,
                    };
                    Some((asked, at))
                });
                match found {
                    Some((asked, at)) => show(&ui, &text, asked, at, spot),
                    None => match (spot, bounds(&text)) {
                        (Some(spot), Some(at)) => super::annotate::offer(&ui, &text, at, spot),
                        _ => ui.popup.hide(),
                    },
                }
            });
        }
        glib::Propagation::Proceed
    });
    text.add_controller(events);
}

/// The word where the selection of a label starts, what is selected of it,
/// its first byte, and where it is on the label.
fn selected(text: &gtk::Label) -> Option<(String, Range<usize>, i32, gdk::Rectangle)> {
    let (from, to) = text.selection_bounds()?;
    let chars: Vec<char> = text.text().chars().collect();
    let (from, to) = (from.min(to) as usize, from.max(to) as usize);
    // Spaces may come before it
    let from = (from..to).find(|&i| chars.get(i).is_some_and(|c| !c.is_whitespace()))?;
    let start = (0..from).rev().find(|&i| chars[i].is_whitespace()).map_or(0, |i| i + 1);
    let end = (from..chars.len()).find(|&i| chars[i].is_whitespace()).unwrap_or(chars.len());
    // A long selection is to copy
    if chars[from..to.max(from)].iter().filter(|c| c.is_whitespace()).count() > 1 {
        return None;
    }
    let word: String = chars[start..end].iter().collect();
    let word = word.trim_matches(|c: char| !c.is_alphabetic()).to_string();
    let byte = |n: usize| chars[..n].iter().map(|c| c.len_utf8()).sum::<usize>() as i32;
    let layout = text.layout();
    let (x, y) = text.layout_offsets();
    let (first, last) = (layout.index_to_pos(byte(start)), layout.index_to_pos(byte(end)));
    let scale = gtk::pango::SCALE;
    let width = if last.y() == first.y() { last.x() - first.x() } else { first.width() };
    Some((word, from..to.min(end), byte(from), gdk::Rectangle::new(x + first.x() / scale, y + first.y() / scale, (width / scale).max(1), first.height() / scale)))
}

/// Where the selection of a label starts, on the label.
fn bounds(text: &gtk::Label) -> Option<gdk::Rectangle> {
    let (from, to) = text.selection_bounds()?;
    let byte = |n: i32| text.text().chars().take(n as usize).map(char::len_utf8).sum::<usize>() as i32;
    let layout = text.layout();
    let (x, y) = text.layout_offsets();
    let (first, last) = (layout.index_to_pos(byte(from.min(to))), layout.index_to_pos(byte(from.max(to))));
    let scale = gtk::pango::SCALE;
    let width = if last.y() == first.y() { last.x() - first.x() } else { first.width() };
    Some(gdk::Rectangle::new(x + first.x() / scale, y + first.y() / scale, (width / scale).max(1), first.height() / scale))
}

/// Point to this place in a widget.
fn point(ui: &Rc<Ui>, by: &impl IsA<gtk::Widget>, at: gdk::Rectangle) -> bool {
    let corner = gtk::graphene::Point::new(at.x() as f32, at.y() as f32);
    let Some(corner) = by.compute_point(&ui.popup.overlay, &corner) else { return false };
    ui.popup.at.set(Rect { x: corner.x() as i32, y: corner.y() as i32, w: at.width(), h: at.height() });
    ui.popup.held.set(None);
    true
}

/// Show the card with only what is put in the box this gives.
pub fn small(ui: &Rc<Ui>, by: &impl IsA<gtk::Widget>, at: gdk::Rectangle, spot: Spot) -> gtk::Box {
    let popup = &ui.popup;
    while let Some(child) = popup.content.first_child() {
        popup.content.remove(&child);
    }
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    popup.content.append(&bar);
    popup.content.set_css_classes(&["few"]);
    popup.small.set(true);
    popup.spot.replace(Some(spot));
    popup.card.set_visible(point(ui, by, at));
    popup.overlay.queue_allocate();
    bar
}

fn show(ui: &Rc<Ui>, text: &gtk::Label, asked: Asked, at: gdk::Rectangle, spot: Option<Spot>) {
    if !point(ui, text, at) {
        return;
    }
    ui.popup.small.set(false);
    ui.popup.content.set_css_classes(&["dictionary"]);
    ui.popup.spot.replace(spot);
    let size = (ui.settings.borrow().card_width as i32, ui.settings.borrow().card_height as i32);
    ui.popup.size.set(size);
    fill(ui, &asked);
    ui.popup.card.set_visible(true);
    ui.popup.overlay.queue_allocate();
}

/// Show the words in it, and the entries of the one chosen.
fn fill(ui: &Rc<Ui>, asked: &Asked) {
    let popup = &ui.popup;
    if popup.db.borrow().is_none() {
        popup.db.replace(Dictionary::open(&dictionary::path()));
    }
    let content = &popup.content;
    while let Some(child) = content.first_child() {
        content.remove(&child);
    }
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let heading = label(&escape(&asked.written), &["en", "strong", "looked-up"]);
    heading.set_hexpand(true);
    top.append(&heading);
    if ui.popup.spot.borrow().is_some() {
        super::annotate::buttons(ui).iter().for_each(|b| top.append(b));
    }
    let ask = gtk::Button::builder()
        .label("Explain here")
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .tooltip_text("Ask the AI what it means in this passage")
        .build();
    let (weak, word) = (Rc::downgrade(ui), asked.written.clone());
    ask.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            let spot = ui.popup.spot();
            ui.popup.hide();
            super::ask::explain(&ui, &word, spot);
        }
    });
    top.append(&ask);
    content.append(&top);
    for reading in &asked.readings {
        content.append(&label(&escape(reading), &["sync"]));
    }
    let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(7).margin_end(10).build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(CARD_HEIGHT.1 as i32)
        .vexpand(true)
        .child(&body)
        .build();
    super::steady(&scroll);
    if !asked.parsed {
        content.append(&label("Not parsed: looked up by its ending.", &["sync"]));
        entries(ui, &body, &asked.written);
    } else {
        let choices = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(8).column_spacing(4).row_spacing(4).build();
        // The last word of a compound carries its sense
        let first = asked.words.iter().position(|w| !w.form.ends_with('-')).unwrap_or(0);
        let mut group: Option<gtk::ToggleButton> = None;
        let mut toggles = Vec::new();
        for (i, word) in asked.words.iter().enumerate() {
            let name = label(&format!("{}{}", escape(&word.form), if word.checked { " ✓" } else { "" }), &["en"]);
            name.set_wrap(false);
            let choice = gtk::ToggleButton::builder().child(&name).css_classes(["flat", "choice"]).build();
            choice.set_group(group.as_ref());
            let other = i.checked_sub(1).filter(|_| !word.checked).and_then(|b| negated(&asked.words[b], word));
            let (weak, word, body, scroll) = (Rc::downgrade(ui), word.clone(), body.clone(), scroll.clone());
            choice.connect_toggled(move |c| {
                if let Some(ui) = weak.upgrade().filter(|_| c.is_active()) {
                    show_word(&ui, &body, &word, other.as_deref());
                    scroll.vadjustment().set_value(0.0);
                }
            });
            choices.append(&choice);
            group.get_or_insert_with(|| choice.clone());
            toggles.push(choice);
        }
        toggles[first].set_active(true);
        content.append(&choices);
    }
    content.append(&scroll);
    let how = if asked.words.iter().any(|w| !w.checked) { "Split and parsed by a program: it can be wrong. " } else { "" };
    content.append(&label(&format!("{how}Entries: Monier-Williams 1899, <a href=\"https://www.sanskrit-lexicon.uni-koeln.de/\">Cologne</a>"), &["credit"]));
}

fn show_word(ui: &Rc<Ui>, body: &gtk::Box, word: &Word, other: Option<&str>) {
    while let Some(child) = body.first_child() {
        body.remove(&child);
    }
    let grammar = dictionary::grammar(&word.tag);
    body.append(&label(&format!("<b>{}</b>  {}", escape(&word.lemma), escape(&grammar)), &["parse"]));
    if let Some(other) = other {
        body.append(&label(&format!("The writing also allows <i>{}</i>, “not …”: check it against the sense.", escape(other)), &["warn"]));
    }
    entries(ui, body, &word.lemma);
}

fn entries(ui: &Rc<Ui>, body: &gtk::Box, word: &str) {
    let found = match ui.popup.db.borrow().as_ref().map(|d| d.find(word)) {
        None => return body.append(&label("The dictionary is not here yet: make it with tools/dictionary.py, as README.md says.", &["dim-label"])),
        Some(Err(e)) => return body.append(&label(&escape(&format!("The dictionary cannot be read: {e}")), &["warn"])),
        Some(Ok(found)) => found,
    };
    if found.entries.is_empty() {
        body.append(&label("No entry found.", &["dim-label"]));
    }
    if let Some(under) = &found.under {
        body.append(&label(&format!("No entry of its own. Under <i>{}</i>:", escape(under)), &["sync"]));
    }
    for entry in &found.entries {
        let senses = label(&entry.senses.join(" · "), &["en"]);
        senses.set_selectable(true);
        senses.set_tooltip_text(Some(&entry.head));
        body.append(&senses);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(form: &str) -> Word {
        Word { form: form.into(), lemma: form.into(), tag: String::new(), checked: false }
    }

    #[test]
    fn a_hidden_negation_is_pointed_out() {
        assert_eq!(negated(&a("vāsanā-"), &a("prahīṇā")).as_deref(), Some("a-prahīṇā"));
        assert_eq!(negated(&a("vaṃśān"), &a("upacchetṛbhiḥ")).as_deref(), Some("an-upacchetṛbhiḥ"));
        assert_eq!(negated(&a("sarva-"), &a("buddha")), None);
        assert_eq!(negated(&a("mahā-"), &a("nagaryām")), None);
        assert_eq!(negated(&a("vāsanā-"), &a("arthaḥ")), None);
    }

    const WINDOW: (i32, i32) = (1000, 800);

    fn word(x: i32, y: i32) -> Rect {
        Rect { x, y, w: 40, h: 20 }
    }

    #[test]
    fn the_card_goes_where_it_fits_whole() {
        assert_eq!(place(WINDOW, word(480, 100), 400, 500), Rect { x: 300, y: 126, w: 400, h: 500 });
        assert_eq!(place(WINDOW, word(480, 700), 400, 500), Rect { x: 300, y: 194, w: 400, h: 500 });
        // Neither above nor below: beside
        assert_eq!(place(WINDOW, word(200, 400), 400, 500), Rect { x: 246, y: 292, w: 400, h: 500 });
        assert_eq!(place(WINDOW, word(800, 400), 400, 500).x, 394);
        // Nor there: lower, never over the word
        assert_eq!(place(WINDOW, word(480, 300), 800, 700), Rect { x: 100, y: 326, w: 800, h: 466 });
    }

    #[test]
    fn edges_and_corners_are_dragged() {
        let card = Rect { x: 100, y: 100, w: 400, h: 300 };
        assert_eq!(sides(card, 300, 250), (0, 0));
        assert_eq!(sides(card, 498, 250), (1, 0));
        assert_eq!(sides(card, 498, 385), (1, 1));
        assert_eq!(sides(card, 102, 101), (-1, -1));
        assert_eq!(sides(card, 600, 250), (0, 0));
        assert_eq!(stretch(WINDOW, card, (1, 1), (50, 60)), Rect { x: 100, y: 100, w: 450, h: 360 });
        assert_eq!(stretch(WINDOW, card, (-1, 0), (-50, 60)), Rect { x: 50, y: 100, w: 450, h: 300 });
        assert_eq!(stretch(WINDOW, card, (1, -1), (9000, 9000)), Rect { x: 100, y: 240, w: 892, h: 160 });
    }
}
