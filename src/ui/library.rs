//! The shelves and their texts, and a search over them.

use super::Ui;
use adw::prelude::*;
use gtk::pango;
use triveni::settings::Settings;
use triveni::store::{Kind, Work};
use std::rc::Rc;

pub struct Library {
    pub view: adw::NavigationView,
    /// The starred texts, and those that we have translated.
    first: gtk::ListBox,
    categories: gtk::ListBox,
    search: gtk::SearchEntry,
    english: adw::ToggleGroup,
    status: gtk::Label,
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
        let search = gtk::SearchEntry::builder().placeholder_text("Text or author").build();
        let english = adw::ToggleGroup::builder().css_classes(["flat", "filter"]).build();
        for (name, label) in [("all", "All"), ("any", "English"), ("human", "Printed")] {
            english.add(adw::Toggle::builder().name(name).label(label).build());
        }
        english.set_active_name(Some("all"));
        let status = gtk::Label::builder().css_classes(["sync"]).xalign(0.0).build();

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
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .margin_start(14)
            .margin_end(14)
            .margin_top(8)
            .margin_bottom(10)
            .build();
        bottom.append(&status);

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
        bars.set_content(Some(&scrolled(&lists)));
        bars.add_bottom_bar(&bottom);
        let view = adw::NavigationView::new();
        view.add(&adw::NavigationPage::new(&bars, "Library"));
        Library { view, first, categories, search, english, status }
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

/// Letters without their marks, for one who types "vimalakirti".
fn bare(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'ā' => 'a', 'ī' => 'i', 'ū' => 'u', 'ṛ' | 'ṝ' => 'r', 'ḷ' | 'ḹ' => 'l', 'ṃ' | 'ṁ' => 'm', 'ḥ' => 'h',
            'ṅ' | 'ñ' | 'ṇ' => 'n', 'ṭ' => 't', 'ḍ' => 'd', 'ś' | 'ṣ' => 's',
            c => c,
        })
        .collect()
}

pub fn connect(ui: &Rc<Ui>) {
    let shelves = &ui.shelves;
    SHELVES.arrange(&shelves.categories);
    let order = ui.store.categories().unwrap_or_default();
    let names = ui.store.shelves().unwrap_or_default();
    let all: Rc<Vec<(String, Vec<Category>)>> = Rc::new(
        names.into_iter().enumerate().map(|(i, name)| (name, categories(&ui.works, &order, i))).filter(|(_, inside)| !inside.is_empty()).collect(),
    );
    for (i, (name, inside)) in all.iter().enumerate() {
        let count = inside.iter().map(|c| c.works.len()).sum();
        SHELVES.add(ui, &shelves.categories, i, &row(name, &texts(count)), name.clone());
    }
    let weak = Rc::downgrade(ui);
    let filter = (weak.clone(), all.clone());
    shelves.categories.set_filter_func(move |row| {
        let (Some(ui), Some((shelf, inside))) = (filter.0.upgrade(), filter.1.get(number(row))) else { return true };
        inside.iter().any(|c| has_wanted(&ui, shelf, c))
    });
    let sift = {
        let weak = weak.clone();
        move || {
            if let Some(ui) = weak.upgrade() {
                ui.shelves.categories.invalidate_filter();
                show_first(&ui);
            }
        }
    };
    let again = sift.clone();
    shelves.search.connect_search_changed(move |_| sift());
    shelves.english.connect_active_name_notify(move |_| again());
    FIRST.arrange(&shelves.first);
    opens_works(ui, &shelves.first);
    show_first(ui);
    shelves.categories.connect_row_activated(move |_, row| {
        match (weak.upgrade(), all.get(number(row))) {
            (Some(ui), Some((_, inside))) if inside.len() == 1 => show_works(&ui, &inside[0]),
            (Some(ui), Some((shelf, inside))) => show_categories(&ui, shelf, inside),
            _ => {}
        }
    });
    let read = ui.works.iter().filter(|w| w.english.is_some()).count();
    shelves.status.set_text(&format!("{} texts, {} with English", grouped(ui.works.len() as i64), grouped(read as i64)));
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

/// Whether a category has a text that the choice and the search above let through.
fn has_wanted(ui: &Ui, shelf: &str, c: &Category) -> bool {
    let english = ui.shelves.english.active_name();
    let wanted = bare(&ui.shelves.search.text());
    c.works.iter().map(|&w| &ui.works[w]).any(|w| {
        passes(w, english.as_deref()) && (wanted.is_empty() || bare(&format!("{shelf} {} {} {}", c.name, w.author, w.title)).contains(&wanted))
    })
}

/// The categories of a shelf that has more than one.
fn show_categories(ui: &Rc<Ui>, shelf: &str, inside: &[Category]) {
    let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
    CATEGORIES.arrange(&list);
    for (i, c) in inside.iter().enumerate().filter(|(_, c)| has_wanted(ui, shelf, c)) {
        CATEGORIES.add(ui, &list, i, &row(&c.name, &texts(c.works.len())), format!("{shelf}/{}", c.name));
    }
    let (weak, inside) = (Rc::downgrade(ui), inside.to_vec());
    list.connect_row_activated(move |_, row| {
        if let Some(ui) = weak.upgrade() {
            show_works(&ui, &inside[number(row)]);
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
            open_work(&ui, &ui.works[number(row)].file);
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
    let wanted = bare(&ui.shelves.search.text());
    for (i, work) in ui.works.iter().enumerate().filter(|(_, w)| is_first(w, &starred)) {
        if passes(work, chosen.as_deref()) && bare(&format!("{} {} {}", work.category, work.author, work.title)).contains(&wanted) {
            FIRST.add(ui, list, i, &row(&work.title, &more(work)), work.file.clone());
        }
    }
    list.set_visible(list.first_child().is_some());
}

fn show_works(ui: &Rc<Ui>, category: &Category) {
    let list = gtk::ListBox::builder().css_classes(["navigation-sidebar"]).build();
    WORKS.arrange(&list);
    let chosen = ui.shelves.english.active_name();
    let wanted = bare(&ui.shelves.search.text());
    // Those that match the search, or all if the category itself does
    let matches = |w: &Work| wanted.is_empty() || bare(&format!("{} {}", w.author, w.title)).contains(&wanted);
    let some = category.works.iter().any(|&w| matches(&ui.works[w]));
    for &i in &category.works {
        let work = &ui.works[i];
        if passes(work, chosen.as_deref()) && (!some || matches(work)) {
            WORKS.add(ui, &list, i, &row(&work.title, &more(work)), work.file.clone());
        }
    }
    opens_works(ui, &list);
    push(ui, &category.name, &list);
}

/// Open a text at its beginning.
fn open_work(ui: &Rc<Ui>, file: &str) {
    ui.go(&format!("{file}/0"));
    if ui.library.is_collapsed() {
        ui.library.set_show_sidebar(false);
    }
}

/// Titles that start with what was typed come first, then those where every
/// word of it starts one.
fn rank(key: &str, title: &str, words: &[String]) -> u8 {
    let starts = |w: &String| key.split(|c: char| !c.is_alphanumeric()).any(|k| k.starts_with(w.as_str()));
    match words.first() {
        Some(first) if bare(title).starts_with(first.as_str()) => 0,
        Some(_) if words.iter().all(starts) => 1,
        _ => 2,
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

    let all: Rc<Vec<(String, String, String, String)>> = Rc::new(
        ui.works
            .iter()
            .map(|w| {
                let more = if w.author.is_empty() { w.category.clone() } else { format!("{} · {}", w.author, w.category) };
                (bare(&format!("{} {}", w.author, w.title)), w.title.clone(), more, w.file.clone())
            })
            .collect(),
    );
    let fill = {
        let (list, all) = (list.clone(), all.clone());
        move |text: &str| {
            list.remove_all();
            let words: Vec<String> = bare(text).split_whitespace().map(String::from).collect();
            let mut found: Vec<_> =
                all.iter().filter(|(key, ..)| words.iter().all(|w| key.contains(w))).collect();
            found.sort_by_key(|(key, title, ..)| rank(key, title, &words));
            for (_, title, author, id) in found.into_iter().take(40) {
                let row = row(title, author);
                row.set_widget_name(id);
                list.append(&row);
            }
            list.select_row(list.row_at_index(0).as_ref());
        }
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
    fn titles_starting_with_the_words_come_first() {
        let words = ["rep".to_string()];
        assert_eq!(rank("plato republic", "Republic", &words), 0);
        assert_eq!(rank("tertullian on repentance", "On Repentance", &words), 1);
        assert_eq!(rank("ausonius protrepticus", "Protrepticus", &words), 2);
        let mut work = Work { id: 1, file: "a".into(), shelf: 0, category: String::new(), author: String::new(), title: String::new(), english: Some(Kind::Nexus) };
        assert!(!is_first(&work, &["b".into()]) && is_first(&work, &["a".into()]));
        work.english = Some(Kind::Ours);
        assert!(is_first(&work, &[]));
        work.category = "B".into();
        let order = [(0, "A".to_string()), (0, "B".to_string()), (1, "B".to_string())];
        let found = categories(&[work], &order, 0);
        assert!(found.len() == 1 && found[0].name == "B" && found[0].works == [0]);
        assert_eq!(grouped(60571), "60\u{202f}571");
        assert_eq!(rank("vyasa mahabharata", "Mahābhārata", &["mahabh".to_string()]), 0);
    }
}
