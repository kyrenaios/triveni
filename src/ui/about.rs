//! What Triveṇī is made of, and the credits that the licences ask for.

use super::Ui;
use adw::prelude::*;
use std::rc::Rc;

const LIBRARIES: &str = include_str!("../../licenses/third-party.txt");

/// The credits, each with its title, in markup.
const CREDITS: &[(&str, &str)] = &[
    (
        "Sanskrit texts",
        "Gathered by <a href=\"https://github.com/dharmamitra/dharmanexus-sanskrit\">DharmaNexus</a> (Dharmamitra) from \
         <a href=\"https://gretil.sub.uni-goettingen.de/\">GRETIL</a>, the \
         <a href=\"https://www.dsbcproject.org/\">Digital Sanskrit Buddhist Canon</a>, \
         <a href=\"https://muktabodha.org/\">Muktabodha</a>, SARIT, Sanskrit Wikisource and others. \
         The text pane at the side names the edition and the source of each. The terms are those of each source; \
         many are for study only, not for sale.\n\n\
         The words were split and parsed by a program, for DharmaNexus. They are not always right.\n\n\
         <b>Sandhi added by AI.</b> Where the editions of the Vimalakīrtinirdeśa and the Śatakatraya leave words without sandhi, \
         AI (Gemini) added it, and nobody has checked it. Point at a row to see what the edition has, or turn it off in the settings, under Text.\n\n\
         <b>Titles by AI.</b> Most of the Sanskrit for descriptions beside a title, such as “(cantos 1–14)”, is by AI too, and not reviewed.",
    ),
    (
        "Tibetan and Chinese",
        "The Derge canon and the Taishō, aligned with the Sanskrit by a program: MITRA-parallel, Dharmamitra, \
         <a href=\"https://creativecommons.org/licenses/by-nc-sa/4.0/\">CC BY-NC-SA 4.0</a>. \
         “Not aligned” says that the program found no match, not that a version lacks the passage.\n\n\
         <b>Chinese placed by AI.</b> Where that had one Chinese paragraph for many rows of the Vimalakīrtinirdeśa and the Vajracchedikā, or none, \
         AI (Gemini) chose which phrases go with which row. It could not change the words, but nobody has checked where it put them. \
         A phrase without a row of its own stands beside its neighbour. To quote or compare closely, see a full edition.",
    ),
    (
        "English",
        "Printed translations, by the people named at each: <a href=\"https://github.com/dharmamitra/mitrasamgraha-dataset\">Mitrasaṃgraha</a>, \
         and M. N. Dutt’s Rāmāyaṇa from <a href=\"https://github.com/rahular/itihasa\">Itihāsa</a>.\n\n\
         “English, DharmaNexus” and “English, ours” are by AI, and not reviewed. Ours sees nothing but the Sanskrit.",
    ),
    (
        "Dictionary",
        "M. Monier-Williams, <i>A Sanskrit-English Dictionary</i>, 1899, digitized by the \
         <a href=\"https://www.sanskrit-lexicon.uni-koeln.de/\">Cologne Digital Sanskrit Dictionaries</a>. Triveṇī lays the entries out anew.",
    ),
    (
        "Software",
        "<a href=\"https://www.gtk.org/\">GTK</a> and <a href=\"https://gnome.pages.gitlab.gnome.org/libadwaita/\">libadwaita</a>, \
         under the GNU Lesser General Public License, 2.1 or later\n\
         <a href=\"https://sqlite.org/\">SQLite</a>, in the public domain\n\n\
         <a href=\"triveni:libraries\">The Rust libraries built in, with their licences</a>",
    ),
];

pub fn show(ui: &Rc<Ui>) {
    let about = adw::AboutDialog::builder()
        .application_name("Triveṇī")
        .application_icon("triveni")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("Philopsos Kyrenaios")
        .copyright("© 2026 Philopsos Kyrenaios")
        .license_type(gtk::License::MitX11)
        .comments(
            "Sanskrit epics, poetry and scriptures, beside their Tibetan, Chinese and English versions.\n\n\
             Triveṇī, “the three braids”, is where the Gaṅgā, the Yamunā and the hidden Sarasvatī meet.\n\n\
             It is an independent program: those credited here have no part in it and do not endorse it.",
        )
        .build();
    for (title, text) in CREDITS {
        about.add_legal_section(title, None, gtk::License::Custom, Some(text));
    }
    let weak = Rc::downgrade(ui);
    about.connect_activate_link(move |_, link| {
        if link != "triveni:libraries" {
            return false;
        }
        if let Some(ui) = weak.upgrade() {
            libraries(&ui);
        }
        true
    });
    about.present(Some(&ui.window));
}

fn libraries(ui: &Ui) {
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
    use super::*;

    #[test]
    fn the_credits_are_whole() {
        for (title, text) in CREDITS {
            // Links are GTK's own, unknown to Pango
            let mut plain = text.replace("</a>", "");
            assert_eq!(text.matches("<a href=\"").count(), text.matches("</a>").count(), "{title}");
            while let Some(at) = plain.find("<a href=\"") {
                let end = at + plain[at..].find("\">").expect("a whole link") + 2;
                plain.replace_range(at..end, "");
            }
            let parsed = gtk::pango::parse_markup(&plain, '\0');
            assert!(parsed.is_ok(), "{title}: {parsed:?}");
        }
        assert!(LIBRARIES.contains("gtk4 "));
    }
}
