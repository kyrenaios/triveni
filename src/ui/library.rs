//! The shelves and their texts, and a search over them.

use super::Ui;
use adw::prelude::*;
use gtk::pango;
use triveni::search::Index;
use triveni::settings::Settings;
use triveni::store::{Kind, Work};
use std::cell::RefCell;
use std::rc::Rc;

type Shelves = Rc<Vec<(String, Vec<Category>)>>;

pub struct Library {
    pub view: adw::NavigationView,
    /// The starred texts, and those that we have translated.
    first: gtk::ListBox,
    categories: gtk::ListBox,
    /// The texts that have what is typed above. They take the place of the shelves.
    found: gtk::ListBox,
    nothing: gtk::Label,
    scroll: gtk::ScrolledWindow,
    index: RefCell<Option<Index>>,
    /// The shelves that have texts, with their categories.
    all: RefCell<Shelves>,
    search: gtk::SearchEntry,
    english: adw::ToggleGroup,
    status: gtk::Label,
    /// To the downloads. It stands out when newer texts are out.
    more: gtk::Button,
}

fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(child)
        .build()
}

fn row(title: &str, subtitle: &str) -> gtk::ListBoxRow {
    let lines = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .margin_top(5)
        .margin_bottom(5)
        .build();
    lines.append(&gtk::Label::builder().label(title).xalign(0.0).ellipsize(pango::EllipsizeMode::End).build());
    if !subtitle.is_empty() {
        lines.append(
            &gtk::Label::builder()
                .label(subtitle)
                .xalign(0.0)
                .ellipsize(pango::EllipsizeMode::End)
                .css_classes(["caption", "dim-label"])
                .build(),
        );
    }
    gtk::ListBoxRow::builder().child(&lines).tooltip_text(title).build()
}

/// A list of which some are favorites.
#[derive(Clone, Copy)]
struct Shelf {
    favorites: fn(&mut Settings) -> &mut Vec<String>,
    /// The heading of the favorites, and of those that are not.
    headings: [&'static str; 2],
    /// Whether the others have their heading where there are no favorites.
    always: bool,
}

const FIRST: Shelf = Shelf { favorites: |s| &mut s.favorite_works, headings: ["Starred", "Our translations"], always: true };
const SHELVES: Shelf = Shelf { favorites: |s| &mut s.favorite_categories, headings: ["Starred shelves", "All shelves"], always: true };
const CATEGORIES: Shelf = Shelf { favorites: |s| &mut s.favorite_categories, headings: ["Starred", "All"], always: false };
const WORKS: Shelf = Shelf { favorites: |s| &mut s.favorite_works, headings: ["Starred", "All texts"], always: false };

/// The favorites have a star and are first, under a heading of their own.
/// The rest of the order is that in which rows are added.
fn is_favorite(row: &gtk::ListBoxRow) -> bool {
    row.has_css_class("favorite")
}

impl Shelf {
    /// Sort the list by this. The rows' names are their numbers, in order.
    fn arrange(self, list: &gtk::ListBox) {
        list.set_sort_func(|a, b| (!is_favorite(a), number(a)).cmp(&(!is_favorite(b), number(b))).into());
        list.set_header_func(move |row, before| {
            let heading = match (is_favorite(row), before.map(is_favorite)) {
                (true, None) => Some(self.headings[0]),
                (false, Some(true)) => Some(self.headings[1]),
                (false, None) if self.always => Some(self.headings[1]),
                _ => None,
            };
            let header = heading.map(|h| gtk::Label::builder().label(h).xalign(0.0).css_classes(["shelf"]).build());
            row.set_header(header.as_ref());
        });
    }

    /// Add the row of this number, with a star to click.
    fn add(self, ui: &Rc<Ui>, list: &gtk::ListBox, number: usize, row: &gtk::ListBoxRow, key: String) {
        row.set_widget_name(&number.to_string());
        let star = gtk::Button::builder().css_classes(["flat", "circular", "star"]).valign(gtk::Align::Center).focus_on_click(false).build();
        let mark = |row: &gtk::ListBoxRow, star: &gtk::Button, on: bool| {
            star.set_icon_name(if on { "starred-symbolic" } else { "non-starred-symbolic" });
            star.set_tooltip_text(Some(if on { "Take the star away" } else { "Star it: it comes first" }));
            if on { star.add_css_class("on") } else { star.remove_css_class("on") }
            if on { row.add_css_class("favorite") } else { row.remove_css_class("favorite") }
        };
        mark(row, &star, (self.favorites)(&mut ui.settings.borrow_mut()).contains(&key));
        if let Some(lines) = row.child() {
            row.set_child(gtk::Widget::NONE);
            lines.set_hexpand(true);
            let both = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            both.append(&lines);
            both.append(&star);
            row.set_child(Some(&both));
        }
        let (weak, of) = (Rc::downgrade(ui), row.downgrade());
        star.connect_clicked(move |star| {
            let (Some(ui), Some(row)) = (weak.upgrade(), of.upgrade()) else { return };
            let on = Settings::toggle((self.favorites)(&mut ui.settings.borrow_mut()), &key);
            ui.settings.borrow().save();
            mark(&row, star, on);
            row.changed();
            if let Some(list) = row.parent().and_downcast::<gtk::ListBox>() {
                list.invalidate_headers();
            }
            // Not while this row, which may be one of them, is at work
            gtk::glib::idle_add_local_once(move || show_first(&ui));
        });
        list.append(row);
    }
}

fn number(row: &gtk::ListBoxRow) -> usize {
    row.widget_name().parse().unwrap_or(usize::MAX)
}

impl Library {
    pub fn new() -> Library {
        let categories = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
        let first = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
        let lists = gtk::Box::new(gtk::Orientation::Vertical, 0);
        lists.append(&first);
        lists.append(&categories);
        let found = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).visible(false).build();
        let nothing = gtk::Label::builder().wrap(true).margin_top(24).margin_start(14).margin_end(14).css_classes(["dim-label"]).visible(false).build();
        lists.append(&found);
        lists.append(&nothing);
        let scroll = scrolled(&lists);
        let search = gtk::SearchEntry::builder().placeholder_text("Text or author").build();
        let english = adw::ToggleGroup::builder().css_classes(["flat", "filter"]).build();
        for (name, label) in [("all", "All"), ("any", "English"), ("human", "Printed"), ("recent", "Recent")] {
            english.add(adw::Toggle::builder().name(name).label(label).build());
        }
        english.set_active_name(Some("all"));
        let status = gtk::Label::builder().css_classes(["sync"]).xalign(0.0).hexpand(true).ellipsize(pango::EllipsizeMode::End).build();

        let top = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_start(10)
            .margin_end(10)
            .margin_bottom(6)
            .build();
        top.append(&search);
        top.append(&english);
        let bottom = gtk::Box::builder()
            .spacing(4)
            .margin_start(14)
            .margin_end(8)
            .margin_top(4)
            .margin_bottom(6)
            .build();
        bottom.append(&status);
        let more = gtk::Button::builder().icon_name("folder-download-symbolic").action_name("win.translations").build();
        bottom.append(&more);
        bottom.append(&gtk::Button::builder().icon_name("help-browser-symbolic").tooltip_text("Help (F1)").css_classes(["flat"]).action_name("win.help").build());

        let bars = adw::ToolbarView::new();
        let header = adw::HeaderBar::builder().show_end_title_buttons(false).build();
        header.pack_end(
            &gtk::Button::builder()
                .icon_name("system-search-symbolic")
                .tooltip_text("Go to a text (Ctrl+K)")
                .action_name("win.find")
                .build(),
        );
        bars.add_top_bar(&header);
        bars.add_top_bar(&top);
        bars.set_content(Some(&scroll));
        bars.add_bottom_bar(&bottom);
        let view = adw::NavigationView::new();
        view.add(&adw::NavigationPage::with_tag(&bars, "Library", "shelves"));
        Library { view, first, categories, found, nothing, scroll, index: RefCell::default(), all: RefCell::default(), search, english, status, more }
    }
}

/// A part of a shelf, and its texts.
#[derive(Clone)]
struct Category {
    name: String,
    works: Vec<usize>,
}

/// The categories of a shelf, in their order, without the empty ones.
fn categories(works: &[Work], order: &[(usize, String)], shelf: usize) -> Vec<Category> {
    let of = |name: &str| works.iter().enumerate().filter(|(_, w)| w.shelf == shelf && w.category == name).map(|(i, _)| i).collect();
    order
        .iter()
        .filter(|(s, _)| *s == shelf)
        .map(|(_, name)| Category { name: name.clone(), works: of(name) })
        .filter(|c| !c.works.is_empty())
        .collect()
}

/// What the choice above the list lets through.
fn passes(work: &Work, english: Option<&str>) -> bool {
    match english {
        // And ours, which are few
        Some("human") => matches!(work.english, Some(Kind::Human | Kind::Ours)),
        Some("any") => work.english.is_some(),
        _ => true,
    }
}

/// The most texts to list for a search.
const MOST: usize = 100;

/// The numbers of the texts whose title or author is like this, best first.
fn matching(ui: &Ui, typed: &str) -> Vec<usize> {
    ui.shelves.index.borrow_mut().get_or_insert_with(|| Index::new(&ui.works())).find(typed)
}

/// List what the search finds, or the shelves if there is no search.
pub fn show_found(ui: &Rc<Ui>) {
    let shelves = &ui.shelves;
    let typed = shelves.search.text();
    let searching = !typed.trim().is_empty();
    let chosen = shelves.english.active_name();
    let recent = chosen.as_deref() == Some("recent");
    shelves.found.remove_all();
    shelves.found.set_visible(searching || recent);
    shelves.nothing.set_visible(false);
    shelves.categories.set_visible(!searching && !recent);
    if !searching && !recent {
        show_first(ui);
        let read = ui.works().iter().filter(|w| w.english.is_some()).count();
        shelves.status.set_text(&format!("{} texts, {} with English", grouped(ui.works().len() as i64), grouped(read as i64)));
        return;
    }
    shelves.first.set_visible(false);
    let all = if searching { matching(ui, &typed) } else { (0..ui.works().len()).collect() };
    let found: Vec<usize> = if recent {
        let works = ui.works();
        let place: std::collections::HashMap<&str, usize> = all.iter().map(|&i| (works[i].file.as_str(), i)).collect();
        ui.settings.borrow().recent.iter().filter_map(|f| place.get(f.as_str()).copied()).collect()
    } else {
        all.iter().copied().filter(|&i| passes(&ui.works()[i], chosen.as_deref())).collect()
    };
    for &i in found.iter().take(MOST) {
        let work = &ui.works()[i];
        WORKS.add(ui, &shelves.found, i, &row(&work.title, &more(work)), work.file.clone());
    }
    // (The list would throw out a placeholder with its rows)
    shelves.nothing.set_visible(found.is_empty());
    shelves.nothing.set_text(&match all.len() {
        _ if recent && !searching => "The texts you open are listed here".to_string(),
        n if recent && n > 0 => format!("{} found, but none opened lately", texts(n)),
        0 => "No title or author like this".to_string(),
        n => format!("{} found, but not with this English", texts(n)),
    });
    shelves.status.set_text(&match found.len() {
        n if n > MOST => format!("The first {MOST} of {} found", texts(n)),
        n if recent && !searching => format!("{} opened lately", texts(n)),
        n => format!("{} found", texts(n)),
    });
    shelves.scroll.vadjustment().set_value(0.0);
}

/// A text was opened: it is the first of the recent ones.
pub fn opened(ui: &Rc<Ui>) {
    if ui.shelves.english.active_name().as_deref() != Some("recent") {
        return;
    }
    // Not under the click that opens it
    let weak = Rc::downgrade(ui);
    gtk::glib::idle_add_local_once(move || {
        if let Some(ui) = weak.upgrade() {
            show_found(&ui);
        }
    });
}

/// List the shelves.
fn fill(ui: &Rc<Ui>) {
    let newer = super::downloads::behind(ui);
    ui.shelves.more.set_css_classes(&[if newer { "suggested-action" } else { "flat" }]);
    ui.shelves.more.set_tooltip_text(Some(if newer { "Newer texts are out (Ctrl+Shift+T)" } else { "Download texts, and our translations (Ctrl+Shift+T)" }));
    let shelves = &ui.shelves;
    let order = ui.store.categories().unwrap_or_default();
    let names = ui.store.shelves().unwrap_or_default();
    let all: Shelves = Rc::new(
        names.into_iter().enumerate().map(|(i, name)| (name, categories(&ui.works(), &order, i))).filter(|(_, inside)| !inside.is_empty()).collect(),
    );
    shelves.all.replace(all.clone());
    shelves.categories.remove_all();
    for (i, (name, inside)) in all.iter().enumerate() {
        let count = inside.iter().map(|c| c.works.len()).sum();
        SHELVES.add(ui, &shelves.categories, i, &row(name, &texts(count)), name.clone());
    }
}

/// The library has other texts than before.
pub fn rebuild(ui: &Rc<Ui>) {
    ui.shelves.index.take();
    // The lists further in are of the texts that were
    ui.shelves.view.pop_to_tag("shelves");
    fill(ui);
    show_found(ui);
}

pub fn connect(ui: &Rc<Ui>) {
    let shelves = &ui.shelves;
    SHELVES.arrange(&shelves.categories);
    fill(ui);
    let weak = Rc::downgrade(ui);
    let filter = weak.clone();
    shelves.categories.set_filter_func(move |row| {
        let Some(ui) = filter.upgrade() else { return true };
        let all = ui.shelves.all.borrow().clone();
        let Some((_, inside)) = all.get(number(row)) else { return true };
        inside.iter().any(|c| has_wanted(&ui, c))
    });
    let sift = {
        let weak = weak.clone();
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.shelves.categories.invalidate_filter();
                show_found(&ui);
            }
        }
    };
    let again = sift.clone();
    shelves.search.connect_search_changed(move |_| sift());
    shelves.search.connect_stop_search(|search| search.set_text(""));
    let enter = weak.clone();
    shelves.search.connect_activate(move |_| {
        if let Some(ui) = enter.upgrade() {
            // The list may be a few letters behind
            show_found(&ui);
            if let Some(row) = ui.shelves.found.row_at_index(0) {
                open_work(&ui, &ui.works()[number(&row)].file);
            }
        }
    });
    shelves.english.connect_active_name_notify(move |_| again());
    FIRST.arrange(&shelves.first);
    opens_works(ui, &shelves.first);
    opens_works(ui, &shelves.found);
    show_found(ui);
    shelves.categories.connect_row_activated(move |_, row| {
        let Some(ui) = weak.upgrade() else { return };
        let all = ui.shelves.all.borrow().clone();
        match all.get(number(row)) {
            Some((_, inside)) if inside.len() == 1 => show_works(&ui, &inside[0]),
            Some((shelf, inside)) => show_categories(&ui, shelf, inside),
            None => {}
        }
    });
}

fn grouped(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

fn english(work: &Work) -> &'static str {
    match work.english {
        Some(Kind::Ours) => "English, ours",
        Some(Kind::Human) => "English",
        Some(_) => "AI English",
        None => "Sanskrit only",
    }
}

fn texts(n: usize) -> String {
    if n == 1 { "1 text".into() } else { format!("{} texts", grouped(n as i64)) }
}

/// Whether a category has a text that the choice above lets through.
fn has_wanted(ui: &Ui, c: &Category) -> bool {
    let english = ui.shelves.english.active_name();
    c.works.iter().any(|&w| passes(&ui.works()[w], english.as_deref()))
}

/// What to list of a shelf: its categories, but one row for those that are
/// parts of the same ("Prajñāpāramitā/Fragments"), with the parts inside.
fn parts(inside: &[Category]) -> Vec<(String, Vec<Category>)> {
    let mut out: Vec<(String, Vec<Category>)> = Vec::new();
    for c in inside {
        let Some((whole, part)) = c.name.split_once('/') else {
            out.push((c.name.clone(), vec![c.clone()]));
            continue;
        };
        let part = Category { name: part.into(), works: c.works.clone() };
        match out.iter_mut().find(|(name, _)| name == whole) {
            Some((_, parts)) => parts.push(part),
            None => out.push((whole.into(), vec![part])),
        }
    }
    out
}

/// The categories of a shelf that has more than one.
fn show_categories(ui: &Rc<Ui>, shelf: &str, inside: &[Category]) {
    let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
    CATEGORIES.arrange(&list);
    let all = parts(inside);
    for (i, (name, parts)) in all.iter().enumerate().filter(|(_, (_, parts))| parts.iter().any(|c| has_wanted(ui, c))) {
        let count = parts.iter().map(|c| c.works.len()).sum();
        CATEGORIES.add(ui, &list, i, &row(name, &texts(count)), format!("{shelf}/{name}"));
    }
    let weak = Rc::downgrade(ui);
    list.connect_row_activated(move |_, row| {
        let (Some(ui), (name, parts)) = (weak.upgrade(), &all[number(row)]) else { return };
        match parts.as_slice() {
            [one] => show_works(&ui, one),
            parts => show_categories(&ui, name, parts),
        }
    });
    push(ui, shelf, &list);
}

fn push(ui: &Ui, title: &str, list: &gtk::ListBox) {
    let bars = adw::ToolbarView::new();
    bars.add_top_bar(&adw::HeaderBar::builder().show_end_title_buttons(false).build());
    bars.set_content(Some(&scrolled(list)));
    ui.shelves.view.push(&adw::NavigationPage::new(&bars, title));
}

/// What the row of a text says below its title.
fn more(work: &Work) -> String {
    let all: Vec<&str> = [work.author.as_str(), english(work)].into_iter().filter(|t| !t.is_empty()).collect();
    all.join(" · ")
}

fn opens_works(ui: &Rc<Ui>, list: &gtk::ListBox) {
    let weak = Rc::downgrade(ui);
    list.connect_row_activated(move |_, row| {
        if let Some(ui) = weak.upgrade() {
            open_work(&ui, &ui.works()[number(row)].file);
        }
    });
}

/// Whether a text is above all the shelves: a starred one, or one of ours.
fn is_first(work: &Work, starred: &[String]) -> bool {
    work.english == Some(Kind::Ours) || starred.contains(&work.file)
}

/// List the texts that are above all the shelves.
fn show_first(ui: &Rc<Ui>) {
    let list = &ui.shelves.first;
    list.remove_all();
    let starred = ui.settings.borrow().favorite_works.clone();
    let chosen = ui.shelves.english.active_name();
    for (i, work) in ui.works().iter().enumerate().filter(|(_, w)| is_first(w, &starred)) {
        if passes(work, chosen.as_deref()) {
            FIRST.add(ui, list, i, &row(&work.title, &more(work)), work.file.clone());
        }
    }
    // A search takes their place
    list.set_visible(list.first_child().is_some() && !ui.shelves.found.is_visible());
}

fn show_works(ui: &Rc<Ui>, category: &Category) {
    let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
    WORKS.arrange(&list);
    let chosen = ui.shelves.english.active_name();
    for &i in &category.works {
        let work = &ui.works()[i];
        if passes(work, chosen.as_deref()) {
            WORKS.add(ui, &list, i, &row(&work.title, &more(work)), work.file.clone());
        }
    }
    opens_works(ui, &list);
    push(ui, &category.name, &list);
}

/// Open a text at its beginning.
pub fn open_work(ui: &Rc<Ui>, file: &str) {
    ui.go(&format!("{file}/0"));
    if ui.library.is_collapsed() {
        ui.library.set_show_sidebar(false);
    }
}

/// Go to a text by a few letters of its title or author.
pub fn find(ui: &Rc<Ui>) {
    let entry = gtk::SearchEntry::builder()
        .placeholder_text("Go to a text…")
        .margin_top(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.append(&entry);
    content.append(&scrolled(&list));
    let dialog = adw::Dialog::builder().title("Go to a text").content_width(520).content_height(460).child(&content).build();

    let weak = Rc::downgrade(ui);
    let shown = list.clone();
    let fill = move |text: &str| {
        let Some(ui) = weak.upgrade() else { return };
        shown.remove_all();
        let works = ui.works();
        for work in matching(&ui, text).into_iter().take(40).map(|i| &works[i]) {
            let category = work.category.replace('/', " · ");
            let row = row(&work.title, &if work.author.is_empty() { category } else { format!("{} · {category}", work.author) });
            row.set_widget_name(&work.file);
            shown.append(&row);
        }
        shown.select_row(shown.row_at_index(0).as_ref());
    };
    fill("");
    entry.connect_search_changed(move |e| fill(&e.text()));
    let first = list.clone();
    entry.connect_activate(move |_| {
        if let Some(row) = first.selected_row() {
            row.activate();
        }
    });
    let (weak, close) = (Rc::downgrade(ui), dialog.clone());
    list.connect_row_activated(move |_, row| {
        close.close();
        if let Some(ui) = weak.upgrade() {
            open_work(&ui, &row.widget_name());
        }
    });
    dialog.set_focus(Some(&entry));
    dialog.present(Some(&ui.window));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ours_and_the_starred_are_first() {
        let mut work = Work { id: 1, file: "a".into(), shelf: 0, category: String::new(), author: String::new(), title: String::new(), english: Some(Kind::Nexus) };
        assert!(!is_first(&work, &["b".into()]) && is_first(&work, &["a".into()]));
        work.english = Some(Kind::Ours);
        assert!(is_first(&work, &[]));
        work.category = "B".into();
        let order = [(0, "A".to_string()), (0, "B".to_string()), (1, "B".to_string())];
        let found = categories(&[work], &order, 0);
        assert!(found.len() == 1 && found[0].name == "B" && found[0].works == [0]);
        let named = |name: &str| Category { name: name.into(), works: vec![0] };
        let all = parts(&[named("P/One"), named("P/Two"), named("Sūtras")]);
        assert_eq!(all.iter().map(|(name, p)| (name.as_str(), p.len())).collect::<Vec<_>>(), [("P", 2), ("Sūtras", 1)]);
        assert_eq!(all[0].1[1].name, "Two");
        assert_eq!(grouped(60571), "60\u{202f}571");
    }
}
