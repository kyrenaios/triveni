//! What Triveṇī is, and the software it is made of. Its texts are in help.rs.

use super::Ui;
use adw::prelude::*;
use std::rc::Rc;

const LIBRARIES: &str = include_str!("../../licenses/third-party.txt");

/// The libraries that it is built with, in markup.
const SOFTWARE: &str = "<a href=\"https://www.gtk.org/\">GTK</a> and <a href=\"https://gnome.pages.gitlab.gnome.org/libadwaita/\">libadwaita</a>, \
     under the GNU Lesser General Public License, 2.1 or later\n\
     <a href=\"https://sqlite.org/\">SQLite</a>, in the public domain\n\n\
     <a href=\"triveni:libraries\">The Rust libraries built in, with their licences</a>";

pub fn show(ui: &Rc<Ui>) {
    let about = adw::AboutDialog::builder()
        .application_name("Triveṇī")
        .application_icon("triveni")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("Philopsos Kyrenaios")
        .copyright("© 2026 Philopsos Kyrenaios")
        .license_type(gtk::License::MitX11)
        .website("https://github.com/kyrenaios/triveni")
        .issue_url("https://github.com/kyrenaios/triveni/issues")
        .comments(
            "Sanskrit epics, poetry and scriptures, beside their Tibetan, Chinese and English versions.\n\n\
             Triveṇī, “the three braids”, is where the Gaṅgā, the Yamunā and the hidden Sarasvatī meet.\n\n\
             The texts, their sources and what in them is by AI are in the help (F1).",
        )
        .build();
    about.add_legal_section("Software", None, gtk::License::Custom, Some(SOFTWARE));
    let (width, height) = super::help::large(ui);
    about.set_content_width(width.min(760));
    about.set_content_height(height.min(860));
    about.add_link("Help, sources and what is by AI", "triveni:help");
    let weak = Rc::downgrade(ui);
    about.connect_activate_link(move |_, link| {
        let show: fn(&Rc<Ui>) = match link {
            "triveni:libraries" => libraries,
            "triveni:help" => super::help::show,
            _ => return false,
        };
        if let Some(ui) = weak.upgrade() {
            show(&ui);
        }
        true
    });
    about.present(Some(&ui.window));
}

fn libraries(ui: &Rc<Ui>) {
    let text = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(16)
        .right_margin(16)
        .top_margin(8)
        .bottom_margin(16)
        .build();
    text.buffer().set_text(LIBRARIES);
    let bars = adw::ToolbarView::new();
    bars.add_top_bar(&adw::HeaderBar::new());
    bars.set_content(Some(&gtk::ScrolledWindow::builder().child(&text).build()));
    adw::Dialog::builder()
        .title("Libraries")
        .content_width((ui.window.width() * 4 / 5).min(860))
        .content_height((ui.window.height() * 9 / 10).min(1200))
        .child(&bars)
        .build()
        .present(Some(&ui.window));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_licences_are_there() {
        assert!(super::LIBRARIES.contains("gtk4 "));
        assert_eq!(super::SOFTWARE.matches("<a href=").count(), super::SOFTWARE.matches("</a>").count());
    }
}
