//! The pane at the side: questions about the passage, and where the text and
//! its versions come from.

use super::Ui;
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use triveni::ai::{self, MODES, Model};
use triveni::markup::{self, Block, escape};
use triveni::store::{Kind, Page};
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
    /// All the models there are, and those in the drop-down.
    known: RefCell<Vec<Model>>,
    offered: RefCell<Vec<Model>>,
    filling: Cell<bool>,
    source: gtk::Box,
    earlier: RefCell<Vec<(String, String)>>,
    /// Set while an answer is awaited; its flag stops it.
    asking: RefCell<Option<Arc<AtomicBool>>>,
    talks: Cell<u64>,
}

struct Shown {
    column: gtk::Box,
    page: Rc<Page>,
    text: String,
    model: String,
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
            .hexpand(true)
            .tooltip_text("Ask (Enter)")
            .build();
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        bar.append(&mode);
        bar.append(&models);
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
        composer.append(&field);
        composer.append(&bar);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
        page.append(&scroll);
        page.append(&composer);

        let stack = adw::ViewStack::new();
        stack.add_titled(&page, Some("ask"), "Ask");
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
            known: RefCell::new(ai::known_models()),
            offered: RefCell::default(),
            filling: Cell::new(false),
            source,
            earlier: RefCell::default(),
            asking: RefCell::default(),
            talks: Cell::new(0),
        }
    }
}

fn empty(b: &gtk::Box) {
    while let Some(child) = b.first_child() {
        b.remove(&child);
    }
}

fn label(markup: &str, classes: &[&str]) -> gtk::Label {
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
        }
    });
    offer_models(ui);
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
pub fn explain(ui: &Rc<Ui>, word: &str) {
    ui.companion.set_show_sidebar(true);
    ui.ask.stack.set_visible_child_name("ask");
    if ui.ask.asking.borrow().is_none() {
        ask(ui, format!("What does “{word}” mean here? Give its form, its sense in this passage, and any nuance."));
    }
}

fn submit(ui: &Rc<Ui>) {
    let buffer = ui.ask.entry.buffer();
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
    let question = text.trim().to_string();
    if !question.is_empty() && ui.page.borrow().is_some() {
        buffer.set_text("");
        ask(ui, question);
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
    for idea in IDEAS {
        let text = gtk::Label::builder().label(*idea).wrap(true).xalign(0.0).build();
        let button = gtk::Button::builder().child(&text).build();
        let weak = Rc::downgrade(ui);
        button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ask(&ui, idea.to_string());
            }
        });
        a.talk.append(&button);
    }
}

fn ask(ui: &Rc<Ui>, question: String) {
    let a = &ui.ask;
    let Some(page) = ui.page.borrow().clone() else { return };
    if a.earlier.borrow().is_empty() {
        empty(&a.talk);
    }
    let asked = label(&escape(&question), &["question"]);
    asked.set_halign(gtk::Align::End);
    asked.set_margin_start(30);
    a.talk.append(&asked);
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
    let (system, input) = ai::prompt(&page, &super::reader::shown(ui, &page), a.mode.selected() as usize, &a.earlier.borrow(), &question);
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
        a.send.set_icon_name("go-up-symbolic");
        a.talk.remove(&thinking);
        match result {
            Ok(text) => {
                show_answer(&ui, &page, &text, &name);
                a.earlier.borrow_mut().push((question, text));
            }
            Err(e) => a.talk.append(&label(&escape(&e), &["warn"])),
        }
        // To the question, so that the answer reads from its start
        let (scroll, talk) = (a.scroll.clone(), a.talk.clone());
        glib::timeout_add_local_once(Duration::from_millis(80), move || {
            if let Some(at) = asked.compute_point(&talk, &gtk::graphene::Point::new(0.0, 0.0)) {
                scroll.vadjustment().set_value(at.y() as f64);
            }
        });
    });
}

fn to_end(scroll: &gtk::ScrolledWindow) {
    let adjustment = scroll.vadjustment();
    glib::timeout_add_local_once(Duration::from_millis(60), move || {
        adjustment.set_value(adjustment.upper());
    });
}

fn show_answer(ui: &Rc<Ui>, page: &Rc<Page>, text: &str, model: &str) {
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(9).css_classes(["answer"]).build();
    let shown = Shown { column, page: page.clone(), text: text.into(), model: model.into() };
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

fn fill_answer(ui: &Rc<Ui>, shown: &Shown) {
    let Shown { column, page, text, model } = shown;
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
        super::dictionary::watch(ui, &l, super::dictionary::Words::Marked);
        column.append(&l);
    }
    let checked = match (answer.cited, answer.unknown.len()) {
        (0, 0) => format!("{model} · no citations"),
        (1, 0) => format!("{model} · 1 citation, found in the passage"),
        (n, 0) => format!("{model} · {n} citations, all found in the passage"),
        (n, bad) => format!("{model} · {n} citations found, {bad} not in the passage ⚠"),
    };
    column.append(&label(&escape(&checked), &[if answer.unknown.is_empty() { "sync" } else { "warn" }]));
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
    let link = about("link");
    let source = escape(&about("source"));
    field("Source", &if link.starts_with("http") { format!("<a href=\"{}\">{source}</a>", escape(&link)) } else { source });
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
