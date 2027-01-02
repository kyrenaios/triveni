//! The window: the library, the text, and at its side Ask and the source.

mod about;
mod annotate;
mod appearance;
mod ask;
mod dictionary;
mod downloads;
mod grip;
mod help;
mod library;
mod manager;
mod reader;
mod rows;
mod sides;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use triveni::notes::Notes;
use triveni::store::{self, Page, Store, Work};
use triveni::settings::{COMPANION, LIBRARY, Settings};
use triveni::theme;
use std::cell::RefCell;
use std::rc::Rc;

pub struct Ui {
    pub settings: RefCell<Settings>,
    pub store: Store,
    pub notes: Notes,
    pub desk: annotate::Desk,
    pub css: gtk::CssProvider,
    /// The style sheet and the typeface of the interface in use.
    styled: RefCell<(String, String)>,
    pub window: adw::ApplicationWindow,
    pub library: adw::OverlaySplitView,
    pub companion: adw::OverlaySplitView,
    pub shelves: library::Library,
    pub reader: reader::Reader,
    pub ask: ask::Ask,
    pub popup: dictionary::Popup,
    pub downloads: downloads::Work,
    works: RefCell<Rc<Vec<Work>>>,
    pub page: RefCell<Option<Rc<Page>>>,
}

/// The most of the window a side pane takes, whatever its width: the text
/// keeps some room.
const MOST: f64 = 0.45;

/// Keep the text still as it is clicked. GTK scrolls to all of a paragraph
/// that gets the focus, and the word clicked is gone from under the pointer
/// before the second click. With the keyboard, it should scroll.
fn steady(scroll: &gtk::ScrolledWindow) {
    let Some(viewport) = scroll.child().and_downcast::<gtk::Viewport>() else { return };
    viewport.set_scroll_to_focus(false);
    let click = gtk::GestureClick::builder().button(0).propagation_phase(gtk::PropagationPhase::Capture).build();
    let of = viewport.downgrade();
    click.connect_pressed(move |_, _, _, _| {
        if let Some(v) = of.upgrade() {
            v.set_scroll_to_focus(false);
        }
    });
    scroll.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let of = viewport.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if let Some(v) = of.upgrade().filter(|_| matches!(key, gtk::gdk::Key::Tab | gtk::gdk::Key::ISO_Left_Tab)) {
            v.set_scroll_to_focus(true);
        }
        gtk::glib::Propagation::Proceed
    });
    scroll.add_controller(keys);
}

/// `child` with the grip at its edge.
fn edge(child: &impl IsA<gtk::Widget>, grip: &gtk::Box, side: gtk::Align) -> gtk::Overlay {
    grip.set_halign(side);
    let overlay = gtk::Overlay::builder().child(child).build();
    overlay.add_overlay(grip);
    overlay
}

pub fn open(app: &adw::Application, page: Option<String>) {
    let store = match Store::open(&store::default_path()) {
        Ok(store) => store,
        Err(e) => {
            eprintln!("triveni: {}: {e}", store::default_path().display());
            downloads::first(app, &e.to_string());
            return;
        }
    };
    let own = std::env::var_os("TRIVENI_NOTES").map_or_else(|| store::data_dir().join("notes.sqlite"), std::path::PathBuf::from);
    let notes = match Notes::open(&own) {
        Ok(notes) => notes,
        Err(e) => {
            eprintln!("triveni: {}: {e}", own.display());
            app.quit();
            return;
        }
    };
    let works = Rc::new(store.works().unwrap_or_default());
    let settings = Settings::load();
    let css = gtk::CssProvider::new();
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &css, gtk::STYLE_PROVIDER_PRIORITY_USER);
    }
    if let Some(s) = gtk::Settings::default() {
        // Else a label selects its whole text as it gets the focus
        s.set_gtk_label_select_on_focus(false);
        let scale = std::env::var("GDK_SCALE").ok();
        let dpi = theme::font_dpi(s.gtk_xft_dpi() as f64 / 1024.0, scale.as_deref());
        s.set_gtk_xft_dpi((dpi * 1024.0) as i32);
    }

    let shelves = library::Library::new();
    let reader = reader::Reader::new();
    let ask = ask::Ask::new();

    let library_grip = grip::grip("Drag to resize; double-click to reset");
    let companion_grip = grip::grip("Drag to resize; double-click to reset");
    let companion = adw::OverlaySplitView::builder()
        .sidebar_position(gtk::PackType::End)
        .content(&reader.view)
        .sidebar(&edge(&ask.view, &companion_grip, gtk::Align::Start))
        .sidebar_width_unit(adw::LengthUnit::Px)
        .min_sidebar_width(COMPANION.0)
        .sidebar_width_fraction(MOST)
        .build();
    let library = adw::OverlaySplitView::builder()
        .sidebar(&edge(&shelves.view, &library_grip, gtk::Align::End))
        .content(&companion)
        .sidebar_width_unit(adw::LengthUnit::Px)
        .min_sidebar_width(LIBRARY.0)
        .sidebar_width_fraction(MOST)
        .build();
    let popup = dictionary::Popup::new();
    popup.overlay.set_child(Some(&library));
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Triveṇī")
        .default_width(1480)
        .default_height(940)
        .width_request(360)
        .height_request(360)
        .content(&popup.overlay)
        .decorated(buttons())
        .build();

    let ui = Rc::new(Ui {
        settings: RefCell::new(settings),
        store,
        notes,
        desk: Default::default(),
        css,
        styled: RefCell::default(),
        window,
        library,
        companion,
        shelves,
        reader,
        ask,
        popup,
        downloads: Default::default(),
        works: RefCell::new(works),
        page: RefCell::default(),
    });
    ui.restyle();
    ui.relayout();
    grip::connect(
        &ui,
        &library_grip,
        |_, s, x| s.library_width = x.clamp(LIBRARY.0, LIBRARY.1).round(),
        |s, d| s.library_width = d.library_width,
    );
    grip::connect(
        &ui,
        &companion_grip,
        |ui, s, x| s.companion_width = (ui.window.width() as f64 - x).clamp(COMPANION.0, COMPANION.1).round(),
        |s, d| s.companion_width = d.companion_width,
    );
    ui.narrow();
    ui.keys();
    library::connect(&ui);
    reader::connect(&ui);
    ask::connect(&ui);
    dictionary::connect(&ui);

    let last = page.unwrap_or_else(|| ui.settings.borrow().last.clone());
    ui.go(&last);
    ui.window.present();
    ui.reader.focus();
    appearance::prepare();
    // The handlers hold it weakly: it lives as long as its window
    let window = ui.window.clone();
    let alive = RefCell::new(Some(ui));
    window.connect_close_request(move |_| {
        if let Some(ui) = alive.take() {
            annotate::finish(&ui);
        }
        glib::Propagation::Proceed
    });
}

/// Whether to show the buttons of the window: tiling window managers, which
/// name no desktop, have no use for them.
pub fn buttons() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| !d.is_empty())
}

fn ui_font(s: &Settings) -> String {
    format!("{} {}", s.ui, s.ui_size)
}

impl Ui {
    /// All the texts, in the order of the shelves.
    pub fn works(&self) -> Rc<Vec<Work>> {
        self.works.borrow().clone()
    }

    /// Texts have come or gone, or were made anew.
    pub fn library_changed(self: &Rc<Self>) {
        match self.store.works() {
            Ok(works) => drop(self.works.replace(Rc::new(works))),
            Err(e) => eprintln!("triveni: {e}"),
        }
        library::rebuild(self);
        self.reload();
    }

    /// Our translation of these texts has come or gone (`there`): show it
    /// wherever DharmaNexus's was chosen, or that again.
    pub fn translated(self: &Rc<Self>, files: &[String], there: bool) {
        match self.store.works() {
            Ok(works) => drop(self.works.replace(Rc::new(works))),
            Err(e) => eprintln!("triveni: {e}"),
        }
        let (was, now) = if there { (store::NEXUS, store::OURS) } else { (store::OURS, store::NEXUS) };
        {
            let mut settings = self.settings.borrow_mut();
            for file in files {
                if let Some(chosen) = settings.versions.get_mut(file) {
                    let had = chosen.iter().any(|v| v == now);
                    chosen.retain(|v| !(had && v == was));
                    chosen.iter_mut().filter(|v| *v == was).for_each(|v| *v = now.into());
                }
            }
            settings.save();
        }
        library::show_found(self);
        let shown = self.page.borrow().as_ref().is_some_and(|p| files.contains(&p.work.file));
        if shown {
            self.reload();
        }
    }

    /// A page as the settings want its text.
    fn load(&self, file: &str, n: i64) -> Result<Option<triveni::store::Page>, String> {
        let mut page = self.store.page(file, n)?;
        if let Some(page) = page.as_mut().filter(|_| !self.settings.borrow().own_sandhi) {
            page.as_printed();
        }
        Ok(page)
    }

    /// Read the page again, at the same place; the talk about it stays.
    fn reload(self: &Rc<Self>) {
        let page = self.page.borrow().clone();
        if let Some(page) = page {
            match self.load(&page.work.file, page.n) {
                Ok(Some(page)) => {
                    self.page.replace(Some(Rc::new(page)));
                    reader::rewrite(self);
                    annotate::refresh(self);
                }
                Ok(None) => {}
                Err(e) => self.reader.say("This page could not be read", &e),
            }
        }
    }

    /// Apply the palette and the typefaces.
    pub fn restyle(&self) {
        let settings = self.settings.borrow();
        adw::StyleManager::default().set_color_scheme(match theme::palette(&settings.palette, true) {
            _ if settings.palette == theme::FOLLOWING => adw::ColorScheme::Default,
            Some(p) if p.dark => adw::ColorScheme::ForceDark,
            Some(_) => adw::ColorScheme::ForceLight,
            None => adw::ColorScheme::Default,
        });
        let now = (theme::css(&settings, !buttons(), adw::StyleManager::default().is_dark()), ui_font(&settings));
        self.css.load_from_string(&now.0);
        if let Some(s) = gtk::Settings::default() {
            s.set_gtk_font_name(Some(&now.1));
        }
        self.styled.replace(now);
    }

    /// The system turned dark or light.
    pub fn follow(&self) {
        if self.settings.borrow().palette == theme::FOLLOWING {
            self.restyle();
        }
    }

    /// Apply the widths.
    pub fn relayout(&self) {
        let settings = self.settings.borrow();
        self.library.set_max_sidebar_width(settings.library_width);
        self.companion.set_max_sidebar_width(settings.companion_width);
        self.reader.resize(settings.column, settings.share, settings.english_size);
    }

    pub fn change(self: &Rc<Self>, change: impl FnOnce(&mut Settings)) {
        let looks = |s: &Settings| (s.palette.clone(), (s.title_in_devanagari || s.author_in_devanagari).then(|| (s.title_face.clone(), s.title_in_devanagari, s.author_in_devanagari)), s.in_devanagari, s.in_wylie, s.on_top.clone());
        let before = looks(&self.settings.borrow());
        let sandhi = self.settings.borrow().own_sandhi;
        change(&mut self.settings.borrow_mut());
        self.settings.borrow().save();
        // A new style sheet is work for every widget there is
        let css = theme::css(&self.settings.borrow(), !buttons(), adw::StyleManager::default().is_dark());
        if *self.styled.borrow() != (css, ui_font(&self.settings.borrow())) {
            self.restyle();
        }
        self.relayout();
        let after = looks(&self.settings.borrow());
        // Answers have the colours in their markup
        if after.0 != before.0 {
            ask::repaint(self);
        }
        if self.settings.borrow().own_sandhi != sandhi {
            self.reload();
        } else if after != before {
            reader::rewrite(self);
            annotate::refresh(self);
        }
    }

    /// Fold the panes in as the window narrows.
    fn narrow(self: &Rc<Self>) {
        let below = |width: f64| {
            adw::Breakpoint::new(adw::BreakpointCondition::new_length(
                adw::BreakpointConditionLengthType::MaxWidth,
                width,
                adw::LengthUnit::Sp,
            ))
        };
        let medium = below(1180.0);
        medium.add_setter(&self.companion, "collapsed", Some(&true.to_value()));
        medium.add_setter(&self.companion, "show-sidebar", Some(&false.to_value()));
        let small = below(820.0);
        for pane in [&self.companion, &self.library] {
            small.add_setter(pane, "collapsed", Some(&true.to_value()));
            small.add_setter(pane, "show-sidebar", Some(&false.to_value()));
            small.add_setter(pane, "sidebar-width-fraction", Some(&0.85.to_value()));
        }
        for (stacked, connect) in [(true, true), (false, false)] {
            let ui = Rc::downgrade(self);
            let arrange = move |_: &adw::Breakpoint| {
                if let Some(ui) = ui.upgrade() {
                    ui.reader.stack_sides(stacked);
                }
            };
            if connect { small.connect_apply(arrange) } else { small.connect_unapply(arrange) };
        }
        self.window.add_breakpoint(medium);
        self.window.add_breakpoint(small);
    }

    fn keys(self: &Rc<Self>) {
        let action = |name: &str, keys: &[&str], run: fn(&Rc<Ui>)| {
            let action = gio::SimpleAction::new(name, None);
            let ui = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(ui) = ui.upgrade() {
                    run(&ui)
                }
            });
            self.window.add_action(&action);
            if let Some(app) = self.window.application() {
                app.set_accels_for_action(&format!("win.{name}"), keys);
            }
        };
        action("library", &["F9"], |ui| ui.library.set_show_sidebar(!ui.library.shows_sidebar()));
        action("companion", &["F10"], |ui| ui.companion.set_show_sidebar(!ui.companion.shows_sidebar()));
        action("find", &["<Control>k"], library::find);
        action("ask", &["<Control>l"], |ui| {
            ui.companion.set_show_sidebar(true);
            ui.ask.stack.set_visible_child_name("ask");
            ui.ask.entry.grab_focus();
        });
        action("appearance", &["<Control>comma"], appearance::show);
        action("translations", &["<Control><Shift>t"], manager::show);
        action("help", &["F1"], help::show);
        action("about", &[], about::show);
        action("next", &["<Alt>Right", "<Control>Page_Down"], |ui| ui.turn_page(1));
        action("previous", &["<Alt>Left", "<Control>Page_Up"], |ui| ui.turn_page(-1));
        action("larger", &["<Control>plus", "<Control>equal"], |ui| ui.zoom(1.0));
        action("smaller", &["<Control>minus"], |ui| ui.zoom(-1.0));
        action("underline", &["<Control>u"], annotate::underline);
        action("note", &["<Control>m"], annotate::write);
        action("script", &["<Control>d"], |ui| ui.change(|s| s.in_devanagari = !s.in_devanagari));
        action("wylie", &["<Control>t"], |ui| ui.change(|s| s.in_wylie = !s.in_wylie));
        action("quit", &["<Control>q"], |ui| ui.window.close());
    }

    fn zoom(self: &Rc<Self>, by: f64) {
        self.change(|s| {
            s.title_size = (s.title_size + by * 1.5).clamp(6.0, 100.0);
            s.author_size = (s.author_size + by).clamp(6.0, 60.0);
            s.sanskrit_size = (s.sanskrit_size + by).clamp(6.0, 40.0);
            for size in [&mut s.english_size, &mut s.tibetan_size, &mut s.chinese_size] {
                *size = (*size + by).clamp(6.0, 40.0);
            }
        });
    }

    /// Open a page: "text/number".
    pub fn go(self: &Rc<Self>, place: &str) {
        self.popup.hide();
        let (file, n) = place.rsplit_once('/').and_then(|(f, n)| Some((f, n.parse().ok()?))).unwrap_or((place, 0));
        let page = match self.load(file, n) {
            Ok(Some(page)) => Rc::new(page),
            Ok(None) => return self.reader.say("Not in the library", &format!("There is no page {} of {file} here.", n + 1)),
            Err(e) => return self.reader.say("This page could not be read", &e),
        };
        annotate::finish(self);
        self.page.replace(Some(page.clone()));
        reader::show_passages(self, &page);
        reader::show(self, &page);
        annotate::refresh(self);
        ask::show_source(self);
        ask::clear(self);
        self.window.set_title(Some(&format!("{} — Triveṇī", page.work.title)));
        self.settings.borrow_mut().last = format!("{file}/{n}");
        let new = self.settings.borrow().recent.first().is_none_or(|f| f != file);
        if new {
            self.settings.borrow_mut().opened(file);
        }
        self.settings.borrow().save();
        if new {
            library::opened(self);
        }
    }

    fn turn_page(self: &Rc<Self>, by: i32) {
        let at = self.reader.passages.selected() as i64 + by as i64;
        if at >= 0 && at < self.reader.passages.model().map_or(0, |m| m.n_items()) as i64 {
            self.reader.passages.set_selected(at as u32);
        }
    }
}
