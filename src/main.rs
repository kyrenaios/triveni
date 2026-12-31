//! Triveni: Sanskrit texts beside their Tibetan, Chinese and English versions,
//! with a dictionary and an AI to ask about them.

mod ui;

use adw::prelude::*;
use gtk::{gio, glib};

fn main() -> glib::ExitCode {
    // The icon
    gio::resources_register_include!("triveni.gresource").expect("the resources built in");
    glib::set_application_name("Triveṇī");
    let app = adw::Application::builder()
        .application_id("io.github.kyrenaios.Triveni")
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE | gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_command_line(|app, line| {
        let page = line.arguments().get(1).and_then(|a| a.to_str().map(String::from));
        ui::open(app, page);
        glib::ExitCode::SUCCESS
    });
    app.run()
}
