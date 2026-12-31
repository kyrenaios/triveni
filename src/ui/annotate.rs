//! The reader's notes: the card over what is selected, the Notes tab, and the
//! underlines in the text.

use super::{Ui, reader};
use adw::prelude::*;
use triveni::markup::escape;
use triveni::notes::{self, Note, Place, Spot};
use triveni::store::Page;
use gtk::{gdk, glib};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The notes of the page, and the one being written.
#[derive(Default)]
pub struct Desk {
    pub here: RefCell<Vec<(Note, Place)>>,
    draft: RefCell<Option<(Note, gtk::TextBuffer)>>,
}

impl Ui {
    /// Say what went wrong with the reader's own file: nothing is lost unsaid.
    pub fn trouble(&self, what: &str, e: impl std::fmt::Display) {
        let dialog = adw::AlertDialog::new(Some(what), Some(&e.to_string()));
        dialog.add_response("close", "Close");
        dialog.present(Some(&self.window));
    }
}

fn icon(name: &str, tip: &str, run: impl Fn(&Rc<Ui>) + 'static, ui: &Rc<Ui>) -> gtk::Button {
    let button = gtk::Button::builder().icon_name(name).tooltip_text(tip).css_classes(["flat"]).valign(gtk::Align::Center).build();
    button.update_property(&[gtk::accessible::Property::Label(tip)]);
    on_click(&button, ui, run);
    button
}

pub fn on_click(button: &gtk::Button, ui: &Rc<Ui>, run: impl Fn(&Rc<Ui>) + 'static) {
    let weak = Rc::downgrade(ui);
    button.connect_clicked(move |_| {
        // The button may go with what it does: after the click is over
        if let Some(ui) = weak.upgrade() {
            run(&ui);
        }
    });
}

/// Underline and Add note, for what is selected.
pub fn buttons(ui: &Rc<Ui>) -> [gtk::Button; 2] {
    [
        icon("format-text-underline-symbolic", "Underline (Ctrl+U)", underline, ui),
        icon("document-edit-symbolic", "Add note (Ctrl+M)", write, ui),
    ]
}

/// The small card over a selection that is no single word.
pub fn offer(ui: &Rc<Ui>, by: &impl IsA<gtk::Widget>, at: gdk::Rectangle, spot: Spot) {
    let Some(page) = ui.page.borrow().clone() else { return };
    let content = super::dictionary::small(ui, by, at, spot.clone());
    if spot.lines > 0 {
        let place = gtk::Label::builder().label(notes::number(&page, &spot)).css_classes(["marker"]).margin_start(6).margin_end(6).build();
        content.append(&place);
    }
    for (button, name) in buttons(ui).iter().zip(["Underline", "Add note"]) {
        let icon = button.icon_name().unwrap_or_default();
        button.set_child(Some(&adw::ButtonContent::builder().icon_name(icon).label(name).build()));
        content.append(button);
    }
    // A note on lines has no words to click on
    let there = ui.desk.here.borrow().iter().find_map(|(n, p)| match p {
        Place::At(s) if spot.lines > 0 && s.lines > 0 && (spot.row..spot.row + spot.lines).any(|r| s.has_row(r)) => Some(n.id),
        _ => None,
    });
    if let Some(id) = there {
        content.append(&icon("view-reveal-symbolic", "Show the note", move |ui| {
            ui.popup.hide();
            open(ui, id);
        }, ui));
    }
}

/// What the card is about, as it is put away.
fn chosen(ui: &Rc<Ui>) -> Option<(Rc<Page>, Spot)> {
    let spot = ui.popup.spot()?;
    let page = ui.page.borrow().clone()?;
    ui.popup.hide();
    Some((page, spot))
}

pub fn underline(ui: &Rc<Ui>) {
    let Some((page, spot)) = chosen(ui) else { return };
    let twice = ui.desk.here.borrow().iter().any(|(_, p)| *p == Place::At(spot.clone()));
    if !twice {
        keep(ui, &Note::on(&page, Some(&spot), "", ""));
        refresh(ui);
    }
}

/// Write a note on what is selected.
pub fn write(ui: &Rc<Ui>) {
    let Some((page, spot)) = chosen(ui) else { return };
    // On an underline that is there already, if it has no note
    let bare = ui.desk.here.borrow().iter().find(|(n, p)| n.body.is_empty() && *p == Place::At(spot.clone())).map(|(n, _)| n.clone());
    edit(ui, bare.unwrap_or_else(|| Note::on(&page, Some(&spot), "", "")));
}

fn edit(ui: &Rc<Ui>, note: Note) {
    finish(ui);
    let buffer = gtk::TextBuffer::new(None);
    buffer.set_text(&note.body);
    let id = note.id;
    ui.desk.draft.replace(Some((note, buffer)));
    refresh(ui);
    open(ui, id);
}

pub fn keep(ui: &Rc<Ui>, note: &Note) -> bool {
    match ui.notes.keep(note) {
        Ok(_) => true,
        Err(e) => {
            ui.trouble("The note could not be saved", e);
            false
        }
    }
}

/// Keep what is being written, if there is anything.
pub fn finish(ui: &Rc<Ui>) {
    let Some((mut note, buffer)) = ui.desk.draft.take() else { return };
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).trim().to_string();
    if text == note.body || (note.id == 0 && text.is_empty()) {
        return;
    }
    note.body = text;
    if !note.model.is_empty() && !note.model.ends_with(", edited") {
        note.model.push_str(", edited");
    }
    if !keep(ui, &note) {
        // Still there to copy
        ui.desk.draft.replace(Some((note, buffer)));
    }
}

/// Read the notes of the page again, and show them.
pub fn refresh(ui: &Rc<Ui>) {
    let Some(page) = ui.page.borrow().clone() else { return };
    let labels = ui.store.labels(page.work.id).unwrap_or_default();
    let exists = |passage: &str| labels.iter().any(|l| l == passage);
    match ui.notes.on(&page, exists) {
        Ok(here) => drop(ui.desk.here.replace(here)),
        Err(e) => {
            ui.desk.here.borrow_mut().clear();
            ui.trouble("Your notes could not be read", e);
        }
    }
    reader::mark(ui, &page);
    show(ui, &page);
}

/// Fill the upper part of the Notes tab.
pub fn show(ui: &Rc<Ui>, page: &Rc<Page>) {
    let list = &ui.ask.mine;
    super::ask::empty(list);
    let title = |text: &str| gtk::Label::builder().label(text).xalign(0.0).css_classes(["caption-heading", "dim-label"]).build();
    let here = ui.desk.here.borrow();
    let draft = ui.desk.draft.borrow();
    if here.is_empty() && draft.is_none() {
        let hint = gtk::Label::builder()
            .label("Select words in the text to underline them or add a note. For whole rows, click a number, then Shift-click another.")
            .wrap(true)
            .xalign(0.0)
            .css_classes(["dim-label"])
            .build();
        list.append(&title("Your notes"));
        list.append(&hint);
        return;
    }
    list.append(&title("Your notes"));
    if let Some((note, buffer)) = draft.as_ref().filter(|(n, _)| n.id == 0) {
        list.append(&card(ui, page, note, &note.place(page), Some(buffer)));
    }
    for (note, place) in here.iter() {
        let buffer = draft.as_ref().filter(|(n, _)| n.id == note.id).map(|(_, b)| b);
        list.append(&card(ui, page, note, place, buffer));
    }
}

fn card(ui: &Rc<Ui>, page: &Rc<Page>, note: &Note, place: &Place, draft: Option<&gtk::TextBuffer>) -> gtk::Box {
    let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["row", "prose", "own"]).build();
    card.set_widget_name(&format!("note-{}", note.id));
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let name = match place {
        Place::Passage => "On the passage".to_string(),
        Place::At(spot) => notes::number(page, spot),
        Place::Lost => format!("{} · no longer in the text", note.place),
    };
    let number = gtk::Button::builder().label(name).css_classes(["flat", "marker"]).halign(gtk::Align::Start).hexpand(true).build();
    if let Place::At(spot) = place {
        let row = spot.row;
        number.set_tooltip_text(Some("Show in the text"));
        on_click(&number, ui, move |ui| ui.reader.light(row));
    } else {
        number.set_sensitive(false);
    }
    top.append(&number);
    if draft.is_none() {
        let of = note.clone();
        let tip = if note.body.is_empty() { "Add note" } else { "Change" };
        top.append(&icon("document-edit-symbolic", tip, move |ui| edit(ui, of.clone()), ui));
        let of = note.clone();
        top.append(&icon("user-trash-symbolic", "Delete", move |ui| delete(ui, &of), ui));
    }
    card.append(&top);
    if !note.quote.is_empty() {
        // Rows are named by their first
        let more = if note.lines > 1 { "\u{a0}…" } else { "" };
        card.append(&reader::quoted(ui, page, &note.side, &format!("{}{more}", note.quote)));
        if !note.side.is_empty() {
            card.append(&super::ask::label(&escape(&note.side), &["sync"]));
        }
    }
    if let Some(buffer) = draft {
        card.append(&editor(ui, buffer));
    } else if !note.body.is_empty() {
        let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
        super::ask::fill_text(ui, &body, page, &note.body);
        card.append(&body);
    }
    if !note.model.is_empty() {
        card.append(&super::ask::label(&escape(&note.model), &["sync"]));
    }
    card
}

fn editor(ui: &Rc<Ui>, buffer: &gtk::TextBuffer) -> gtk::Box {
    let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(4).build();
    let entry = gtk::TextView::builder()
        .buffer(buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .accepts_tab(false)
        .height_request(84)
        .css_classes(["en"])
        .build();
    entry.update_property(&[gtk::accessible::Property::Label("Your note")]);
    let field = gtk::Box::builder().css_classes(["composer"]).build();
    entry.set_hexpand(true);
    field.append(&entry);
    let keys = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(ui);
    keys.connect_key_pressed(move |_, key, _, state| {
        let Some(ui) = weak.upgrade() else { return glib::Propagation::Proceed };
        let enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) && state.contains(gdk::ModifierType::CONTROL_MASK);
        if !enter {
            return glib::Propagation::Proceed;
        }
        glib::idle_add_local_once(move || done(&ui));
        glib::Propagation::Stop
    });
    entry.add_controller(keys);
    let bar = gtk::Box::builder().spacing(6).halign(gtk::Align::End).build();
    let cancel = gtk::Button::builder().label("Cancel").css_classes(["flat"]).build();
    on_click(&cancel, ui, |ui| {
        ui.desk.draft.take();
        refresh(ui);
    });
    let save = gtk::Button::builder().label("Save").css_classes(["suggested-action"]).tooltip_text("Ctrl+Enter").build();
    on_click(&save, ui, done);
    bar.append(&cancel);
    bar.append(&save);
    all.append(&field);
    all.append(&bar);
    // Once it is in the window
    let entry = entry.downgrade();
    glib::timeout_add_local_once(Duration::from_millis(60), move || {
        if let Some(entry) = entry.upgrade() {
            entry.grab_focus();
        }
    });
    all
}

fn done(ui: &Rc<Ui>) {
    finish(ui);
    refresh(ui);
}

fn delete(ui: &Rc<Ui>, note: &Note) {
    let id = note.id;
    let go = move |ui: &Rc<Ui>| {
        if let Err(e) = ui.notes.delete(id) {
            ui.trouble("The note could not be deleted", e);
        }
        refresh(ui);
        // Its proposal can be added again
        super::ask::repaint(ui);
    };
    if note.body.is_empty() {
        return go(ui);
    }
    let dialog = adw::AlertDialog::new(Some("Delete this note?"), Some("It cannot be brought back."));
    dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let weak = Rc::downgrade(ui);
    dialog.connect_response(Some("delete"), move |_, _| {
        if let Some(ui) = weak.upgrade() {
            go(&ui);
        }
    });
    dialog.present(Some(&ui.window));
}

/// Open the Notes tab at a note.
pub fn open(ui: &Rc<Ui>, id: i64) {
    ui.companion.set_show_sidebar(true);
    ui.ask.stack.set_visible_child_name("notes");
    let name = format!("note-{id}");
    let mut child = ui.ask.mine.first_child();
    while let Some(note) = child {
        if note.widget_name() == name {
            note.add_css_class("lit");
            super::ask::reveal(ui, &note);
            let note = note.clone();
            glib::timeout_add_local_once(Duration::from_secs(4), move || note.remove_css_class("lit"));
            return;
        }
        child = note.next_sibling();
    }
}
