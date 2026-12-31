//! Triveni: Sanskrit texts beside their Tibetan, Chinese and English versions,
//! with a dictionary and an AI to ask about them.

mod ui;

use adw::prelude::*;
use gtk::{gio, glib};
use std::path::Path;
use triveni::{ours, store};

/// `triveni --import FILE...`: take in translations of ours, in place of those
/// there are of the same texts.
fn import(line: &gio::ApplicationCommandLine) -> Result<(), String> {
    let store = store::Store::open(&store::default_path()).map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    for file in line.arguments().iter().skip(2) {
        for text in ours::read_file(Path::new(file)).map_err(|e| format!("{}: {e}", Path::new(file).display()))? {
            all.push(store.look_at(text)?);
        }
    }
    let said: Vec<String> = all.iter().map(|f| format!("{}: {:.1}% of the rows", f.title, f.filled * 100.0)).collect();
    store.take_in(all)?;
    said.iter().for_each(|s| println!("{s}"));
    Ok(())
}

fn main() -> glib::ExitCode {
    // The icon
    gio::resources_register_include!("triveni.gresource").expect("the resources built in");
    glib::set_application_name("Triveṇī");
    let app = adw::Application::builder()
        .application_id("io.github.kyrenaios.Triveni")
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE | gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_command_line(|app, line| {
        if line.arguments().get(1).is_some_and(|a| a == "--import") {
            return match import(line) {
                Ok(()) => glib::ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("triveni: nothing was imported: {e}");
                    glib::ExitCode::FAILURE
                }
            };
        }
        let page = line.arguments().get(1).and_then(|a| a.to_str().map(String::from));
        ui::open(app, page);
        glib::ExitCode::SUCCESS
    });
    app.run()
}
