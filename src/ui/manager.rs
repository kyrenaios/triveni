//! What the library has beside what came with it: texts downloaded from their
//! sources, and our own translations, which come in and go out, one text or all.

use super::Ui;
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use triveni::markup::escape;
use triveni::ours::{self, Entry};
use triveni::sources::Have;
use triveni::store::Found;

/// The window of the translations, as long as it is open.
#[derive(Clone)]
struct Manager {
    ui: Weak<Ui>,
    dialog: adw::Dialog,
    toasts: adw::ToastOverlay,
    stack: gtk::Stack,
    list: gtk::ListBox,
    export: gtk::Button,
    banner: adw::Banner,
    /// Those that GitHub has newer: the text, its title and what is here.
    newer: Rc<RefCell<Vec<(String, String, Have)>>>,
}

pub fn show(ui: &Rc<Ui>) {
    let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).valign(gtk::Align::Start).build();
    let note = gtk::Label::builder()
        .label("These are shown in place of DharmaNexus's English. Where one is not finished, the rows it lacks still have DharmaNexus's.")
        .wrap(true)
        .xalign(0.0)
        .css_classes(["dim-label"])
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(14)
        .margin_top(12)
        .margin_bottom(18)
        .margin_start(18)
        .margin_end(18)
        .build();
    content.append(&note);
    content.append(&list);
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&content).build();
    let none = adw::StatusPage::builder()
        .title("No translations of ours")
        .description("All texts have DharmaNexus's English, if there is any. Import a text (.json) or a database of them (.sqlite).")
        .build();
    let stack = gtk::Stack::new();
    stack.add_named(&scroll, Some("list"));
    stack.add_named(&none, Some("none"));

    let import = gtk::Button::builder().label("Import…").tooltip_text("Take in texts (.json) or a database (.sqlite)").build();
    let export = gtk::Button::builder().label("Export all…").tooltip_text("Write all of them to one database").build();
    let header = adw::HeaderBar::new();
    header.pack_start(&import);
    header.pack_start(&export);
    let pages = adw::ViewStack::new();
    let switcher = adw::ViewSwitcher::builder().stack(&pages).policy(adw::ViewSwitcherPolicy::Wide).build();
    header.set_title_widget(Some(&switcher));
    let bars = adw::ToolbarView::new();
    bars.add_top_bar(&header);
    bars.set_content(Some(&pages));
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&bars));
    let dialog = adw::Dialog::builder().title("Texts and translations").content_width(860).content_height((ui.window.height() * 9 / 10).clamp(420, 760)).child(&toasts).build();

    let banner = adw::Banner::builder().button_label("Update…").build();
    let ours = gtk::Box::new(gtk::Orientation::Vertical, 0);
    ours.append(&banner);
    stack.set_vexpand(true);
    ours.append(&stack);

    let m = Manager { ui: Rc::downgrade(ui), dialog, toasts, stack, list, export, banner, newer: Rc::default() };
    m.fill();
    let of = m.clone();
    m.banner.connect_button_clicked(move |_| of.ask_update());
    let of = m.clone();
    import.connect_clicked(move |_| of.choose_import());
    let of = m.clone();
    m.export.connect_clicked(move |_| of.choose_export(None));
    let of = m.clone();
    let downloads = super::downloads::Page::new(ui, move |heading, body| of.warn(heading, body));
    pages.add_titled_with_icon(&downloads.view, Some("downloads"), "Downloads", "folder-download-symbolic");
    let tab = pages.add_titled_with_icon(&ours, Some("ours"), "Our translations", "document-edit-symbolic");
    // The tab tells of it, for the window opens with the other
    m.banner.connect_revealed_notify(move |banner| tab.set_needs_attention(banner.is_revealed()));
    m.look_for_newer();
    // Import and export are for the translations
    let which = [import, m.export.clone()];
    let show = move |pages: &adw::ViewStack| {
        let ours = pages.visible_child_name().as_deref() == Some("ours");
        which.iter().for_each(|b| b.set_visible(ours));
    };
    show(&pages);
    pages.connect_visible_child_notify(show);
    m.dialog.present(Some(&ui.window));
}

fn texts(n: usize) -> String {
    if n == 1 { "1 translation".into() } else { format!("{n} translations") }
}

/// What is said of one that GitHub has newer, and whether to take it in unless
/// the user says otherwise.
fn offered(have: Have) -> (&'static str, bool) {
    match have {
        Have::Older => ("Newer than yours", true),
        Have::Nothing => ("You do not have it", true),
        Have::Changed => ("Yours was changed, or is from elsewhere: it would be replaced", false),
    }
}

/// What the row of a text says below its title.
fn more(entry: &Entry) -> String {
    let share = if entry.filled >= 0.9995 { "complete".to_string() } else { format!("{:.0}% of the rows", (entry.filled * 100.0).floor()) };
    [share.as_str(), &entry.models, &entry.day].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
}

fn filter(name: &str, patterns: &[&str]) -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(name));
    patterns.iter().for_each(|p| filter.add_pattern(p));
    filter
}

impl Manager {
    fn say(&self, what: &str) {
        self.toasts.add_toast(adw::Toast::builder().title(escape(what)).timeout(5).build());
    }

    /// Say what went wrong, for as long as it takes to read it.
    fn warn(&self, heading: &str, body: &str) {
        let alert = adw::AlertDialog::new(Some(heading), Some(body));
        alert.add_response("close", "Close");
        alert.present(Some(&self.dialog));
    }

    fn fill(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        self.list.remove_all();
        let entries = ui.store.ours.entries().unwrap_or_else(|e| {
            self.warn("Our translations could not be read", &e);
            Vec::new()
        });
        self.stack.set_visible_child_name(if entries.is_empty() { "none" } else { "list" });
        self.export.set_sensitive(!entries.is_empty());
        let works = ui.works();
        for entry in entries {
            let work = works.iter().find(|w| w.file == entry.file);
            // One that the library has lost can still be exported
            let title = work.map_or(entry.file.clone(), |w| w.title.clone());
            let row = adw::ActionRow::builder().title(escape(&title)).subtitle(escape(&more(&entry))).activatable(work.is_some()).build();
            row.set_tooltip_text(work.map(|_| "Open the text"));
            let button = |icon: &str, tip: &str| {
                let button = gtk::Button::builder().icon_name(icon).tooltip_text(tip).valign(gtk::Align::Center).css_classes(["flat"]).build();
                row.add_suffix(&button);
                button
            };
            let (of, file) = (self.clone(), entry.file.clone());
            button("document-save-symbolic", "Export this text").connect_clicked(move |_| of.choose_export(Some(&file)));
            let (of, file) = (self.clone(), entry.file.clone());
            button("user-trash-symbolic", "Remove: DharmaNexus's English comes back").connect_clicked(move |_| of.ask_remove(&file, &title));
            let of = self.clone();
            row.connect_activated(move |_| {
                of.dialog.close();
                if let Some(ui) = of.ui.upgrade() {
                    super::library::open_work(&ui, &entry.file);
                }
            });
            self.list.append(&row);
        }
    }

    /// Ask GitHub, quietly, whether it has newer ones of texts that are here.
    fn look_for_newer(&self) {
        let of = self.clone();
        glib::spawn_future_local(async move {
            let answer = super::downloads::run(&["ours"], None, |_, _| {}).await;
            let Some(ui) = of.ui.upgrade() else { return };
            let found = answer.unwrap_or_else(|e| {
                eprintln!("triveni: our translations on GitHub: {e}");
                Default::default()
            });
            let works = ui.works();
            let newer: Vec<_> = found.ours.into_iter().filter_map(|(file, have)| works.iter().find(|w| w.file == file).map(|w| (file, w.title.clone(), have))).collect();
            // What the user has changed is offered, but is no news
            let news = newer.iter().filter(|n| n.2 != Have::Changed).count();
            of.banner.set_title(&match news {
                1 => "New on GitHub: 1 translation".to_string(),
                n => format!("New on GitHub: {n} translations"),
            });
            of.newer.replace(newer);
            of.banner.set_revealed(news > 0);
        });
    }

    /// Show which there are, to choose from.
    fn ask_update(&self) {
        let list = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
        let mut checks = Vec::new();
        for (file, title, have) in self.newer.borrow().iter() {
            let (said, wanted) = offered(*have);
            let check = gtk::CheckButton::builder().active(wanted).valign(gtk::Align::Center).build();
            let row = adw::ActionRow::builder().title(escape(title)).subtitle(said).activatable_widget(&check).build();
            row.add_prefix(&check);
            list.append(&row);
            checks.push((file.clone(), check));
        }
        let alert = adw::AlertDialog::new(Some("Update our translations?"), Some("They come from Triveṇī's page on GitHub. Your notes stay."));
        alert.set_extra_child(Some(&list));
        alert.add_responses(&[("cancel", "Cancel"), ("update", "Update")]);
        alert.set_response_appearance("update", adw::ResponseAppearance::Suggested);
        alert.set_default_response(Some("update"));
        alert.set_close_response("cancel");
        let of = self.clone();
        glib::spawn_future_local(async move {
            if alert.choose_future(Some(&of.dialog)).await != "update" {
                return;
            }
            let files: Vec<String> = checks.into_iter().filter(|(_, c)| c.is_active()).map(|(f, _)| f).collect();
            if !files.is_empty() {
                of.update(files).await;
            }
        });
    }

    async fn update(&self, files: Vec<String>) {
        self.banner.set_sensitive(false);
        let mut args = vec!["ours", "--texts"];
        args.extend(files.iter().map(String::as_str));
        let done = super::downloads::run(&args, None, |_, _| {}).await;
        self.banner.set_sensitive(true);
        let Some(ui) = self.ui.upgrade() else { return };
        match done {
            Err(e) => self.warn("The translations did not come", &format!("{e}

Yours are as they were.")),
            Ok(answer) => {
                let (found, wrong) = look(&ui, &answer.files);
                for file in &answer.files {
                    let _ = std::fs::remove_file(file);
                }
                if found.is_empty() {
                    self.warn("Nothing was updated", &wrong.join("\n"));
                } else {
                    self.take_in(found, "updated", &wrong.join("\n"));
                }
                self.look_for_newer();
            }
        }
    }

    fn choose_import(&self) {
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter("Translations", &["*.json", "*.sqlite"]));
        filters.append(&filter("All files", &["*"]));
        let chooser = gtk::FileDialog::builder().title("Import translations").filters(&filters).build();
        let of = self.clone();
        let window = self.ui.upgrade().map(|ui| ui.window.clone());
        chooser.open_multiple(window.as_ref(), gio::Cancellable::NONE, move |chosen| {
            let Ok(files) = chosen else { return };
            of.import(files.iter::<gio::File>().flatten().filter_map(|f| f.path()).collect());
        });
    }

    fn import(&self, paths: Vec<PathBuf>) {
        let Some(ui) = self.ui.upgrade() else { return };
        let (found, wrong) = look(&ui, &paths);
        let wrong = wrong.join("\n");
        if found.is_empty() {
            return self.warn("Nothing was imported", &wrong);
        }
        let replaced: Vec<&str> = found.iter().filter(|f| f.replaces).map(|f| f.title.as_str()).collect();
        if replaced.is_empty() {
            return self.take_in(found, "imported", &wrong);
        }
        let alert = adw::AlertDialog::new(
            Some(&format!("Replace {}?", texts(replaced.len()))),
            Some(&format!("You have another translation of:\n{}", replaced.join("\n"))),
        );
        alert.add_responses(&[("cancel", "Cancel"), ("replace", "Replace")]);
        alert.set_response_appearance("replace", adw::ResponseAppearance::Destructive);
        alert.set_close_response("cancel");
        let of = self.clone();
        glib::spawn_future_local(async move {
            if alert.choose_future(Some(&of.dialog)).await == "replace" {
                of.take_in(found, "imported", &wrong);
            }
        });
    }

    fn take_in(&self, found: Vec<Found>, done: &str, wrong: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        let files: Vec<String> = found.iter().map(|f| f.text.file.clone()).collect();
        match ui.store.take_in(found) {
            Ok(()) => self.say(&format!("{} {done}", texts(files.len()))),
            Err(e) => return self.warn(&format!("Nothing was {done}"), &e),
        }
        ui.translated(&files, true);
        self.fill();
        if !wrong.is_empty() {
            self.warn(&format!("Not all was {done}"), wrong);
        }
    }

    /// Export one text, or all.
    fn choose_export(&self, file: Option<&str>) {
        let name = file.map_or("triveni-translations.sqlite".to_string(), |f| format!("{f}.json"));
        let chooser = gtk::FileDialog::builder().title("Export").initial_name(name).build();
        let (of, file) = (self.clone(), file.map(String::from));
        let window = self.ui.upgrade().map(|ui| ui.window.clone());
        chooser.save(window.as_ref(), gio::Cancellable::NONE, move |chosen| {
            let (Some(path), Some(ui)) = (chosen.ok().and_then(|f| f.path()), of.ui.upgrade()) else { return };
            let done = match &file {
                None => ui.store.ours.export(&path),
                Some(file) => ui.store.ours.get(file).and_then(|t| ours::write_file(&path, &t.ok_or("it is not there any more")?)),
            };
            match done {
                Ok(()) => of.say(&format!("Exported to {}", path.display())),
                Err(e) => of.warn("It could not be exported", &e),
            }
        });
    }

    fn ask_remove(&self, file: &str, title: &str) {
        let alert = adw::AlertDialog::new(
            Some("Remove this translation?"),
            Some(&format!("Our translation of {title} will be deleted here, and DharmaNexus's English shown again. Export it first if there is no other copy.")),
        );
        alert.add_responses(&[("cancel", "Cancel"), ("remove", "Remove")]);
        alert.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        alert.set_close_response("cancel");
        let (of, file) = (self.clone(), file.to_string());
        glib::spawn_future_local(async move {
            if alert.choose_future(Some(&of.dialog)).await != "remove" {
                return;
            }
            let Some(ui) = of.ui.upgrade() else { return };
            match ui.store.remove(&file) {
                Ok(()) => of.say("Removed"),
                Err(e) => return of.warn("It could not be removed", &e),
            }
            ui.translated(&[file], false);
            of.fill();
        });
    }
}

/// Look at the files, and say which cannot be taken in and why. Of two of the
/// same text, the later counts.
fn look(ui: &Ui, paths: &[PathBuf]) -> (Vec<Found>, Vec<String>) {
    let (mut found, mut wrong): (Vec<Found>, Vec<String>) = Default::default();
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        match ours::read_file(path) {
            Ok(texts) => {
                for text in texts {
                    match ui.store.look_at(text) {
                        Ok(f) => {
                            found.retain(|g| g.text.file != f.text.file);
                            found.push(f);
                        }
                        Err(e) => wrong.push(format!("{name}: {e}")),
                    }
                }
            }
            Err(e) => wrong.push(format!("{name}: {e}")),
        }
    }
    (found, wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_says_how_much_there_is() {
        let entry = |filled| Entry { file: "a".into(), units: 3, filled, models: "gemini".into(), day: String::new() };
        assert_eq!(more(&entry(1.0)), "complete · gemini");
        assert_eq!(more(&entry(0.998)), "99% of the rows · gemini");
    }
}
