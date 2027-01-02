//! Fetching texts from their sources: the page of the manager for it, the work
//! itself, which goes on if the page is closed, and the window at the first start.

use super::Ui;
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::time::Duration;
use triveni::markup::escape;
use triveni::sources::{self, Answer, Said, Source, size};
use triveni::{ours, store};

/// What is under way: one thing at a time.
#[derive(Default)]
pub struct Work {
    /// The source it is for.
    key: RefCell<Option<String>>,
    process: RefCell<Option<gio::Subprocess>>,
    doing: RefCell<(String, Option<f64>)>,
    stopped: Cell<bool>,
}

/// In place of a source: the library that comes with Triveni.
const LIBRARY: &str = "library";
/// The same: the Tibetan dictionaries.
const TIBETAN: &str = "tibetan";

/// Whether the library is of an older release than the program.
pub fn behind(ui: &Ui) -> bool {
    sources::share().and_then(|s| sources::release(&s)).is_some_and(|tag| tag != ui.store.release())
}

/// Run get.py, and call `heard` with what it says on the way.
pub async fn run(args: &[&str], work: Option<&Work>, heard: impl Fn(&str, Option<f64>)) -> Result<Answer, String> {
    let share = sources::share().ok_or("the tools of Triveṇī are not where it was installed")?;
    let mut command: Vec<OsString> = vec!["python3".into(), "-B".into(), share.join("tools/get.py").into()];
    command.extend(args.iter().map(OsString::from));
    let command: Vec<&std::ffi::OsStr> = command.iter().map(|a| a.as_os_str()).collect();
    let process = gio::Subprocess::newv(&command, gio::SubprocessFlags::STDOUT_PIPE).map_err(|e| format!("Python could not be started: {e}"))?;
    if let Some(work) = work {
        work.process.replace(Some(process.clone()));
    }
    let lines = gio::DataInputStream::new(&process.stdout_pipe().ok_or("no output")?);
    let mut end = Err("it stopped before the end".to_string());
    while let Ok(Some(line)) = lines.read_line_utf8_future(glib::Priority::DEFAULT).await.map(|l| l.map(|l| l.to_string())) {
        match sources::read(&line) {
            Some(Said::Doing(what, share)) => heard(&what, share),
            Some(Said::Done(answer)) => end = Ok(answer),
            Some(Said::Failed(e)) => end = Err(e),
            None => {}
        }
    }
    let _ = process.wait_future().await;
    end
}

/// The page of the manager.
#[derive(Clone)]
pub struct Page {
    ui: Weak<Ui>,
    pub view: gtk::ScrolledWindow,
    group: adw::PreferencesGroup,
    rows: Rc<RefCell<Vec<gtk::Widget>>>,
    /// The bar of what is under way.
    bar: Rc<RefCell<Option<(gtk::ProgressBar, adw::ActionRow)>>>,
    warn: Rc<dyn Fn(&str, &str)>,
}

impl Page {
    pub fn new(ui: &Rc<Ui>, warn: impl Fn(&str, &str) + 'static) -> Page {
        let group = adw::PreferencesGroup::builder()
            .title("Texts to download")
            .description(
                "Triveṇī comes with the texts that may be passed on. These may not, or nobody has said so: \
                 your computer fetches them from the collection of DharmaNexus on GitHub, and puts our corrections in.",
            )
            .build();
        let page = adw::PreferencesPage::new();
        page.add(&group);
        let view = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&page).build();
        let page = Page { ui: Rc::downgrade(ui), view, group, rows: Rc::default(), bar: Rc::default(), warn: Rc::new(warn) };
        page.fill();
        let of = page.clone();
        // It follows the work as long as it is there to be seen
        glib::timeout_add_local(Duration::from_millis(250), move || {
            if of.view.root().is_none() && of.view.parent().is_none() {
                return glib::ControlFlow::Break;
            }
            of.follow();
            glib::ControlFlow::Continue
        });
        page
    }

    fn follow(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        if let Some((bar, row)) = self.bar.borrow().as_ref() {
            let (what, share) = ui.downloads.doing.borrow().clone();
            match share {
                Some(share) => bar.set_fraction(share),
                None => bar.pulse(),
            }
            row.set_subtitle(&escape(&match share {
                Some(share) => format!("{what}, {:.0}%", share * 100.0),
                None => what,
            }));
        }
    }

    /// Ask what there is, and show it.
    fn fill(&self) {
        let of = self.clone();
        glib::spawn_future_local(async move {
            match run(&["list"], None, |_, _| {}).await {
                Ok(answer) => of.show(&answer.sources, answer.update, answer.tibetan),
                Err(e) => of.show_error(&e),
            }
        });
    }

    fn clear(&self) {
        self.bar.take();
        for row in self.rows.take() {
            self.group.remove(&row);
        }
    }

    fn show_error(&self, error: &str) {
        self.clear();
        let row = adw::ActionRow::builder().title("The sources could not be listed").subtitle(escape(error)).build();
        self.group.add(&row);
        self.rows.borrow_mut().push(row.upcast());
    }

    fn show(&self, sources: &[Source], newer: u64, tibetan: u64) {
        let Some(ui) = self.ui.upgrade() else { return };
        self.clear();
        let busy = ui.downloads.key.borrow().clone();
        if newer > 0 || busy.as_deref() == Some(LIBRARY) {
            let row = adw::ActionRow::builder()
                .title("Newer texts are out")
                .subtitle(escape(&format!("The library that comes with Triveṇī, corrected: {}. What you downloaded, your notes and our translations stay", size(newer))))
                .build();
            if busy.as_deref() == Some(LIBRARY) {
                self.progress(&row);
            } else {
                let update = gtk::Button::builder().label("Update").valign(gtk::Align::Center).css_classes(["suggested-action"]).sensitive(busy.is_none()).build();
                let of = self.clone();
                update.connect_clicked(move |_| of.start("update", LIBRARY));
                row.add_suffix(&update);
            }
            self.group.add(&row);
            self.rows.borrow_mut().push(row.upcast());
        }
        // The newer library brings it too
        if (tibetan > 0 && newer == 0) || busy.as_deref() == Some(TIBETAN) {
            let row = adw::ActionRow::builder()
                .title("Tibetan dictionaries")
                .subtitle(escape(&format!("Hopkins, 84000 and the Mahāvyutpatti, to look up Tibetan words: {}", size(tibetan))))
                .build();
            if busy.as_deref() == Some(TIBETAN) {
                self.progress(&row);
            } else {
                let get = gtk::Button::builder().label("Download").valign(gtk::Align::Center).sensitive(busy.is_none()).build();
                let of = self.clone();
                get.connect_clicked(move |_| of.start("tibetan", TIBETAN));
                row.add_suffix(&get);
            }
            self.group.add(&row);
            self.rows.borrow_mut().push(row.upcast());
        }
        for source in sources {
            let row = adw::ActionRow::builder()
                .title(format!("<a href=\"{}\">{}</a>", escape(&source.link), escape(&source.name)))
                .subtitle(escape(&state(source)))
                .build();
            let button = |label: &str, tip: &str| {
                let button = gtk::Button::builder().label(label).tooltip_text(tip).valign(gtk::Align::Center).sensitive(busy.is_none()).build();
                row.add_suffix(&button);
                button
            };
            if busy.as_ref() == Some(&source.key) {
                self.progress(&row);
            } else {
                if source.behind > 0 {
                    let of = self.clone();
                    let key = source.key.clone();
                    button("Correct", "Put our newest corrections into these texts").connect_clicked(move |_| of.start("refresh", &key));
                }
                if source.here < source.texts {
                    let of = self.clone();
                    let key = source.key.clone();
                    let download = button("Download", &format!("Fetch about {}", size(source.size)));
                    download.connect_clicked(move |_| of.start("add", &key));
                }
                if source.here > 0 {
                    let of = self.clone();
                    let source = source.clone();
                    let remove = button("", "Take these texts out of the library");
                    remove.set_icon_name("user-trash-symbolic");
                    remove.add_css_class("flat");
                    remove.connect_clicked(move |_| of.ask_remove(&source));
                }
            }
            self.group.add(&row);
            self.rows.borrow_mut().push(row.upcast());
        }
        self.follow();
    }

    /// The bar of what is under way in its row, and the button to stop it.
    fn progress(&self, row: &adw::ActionRow) {
        let bar = gtk::ProgressBar::builder().valign(gtk::Align::Center).width_request(120).build();
        row.add_suffix(&bar);
        let stop = gtk::Button::builder()
            .label("Stop")
            .tooltip_text("Stop. What has come is kept, and it goes on from there")
            .valign(gtk::Align::Center)
            .build();
        row.add_suffix(&stop);
        let weak = self.ui.clone();
        stop.connect_clicked(move |stop| {
            let Some(ui) = weak.upgrade() else { return };
            stop.set_sensitive(false);
            ui.downloads.stopped.set(true);
            if let Some(process) = ui.downloads.process.borrow().as_ref() {
                process.send_signal(15);
            }
        });
        self.bar.replace(Some((bar, row.clone())));
    }

    fn ask_remove(&self, source: &Source) {
        let alert = adw::AlertDialog::new(
            Some("Remove these?"),
            Some(&format!("{} will be taken out of the library. Your notes on them stay. You can download them again.", source.name)),
        );
        alert.add_responses(&[("cancel", "Cancel"), ("remove", "Remove")]);
        alert.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
        alert.set_close_response("cancel");
        let (of, key) = (self.clone(), source.key.clone());
        glib::spawn_future_local(async move {
            if alert.choose_future(Some(&of.view)).await == "remove" {
                of.start("remove", &key);
            }
        });
    }

    fn start(&self, what: &'static str, key: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        if ui.downloads.key.borrow().is_some() {
            return;
        }
        ui.downloads.key.replace(Some(key.to_string()));
        ui.downloads.stopped.set(false);
        ui.downloads.doing.replace(("Starting".into(), None));
        let (of, key) = (self.clone(), key.to_string());
        glib::spawn_future_local(async move {
            of.fill();
            let args: &[&str] = if key == LIBRARY || key == TIBETAN { &[what] } else { &[what, &key] };
            let done = run(args, Some(&ui.downloads), |what, share| {
                ui.downloads.doing.replace((what.to_string(), share));
            })
            .await;
            ui.downloads.key.take();
            ui.downloads.process.take();
            ui.library_changed();
            if let Err(e) = done
                && !ui.downloads.stopped.get()
            {
                (of.warn)("Not all of it was done", &format!("{e}\n\nWhat has come is kept: try again, and it goes on from there."));
            }
            of.fill();
        });
    }
}

/// What the row of a source says.
fn state(source: &Source) -> String {
    let texts = |n: u64| if n == 1 { "1 text".to_string() } else { format!("{n} texts") };
    let have = match source.here {
        0 => format!("{}, {} to download", texts(source.texts), size(source.size)),
        n if n == source.texts => format!("All {} are here", texts(n)),
        n => format!("{n} of {} are here", texts(source.texts)),
    };
    let behind = if source.behind > 0 { format!(" · newer corrections for {}", texts(source.behind)) } else { String::new() };
    format!("{have}{behind}\n{}", source.why)
}

/// Take in the translations of ours that come with Triveni, if there are none.
fn take_ours(share: &Path) -> Result<(), String> {
    let store = store::Store::open(&store::default_path()).map_err(|e| e.to_string())?;
    if !store.ours.entries()?.is_empty() {
        return Ok(());
    }
    let mut all = Vec::new();
    for file in sources::ours(share) {
        for text in ours::read_file(&file)? {
            all.push(store.look_at(text)?);
        }
    }
    store.take_in(all)
}

/// The window where there is no library yet: it fetches the one that comes with
/// Triveni, and then opens it.
pub fn first(app: &adw::Application, what: &str) {
    let exists = store::default_path().exists();
    let page = adw::StatusPage::builder()
        .icon_name("triveni")
        .title(if exists { "The library cannot be read" } else { "Welcome to Triveṇī" })
        .description(if exists {
            escape(what)
        } else {
            "First it needs its texts: 2,400 in Sanskrit with English, many with Tibetan and Chinese, and a dictionary. \
             That is 1.1 GB, once. More can be downloaded later, from their sources."
                .into()
        })
        .build();
    let get = gtk::Button::builder().label("Get the texts").halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).build();
    let bar = gtk::ProgressBar::builder().show_text(true).visible(false).width_request(320).halign(gtk::Align::Center).build();
    let wrong = gtk::Label::builder().wrap(true).visible(false).justify(gtk::Justification::Center).css_classes(["error"]).build();
    let below = gtk::Box::new(gtk::Orientation::Vertical, 12);
    below.append(&get);
    below.append(&bar);
    below.append(&wrong);
    if !exists {
        page.set_child(Some(&below));
    }
    let view = adw::ToolbarView::builder().content(&page).build();
    view.add_top_bar(&adw::HeaderBar::new());
    let window = adw::ApplicationWindow::builder().application(app).title("Triveṇī").default_width(760).default_height(620).content(&view).build();
    let work = Rc::new(Work::default());
    let (of, running) = (window.downgrade(), work.clone());
    get.connect_clicked(move |get| {
        get.set_visible(false);
        wrong.set_visible(false);
        bar.set_visible(true);
        let (get, bar, wrong, of, work) = (get.clone(), bar.clone(), wrong.clone(), of.clone(), running.clone());
        glib::spawn_future_local(async move {
            let done = run(&["start"], Some(&work), |what, share| {
                bar.set_text(Some(&share.map_or(what.to_string(), |s| format!("{what}, {:.0}%", s * 100.0))));
                share.map_or_else(|| bar.pulse(), |s| bar.set_fraction(s));
            })
            .await;
            let Some(window) = of.upgrade() else { return };
            match done {
                Ok(_) => {
                    if let Some(Err(e)) = sources::share().map(|s| take_ours(&s)) {
                        eprintln!("triveni: our translations: {e}");
                    }
                    if let Some(app) = window.application().and_downcast::<adw::Application>() {
                        super::open(&app, None);
                    }
                    window.close();
                }
                Err(e) => {
                    bar.set_visible(false);
                    wrong.set_label(&format!("{e}\n\nWhat has come is kept."));
                    wrong.set_visible(true);
                    get.set_label("Go on");
                    get.set_visible(true);
                }
            }
        });
    });
    window.connect_close_request(move |_| {
        if let Some(process) = work.process.borrow().as_ref() {
            process.send_signal(15);
        }
        glib::Propagation::Proceed
    });
    window.present();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_says_what_there_is() {
        let source = |here, behind| Source {
            key: "a".into(), name: "A".into(), link: String::new(), why: "Because.".into(), texts: 3, here, size: 24_000_000, kept: 0, behind,
        };
        assert_eq!(state(&source(0, 0)), "3 texts, 24 MB to download\nBecause.");
        assert_eq!(state(&source(2, 0)), "2 of 3 texts are here\nBecause.");
        assert_eq!(state(&source(3, 1)), "All 3 texts are here · newer corrections for 1 text\nBecause.");
    }
}
