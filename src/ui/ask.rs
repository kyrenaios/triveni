//! The pane at the side: questions about the passage, and where the text and
//! its versions come from.

use super::Ui;
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use triveni::ai::{self, MODES, Model};
use triveni::markup::{self, Block, escape};
use triveni::store::{Kind, Page};
use triveni::notes::{self, Note, Proposal, Saved, Spot};
use triveni::theme;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct Ask {
    pub view: adw::ToolbarView,
    pub stack: adw::ViewStack,
    pub entry: gtk::TextView,
    talk: gtk::Box,
    /// The answers shown: to show again in other colours.
    answers: RefCell<Vec<Shown>>,
    scroll: gtk::ScrolledWindow,
    send: gtk::Button,
    mode: gtk::DropDown,
    model: gtk::DropDown,
    /// The pies of the 5-hour and the weekly limit, and what is used of each.
    usage: gtk::Box,
    pies: [Pie; 2],
    /// All the models there are, and those in the drop-down.
    known: RefCell<Vec<Model>>,
    offered: RefCell<Vec<Model>>,
    filling: Cell<bool>,
    /// The Notes tab.
    notes_scroll: gtk::ScrolledWindow,
    pub mine: gtk::Box,
    again: gtk::Button,
    source: gtk::Box,
    earlier: RefCell<Vec<(String, String)>>,
    /// Set while an answer is awaited; its flag stops it.
    asking: RefCell<Option<Arc<AtomicBool>>>,
    talks: Cell<u64>,
}

struct Shown {
    column: gtk::Box,
    page: Rc<Page>,
    question: String,
    text: String,
    model: String,
    mode: String,
    /// The word it is about, if it was asked from the text.
    spot: Option<Spot>,
}

const IDEAS: &[&str] = &[
    "What happens here, and why does it matter?",
    "Walk me through the hardest sentence of the Sanskrit",
    "Where do the versions shown differ from the Sanskrit?",
];

fn pane() -> (gtk::Box, gtk::ScrolledWindow) {
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_start(16)
        .margin_end(16)
        .margin_top(12)
        .margin_bottom(16)
        .build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&content)
        .build();
    super::steady(&scroll);
    (content, scroll)
}

fn names(list: &[(&str, &str)], name: fn(&(&str, &str)) -> String) -> gtk::StringList {
    let names: Vec<String> = list.iter().map(name).collect();
    gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())
}

impl Ask {
    pub fn new() -> Ask {
        let (talk, scroll) = pane();
        let (mine, notes_scroll) = pane();
        mine.add_css_class("notes");
        let (source, source_scroll) = pane();

        let entry = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .hexpand(true)
            .top_margin(3)
            .build();
        entry.update_property(&[gtk::accessible::Property::Label("Your question")]);
        let field = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .min_content_height(46)
            .max_content_height(170)
            .child(&entry)
            .build();
        let mode = gtk::DropDown::builder().model(&names(MODES, |m| m.0.into())).css_classes(["flat"]).tooltip_text("How to answer").build();
        let models = gtk::DropDown::builder()
            .enable_search(true)
            .search_match_mode(gtk::StringFilterMatchMode::Substring)
            .expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string"))
            .css_classes(["flat"])
            .tooltip_text("Model")
            .build();
        let send = gtk::Button::builder()
            .icon_name("go-up-symbolic")
            .css_classes(["circular", "suggested-action"])
            .halign(gtk::Align::End)
            .tooltip_text("Ask (Enter)")
            .build();
        let again = gtk::Button::builder().icon_name("edit-clear-all-symbolic").css_classes(["flat"]).tooltip_text("Start over, with the saved questions").visible(false).build();
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        bar.append(&mode);
        bar.append(&models);
        bar.append(&gtk::Box::builder().hexpand(true).build());
        bar.append(&again);
        bar.append(&send);
        let composer = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .css_classes(["composer"])
            .margin_start(12)
            .margin_end(12)
            .margin_top(6)
            .margin_bottom(12)
            .build();
        let usage = gtk::Box::builder().spacing(4).valign(gtk::Align::Start).margin_top(6).margin_end(4).visible(false).build();
        let pies = [(); 2].map(|_| pie());
        pies.iter().for_each(|p| usage.append(&p.0));
        field.set_hexpand(true);
        let above = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        above.append(&field);
        above.append(&usage);
        composer.append(&above);
        composer.append(&bar);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.append(&scroll);
        page.append(&composer);

        let stack = adw::ViewStack::new();
        stack.add_titled(&page, Some("ask"), "Ask");
        stack.add_titled(&notes_scroll, Some("notes"), "Notes");
        stack.add_titled(&source_scroll, Some("source"), "The text");
        let switcher = adw::InlineViewSwitcher::builder().stack(&stack).css_classes(["flat"]).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::builder().title_widget(&switcher).show_start_title_buttons(false).show_end_title_buttons(super::buttons()).build());
        view.set_content(Some(&stack));
        Ask {
            view,
            stack,
            entry,
            talk,
            answers: RefCell::default(),
            scroll,
            send,
            mode,
            model: models,
            usage,
            pies,
            known: RefCell::new(ai::known_models()),
            offered: RefCell::default(),
            filling: Cell::new(false),
            notes_scroll,
            mine,
            again,
            source,
            earlier: RefCell::default(),
            asking: RefCell::default(),
            talks: Cell::new(0),
        }
    }
}

pub fn empty(b: &gtk::Box) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}

pub fn label(markup: &str, classes: &[&str]) -> gtk::Label {
    let label = gtk::Label::builder()
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(0.0)
        .selectable(true)
        .css_classes(classes.to_vec())
        .build();
    label.set_markup(markup);
    label
}

pub fn connect(ui: &Rc<Ui>) {
    let weak = Rc::downgrade(ui);
    ui.ask.scroll.vadjustment().connect_value_changed(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.popup.hide();
        }
    });
    let weak = Rc::downgrade(ui);
    adw::StyleManager::default().connect_dark_notify(move |_| {
        if let Some(ui) = weak.upgrade() {
            ui.follow();
            super::annotate::refresh(&ui);
            repaint(&ui);
        }
    });
    let weak = Rc::downgrade(ui);
    ui.ask.send.connect_clicked(move |_| {
        let Some(ui) = weak.upgrade() else { return };
        let running = ui.ask.asking.borrow().clone();
        match running {
            Some(stop) => stop.store(true, Ordering::Relaxed),
            None => submit(&ui),
        }
    });
    let keys = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(ui);
    keys.connect_key_pressed(move |_, key, _, state| {
        let enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter);
        if !enter || state.contains(gdk::ModifierType::SHIFT_MASK) {
            return glib::Propagation::Proceed;
        }
        if let Some(ui) = weak.upgrade()
            && ui.ask.asking.borrow().is_none()
        {
            submit(&ui);
        }
        glib::Propagation::Stop
    });
    ui.ask.entry.add_controller(keys);
    let weak = Rc::downgrade(ui);
    ui.ask.model.connect_selected_notify(move |d| {
        let Some(ui) = weak.upgrade().filter(|ui| !ui.ask.filling.get()) else { return };
        let chosen = ui.ask.offered.borrow().get(d.selected() as usize).map(|m| m.id.clone());
        if let Some(id) = chosen {
            ui.settings.borrow_mut().model = id;
            ui.settings.borrow().save();
            show_usage(&ui);
        }
    });
    super::annotate::on_click(&ui.ask.again, ui, clear);
    offer_models(ui);
    show_usage(ui);
    let weak = Rc::downgrade(ui);
    glib::timeout_add_seconds_local(300, move || {
        let Some(ui) = weak.upgrade() else { return glib::ControlFlow::Break };
        show_usage(&ui);
        glib::ControlFlow::Continue
    });
    // Those of now, once agy has said
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let models = gio::spawn_blocking(ai::fetch_models).await;
        match (weak.upgrade(), models) {
            (Some(ui), Ok(Ok(models))) => {
                ui.ask.known.replace(models);
                offer_models(&ui);
            }
            (_, Ok(Err(e))) => eprintln!("triveni: {e}"),
            _ => {}
        }
    });
}

type Pie = (gtk::DrawingArea, Rc<Cell<Option<f64>>>);

/// A circle filled as far as a limit is used.
fn pie() -> Pie {
    let used = Rc::new(Cell::new(None::<f64>));
    let area = gtk::DrawingArea::builder().content_width(16).content_height(16).css_classes(["pie"]).build();
    let of = used.clone();
    area.set_draw_func(move |area, cr, w, h| {
        let c = area.color();
        let (x, y, r) = (w as f64 / 2.0, h as f64 / 2.0, w.min(h) as f64 / 2.0 - 1.0);
        let tint = |alpha: f64| cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, c.alpha() as f64 * alpha);
        let turn = std::f64::consts::TAU;
        tint(0.22);
        cr.arc(x, y, r, 0.0, turn);
        let _ = cr.fill();
        tint(1.0);
        if let Some(used) = of.get().filter(|&u| u > 0.0) {
            cr.move_to(x, y);
            cr.arc(x, y, r, -turn / 4.0, turn * (used - 0.25));
            let _ = cr.fill();
        }
        cr.set_line_width(1.0);
        cr.arc(x, y, r, 0.0, turn);
        let _ = cr.stroke();
    });
    (area, used)
}

/// Read the limits of the chosen model, and show them.
pub fn show_usage(ui: &Rc<Ui>) {
    let a = &ui.ask;
    let on = ui.settings.borrow().usage;
    let Some(model) = a.offered.borrow().get(a.model.selected() as usize).cloned().filter(|_| on) else {
        a.usage.set_visible(false);
        return;
    };
    let weak = Rc::downgrade(ui);
    glib::spawn_future_local(async move {
        let id = model.id.clone();
        let read = gio::spawn_blocking(move || ai::usage(&id)).await;
        let Some(ui) = weak.upgrade() else { return };
        let a = &ui.ask;
        // Another may have been chosen meanwhile
        if !ui.settings.borrow().usage || a.offered.borrow().get(a.model.selected() as usize).is_none_or(|m| m.id != model.id) {
            return;
        }
        let limits = match read {
            Ok(Ok(limits)) => limits,
            Ok(Err(e)) => {
                eprintln!("triveni: {e}");
                a.usage.set_visible(false);
                return;
            }
            Err(_) => return,
        };
        for (((area, used), limit), name) in a.pies.iter().zip(limits).zip(["5 hours", "Week"]) {
            area.set_visible(limit.is_some());
            let Some(limit) = limit else { continue };
            used.set(Some(limit.used));
            if limit.used >= 0.85 { area.add_css_class("low") } else { area.remove_css_class("low") }
            let local = glib::DateTime::from_iso8601(&limit.resets, None).and_then(|t| t.to_local()).and_then(|t| t.format("%a %e %b, %H:%M"));
            let resets = local.map_or(limit.resets.clone(), |t| t.to_string());
            let resets = if resets.is_empty() { resets } else { format!("\nStarts anew: {resets}") };
            area.set_tooltip_text(Some(&format!("{name}: {:.0}% used{resets}\n{}", limit.used * 100.0, model.name)));
            area.queue_draw();
        }
        a.usage.set_visible(true);
    });
}

/// List the models in the drop-down, the chosen one selected.
pub fn offer_models(ui: &Rc<Ui>) {
    let a = &ui.ask;
    let settings = ui.settings.borrow().clone();
    let offered: Vec<Model> =
        a.known.borrow().iter().filter(|m| settings.orchestrators || !m.orchestrator()).cloned().collect();
    if *a.offered.borrow() == offered {
        return;
    }
    // A model that is gone gives way to the default one, or the first
    let default = triveni::settings::Settings::default().model;
    let at = [&settings.model, &default].into_iter().find_map(|id| offered.iter().position(|m| m.id == *id)).unwrap_or(0);
    let names: Vec<&str> = offered.iter().map(|m| m.name.as_str()).collect();
    a.filling.set(true);
    a.model.set_model(Some(&gtk::StringList::new(&names)));
    a.model.set_selected(at as u32);
    a.offered.replace(offered);
    a.filling.set(false);
}

/// Ask what a word means in the passage.
pub fn explain(ui: &Rc<Ui>, word: &str, spot: Option<Spot>) {
    ui.companion.set_show_sidebar(true);
    ui.ask.stack.set_visible_child_name("ask");
    if ui.ask.asking.borrow().is_none() {
        ask(ui, format!("What does “{word}” mean here? Give its form, its sense in this passage, and any nuance."), spot);
    }
}

fn submit(ui: &Rc<Ui>) {
    let buffer = ui.ask.entry.buffer();
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
    let question = text.trim().to_string();
    if !question.is_empty() && ui.page.borrow().is_some() {
        buffer.set_text("");
        ask(ui, question, None);
    }
}

/// A new passage: a new conversation, starting with a few ideas.
pub fn clear(ui: &Rc<Ui>) {
    let a = &ui.ask;
    if let Some(stop) = a.asking.borrow_mut().take() {
        stop.store(true, Ordering::Relaxed);
    }
    a.talks.set(a.talks.get() + 1);
    a.send.set_icon_name("go-up-symbolic");
    a.earlier.borrow_mut().clear();
    empty(&a.talk);
    a.answers.borrow_mut().clear();
    let intro = label("Ask about this passage", &["title-4"]);
    intro.set_selectable(false);
    intro.set_margin_top(8);
    a.talk.append(&intro);
    let more = label("Answers rest on the text in front of you, and cite its rows.", &["dim-label"]);
    more.set_selectable(false);
    a.talk.append(&more);
    a.again.set_visible(false);
    let Some(page) = ui.page.borrow().clone() else { return };
    let saved = ui.notes.saved(&page).unwrap_or_else(|e| {
        a.talk.append(&label(&escape(&format!("The saved questions cannot be read: {e}")), &["warn"]));
        Vec::new()
    });
    for s in &saved {
        a.talk.append(&suggestion(ui, &page, s));
    }
    for idea in IDEAS.iter().filter(|i| !saved.iter().any(|s| s.question == **i)) {
        let text = gtk::Label::builder().label(*idea).wrap(true).xalign(0.0).build();
        let button = gtk::Button::builder().child(&text).build();
        super::annotate::on_click(&button, ui, |ui| ask(ui, idea.to_string(), None));
        a.talk.append(&button);
    }
}

/// A saved question, that opens with its answer.
fn suggestion(ui: &Rc<Ui>, page: &Rc<Page>, s: &Saved) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let inside = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    inside.append(&gtk::Image::builder().icon_name("user-bookmarks-symbolic").css_classes(["saved"]).build());
    let words = gtk::Box::new(gtk::Orientation::Vertical, 1);
    words.append(&gtk::Label::builder().label(&s.question).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).build());
    let from = gtk::Label::builder().label(format!("Saved · {} · {}", s.mode, s.model)).wrap(true).xalign(0.0).css_classes(["credit"]).build();
    words.append(&from);
    inside.append(&words);
    let open = gtk::Button::builder().child(&inside).hexpand(true).tooltip_text("Show the saved answer").build();
    let (of, saved) = (page.clone(), s.clone());
    super::annotate::on_click(&open, ui, move |ui| {
        let asked = put_question(ui, &saved.question);
        show_answer(ui, Shown {
            column: column(),
            page: of.clone(),
            question: saved.question.clone(),
            text: saved.answer.clone(),
            model: saved.model.clone(),
            mode: saved.mode.clone(),
            spot: None,
        });
        ui.ask.earlier.borrow_mut().push((saved.question.clone(), saved.answer.clone()));
        to_question(ui, &asked);
    });
    let forget = gtk::Button::builder().icon_name("user-trash-symbolic").css_classes(["flat"]).valign(gtk::Align::Center).tooltip_text("Remove from the saved questions").build();
    let (of, question, whole) = (page.clone(), s.question.clone(), line.downgrade());
    super::annotate::on_click(&forget, ui, move |ui| match ui.notes.forget(&of, &question) {
        Ok(()) => {
            if let Some(line) = whole.upgrade() {
                line.set_visible(false);
            }
        }
        Err(e) => ui.trouble("The question could not be removed", e),
    });
    line.append(&open);
    line.append(&forget);
    line
}

/// Put a question in the conversation.
fn put_question(ui: &Rc<Ui>, question: &str) -> gtk::Label {
    let a = &ui.ask;
    if !a.again.is_visible() {
        empty(&a.talk);
        a.again.set_visible(true);
    }
    let asked = label(&escape(question), &["question"]);
    asked.set_halign(gtk::Align::End);
    asked.set_margin_start(30);
    a.talk.append(&asked);
    asked
}

/// Scroll to a question, so that its answer reads from the start.
fn to_question(ui: &Rc<Ui>, asked: &gtk::Label) {
    let (scroll, talk, asked) = (ui.ask.scroll.clone(), ui.ask.talk.clone(), asked.clone());
    glib::timeout_add_local_once(Duration::from_millis(80), move || {
        if let Some(at) = asked.compute_point(&talk, &gtk::graphene::Point::new(0.0, 0.0)) {
            scroll.vadjustment().set_value(at.y() as f64);
        }
    });
}

fn ask(ui: &Rc<Ui>, question: String, spot: Option<Spot>) {
    let a = &ui.ask;
    let Some(page) = ui.page.borrow().clone() else { return };
    let asked = put_question(ui, &question);
    let thinking = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    thinking.append(&adw::Spinner::new());
    let clock = gtk::Label::builder().css_classes(["dim-label"]).build();
    clock.set_text("Reading the passage…");
    thinking.append(&clock);
    a.talk.append(&thinking);
    to_end(&a.scroll);

    let stop = Arc::new(AtomicBool::new(false));
    a.asking.replace(Some(stop.clone()));
    a.send.set_icon_name("media-playback-stop-symbolic");
    let talk = a.talks.get();
    let start = Instant::now();
    let Some(model) = a.offered.borrow().get(a.model.selected() as usize).cloned() else { return };
    let mode = a.mode.selected() as usize;
    // Asked again, it is not to say the same as before
    let earlier: Vec<_> = a.earlier.borrow().iter().filter(|(q, _)| *q != question).cloned().collect();
    let (system, input) = ai::prompt(&page, &super::reader::shown(ui, &page), mode, &earlier, &question);
    let (ticking, name) = (clock.downgrade(), model.name.clone());
    glib::timeout_add_local(Duration::from_secs(1), move || match ticking.upgrade() {
        Some(clock) => {
            clock.set_text(&format!("{name} is reading the passage… {} s", start.elapsed().as_secs()));
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });

    let ui = ui.clone();
    let name = model.name.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || ai::ask(&model.id, &system, &input, &stop))
            .await
            .unwrap_or_else(|_| Err("The answer could not be read.".into()));
        let a = &ui.ask;
        if a.talks.get() != talk {
            return;
        }
        a.asking.replace(None);
        show_usage(&ui);
        a.send.set_icon_name("go-up-symbolic");
        a.talk.remove(&thinking);
        match result {
            Ok(text) => {
                let mode = MODES[mode.min(MODES.len() - 1)].0.to_string();
                show_answer(&ui, Shown { column: column(), page, question: question.clone(), text: text.clone(), model: name, mode, spot });
                a.earlier.borrow_mut().push((question, text));
            }
            Err(e) => a.talk.append(&label(&escape(&e), &["warn"])),
        }
        to_question(&ui, &asked);
    });
}

fn to_end(scroll: &gtk::ScrolledWindow) {
    let adjustment = scroll.vadjustment();
    glib::timeout_add_local_once(Duration::from_millis(60), move || {
        adjustment.set_value(adjustment.upper());
    });
}

fn column() -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(9).css_classes(["answer"]).build()
}

fn show_answer(ui: &Rc<Ui>, shown: Shown) {
    fill_answer(ui, &shown);
    ui.ask.talk.append(&shown.column);
    ui.ask.answers.borrow_mut().push(shown);
}

/// Show the answers again, in the typeface and colours of now.
pub fn repaint(ui: &Rc<Ui>) {
    for shown in ui.ask.answers.borrow().iter() {
        empty(&shown.column);
        fill_answer(ui, shown);
    }
}

/// Put text in light Markdown in a box, with its citations as links.
pub fn fill_text(ui: &Rc<Ui>, column: &gtk::Box, page: &Rc<Page>, text: &str) -> markup::Answer {
    let look = ui.settings.borrow().clone();
    let look = markup::Look { colour: theme::mark(&look.palette, adw::StyleManager::default().is_dark()) };
    let answer = markup::answer(text, &look, |r| page.find(r).is_some());
    for block in &answer.blocks {
        let (text, classes): (String, &[&str]) = match block {
            Block::Heading(t) => (t.clone(), &["en", "heading-block"]),
            Block::Item(t) => (format!("•  {t}"), &["en"]),
            Block::Quote(t) => (t.clone(), &["en", "quote"]),
            Block::Text(t) => (t.clone(), &["en"]),
        };
        let l = label(&text, classes);
        if matches!(block, Block::Item(_)) {
            l.set_margin_start(8);
        }
        let (weak, page) = (Rc::downgrade(ui), page.clone());
        l.connect_activate_link(move |_, link| {
            if let (Some(ui), Some(at)) = (weak.upgrade(), link.strip_prefix("cite:").and_then(|r| page.find(r))) {
                ui.reader.light(at);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        super::dictionary::watch(ui, &l, super::dictionary::Words::Marked, None);
        column.append(&l);
    }
    answer
}

/// Show the answers again, once the click that asks for it is over.
fn repaint_soon(ui: &Rc<Ui>) {
    let weak = Rc::downgrade(ui);
    glib::idle_add_local_once(move || {
        if let Some(ui) = weak.upgrade() {
            repaint(&ui);
        }
    });
}

fn fill_answer(ui: &Rc<Ui>, shown: &Shown) {
    let Shown { column, page, text, model, .. } = shown;
    let (rest, proposed) = notes::proposals(text);
    let answer = fill_text(ui, column, page, &rest);
    match &proposed {
        Ok(list) if !list.is_empty() => propose(ui, shown, list),
        Ok(_) => {}
        Err(()) => column.append(&label("The notes in this answer could not be read. Ask again for them.", &["warn"])),
    }
    let noting = matches!(&proposed, Ok(list) if !list.is_empty());
    let checked = match (answer.cited, answer.unknown.len()) {
        (0, 0) if noting => model.clone(),
        (0, 0) => format!("{model} · no citations"),
        (1, 0) => format!("{model} · 1 citation, found in the passage"),
        (n, 0) => format!("{model} · {n} citations, all found in the passage"),
        (n, bad) => format!("{model} · {n} citations found, {bad} not in the passage ⚠"),
    };
    column.append(&label(&escape(&checked), &[if answer.unknown.is_empty() { "sync" } else { "warn" }]));

    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let button = |name: &str, tip: &str| gtk::Button::builder().label(name).tooltip_text(tip).css_classes(["flat", "act"]).build();
    let is_saved = ui.notes.is_saved(page, &shown.question, text);
    let save = if is_saved { button("Saved ✓", "Remove from the saved questions") } else { button("Save", "Keep the question and its answer among the suggestions of this passage") };
    let (of, saved) = (page.clone(), Saved { question: shown.question.clone(), answer: text.clone(), model: model.clone(), mode: shown.mode.clone() });
    super::annotate::on_click(&save, ui, move |ui| {
        let done = if is_saved { ui.notes.forget(&of, &saved.question) } else { ui.notes.save(&of, &saved) };
        if let Err(e) = done {
            ui.trouble("The question could not be saved", e);
        }
        repaint_soon(ui);
    });
    bar.append(&save);
    let again = button("Ask again", "With the model and the kind of answer chosen below");
    let (question, spot) = (shown.question.clone(), shown.spot.clone());
    super::annotate::on_click(&again, ui, move |ui| {
        if ui.ask.asking.borrow().is_none() {
            ask(ui, question.clone(), spot.clone());
        }
    });
    bar.append(&again);
    if !rest.is_empty() && !noting {
        let tip = if shown.spot.is_some() { "Add the answer to your notes, on this word" } else { "Add the answer to your notes on the passage" };
        let note = Note::on(page, shown.spot.as_ref(), &rest, model);
        bar.append(&add_button(ui, "Add as note", tip, vec![note]));
    }
    column.append(&bar);
}

/// Is there a note like this one?
fn has(ui: &Rc<Ui>, note: &Note) -> bool {
    let there = ui.desk.here.borrow();
    there.iter().any(|(n, _)| (&n.place, n.after, n.lines, &n.side, n.at, &n.quote, &n.body) == (&note.place, note.after, note.lines, &note.side, note.at, &note.quote, &note.body))
}

fn add_button(ui: &Rc<Ui>, name: &str, tip: &str, list: Vec<Note>) -> gtk::Button {
    let button = gtk::Button::builder().label(name).tooltip_text(tip).css_classes(["flat", "act"]).build();
    if list.iter().all(|n| has(ui, n)) {
        button.set_label("Added ✓");
        button.set_sensitive(false);
    }
    super::annotate::on_click(&button, ui, move |ui| {
        for note in &list {
            if !has(ui, note) && !super::annotate::keep(ui, note) {
                break;
            }
        }
        super::annotate::refresh(ui);
        repaint_soon(ui);
    });
    button
}

/// The notes an answer proposes, to add or not.
fn propose(ui: &Rc<Ui>, shown: &Shown, list: &[Proposal]) {
    let Shown { column, page, model, .. } = shown;
    let mut found = Vec::new();
    for p in list {
        let card = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).css_classes(["proposal", "notes"]).build();
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        let spot = p.spot(page);
        let name = spot.as_ref().map_or(p.place.clone(), |s| notes::number(page, s));
        let number = gtk::Button::builder().label(name).css_classes(["flat", "marker"]).halign(gtk::Align::Start).hexpand(true).build();
        top.append(&number);
        card.append(&top);
        let mut quote = p.quote.clone();
        if let Some(spot) = &spot {
            let row = spot.row;
            super::annotate::on_click(&number, ui, move |ui| ui.reader.light(row));
            let note = Note::on(page, Some(spot), &p.body, model);
            quote = note.quote.clone();
            top.append(&add_button(ui, "Add", "Add to your notes", vec![note.clone()]));
            found.push(note);
        } else {
            number.set_sensitive(false);
        }
        if !quote.is_empty() {
            card.append(&super::reader::quoted(ui, page, spot.as_ref().map_or("", |s| &s.side), &quote));
        }
        let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).build();
        fill_text(ui, &body, page, &p.body);
        card.append(&body);
        if spot.is_none() {
            card.append(&label("These words are not in the passage ⚠", &["warn"]));
        }
        column.append(&card);
    }
    if found.len() > 1 {
        let all = add_button(ui, "Add all", "Add all of these to your notes", found);
        all.set_halign(gtk::Align::End);
        column.append(&all);
    }
}

/// Say what the text is, and where it and its versions come from.
pub fn show_source(ui: &Rc<Ui>) {
    let Some(page) = ui.page.borrow().clone() else { return };
    let a = &ui.ask;
    empty(&a.source);
    let about = |key: &str| page.about[key].as_str().unwrap_or_default().to_string();
    let field = |name: &str, value: &str| {
        if value.is_empty() {
            return;
        }
        let field = gtk::Box::new(gtk::Orientation::Vertical, 2);
        field.append(&label(name, &["caption-heading", "dim-label"]));
        field.append(&label(value, &[]));
        a.source.append(&field);
    };
    a.source.append(&label(&escape(&page.work.title), &["title-4"]));
    field("Author", &escape(&page.work.author));
    if let (Some(from), Some(to)) = (page.about["from"].as_i64(), page.about["to"].as_i64()) {
        let year = |y: i64| if y < 0 { format!("{} BCE", -y) } else { format!("{y} CE") };
        field("Date, estimated", &format!("{} – {}", year(from), year(to)));
    }
    field("About", &escape(&about("summary")));
    field("How much is here", &escape(&about("coverage")));
    field("Edition", &escape(&about("edition")));
    field("Electronic text", &escape(&about("etext")));
    if page.other() == triveni::store::EDITION {
        field("Sandhi", "Some of the sandhi here is not in the edition: AI (Gemini) added it where the edition leaves words without it, and nobody has checked it. Point at a row to see what the edition has, or turn it off in the settings, under Text.");
    } else if !page.other().is_empty() {
        let other = escape(page.other());
        field("Coloured and underlined words", &format!("The electronic text notes the differences of {other}'s edition. What only {other} has is coloured, and words that {other} reads otherwise are underlined: point at a row to see how."));
    }
    let link = about("link");
    let source = escape(&about("source"));
    field("Source", &if link.starts_with("http") { format!("<a href=\"{}\">{source}</a>", escape(&link)) } else { source });
    field("Terms", &escape(&about("terms")));
    if page.parsed {
        field(
            "Words",
            "Split and parsed by a program, for DharmaNexus, and sometimes wrong: in samples of 120 lines, a word was misread in \
             3 lines of the Vajracchedikā and in 15 of the Vimalakīrtinirdeśa. Words marked ✓ were corrected after a check.",
        );
    }
    for v in &page.versions {
        let what = match (v.lang.as_str(), v.kind) {
            (_, Kind::Ours) => format!("Translated by AI ({}) from this Sanskrit alone. Not reviewed.", v.by),
            (_, Kind::Nexus) if v.by.contains("icl") => format!("Translated by AI ({}) from the Sanskrit, with the Tibetan and Chinese or other translations in view, for DharmaNexus. Not reviewed.", v.by),
            (_, Kind::Nexus) => format!("Translated by AI ({}) from the Sanskrit, for DharmaNexus. Not reviewed.", v.by),
            (_, Kind::Human) => format!("{} Matched to these rows by a program, from Mitrasaṃgraha.", if v.by.is_empty() { "A printed translation.".into() } else { format!("{}.", v.by.trim_end_matches('.')) }),
            ("bo", _) => "From the Derge canon. Matched by a program: MITRA-parallel, CC BY-NC-SA 4.0.".into(),
            _ => format!("{}. Matched by a program: MITRA-parallel, CC BY-NC-SA 4.0.", v.by),
        };
        field(&format!("{} · {:.0}% of the rows", v.name, v.filled * 100.0), &escape(&what));
    }
    if !about("summary").is_empty() {
        a.source.append(&label("The descriptions are DharmaNexus’s, written in part by AI.", &["sync"]));
    }
}

/// Scroll the Notes tab to one of its notes.
pub fn reveal(ui: &Rc<Ui>, note: &gtk::Widget) {
    let (scroll, note) = (ui.ask.notes_scroll.clone(), note.clone());
    // Once the tab is there and has its height
    glib::timeout_add_local_once(Duration::from_millis(120), move || {
        let adjustment = scroll.vadjustment();
        let Some(all) = scroll.child() else { return };
        if let Some(b) = note.compute_bounds(&all) {
            let (top, bottom) = (b.y() as f64, (b.y() + b.height()) as f64);
            if top < adjustment.value() || bottom > adjustment.value() + adjustment.page_size() {
                adjustment.set_value((top - 24.0).max(0.0));
            }
        }
    });
}
