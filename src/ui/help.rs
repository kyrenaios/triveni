//! Help: how to use it, what in the texts is by AI, and where they come from.

use super::Ui;
use adw::prelude::*;
use std::rc::Rc;

/// A page of the help: its name, its icon, and its parts, each with a heading,
/// in markup.
type Page = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

const PAGES: &[Page] = &[
    (
        "Reading",
        "accessories-dictionary-symbolic",
        &[
            (
                "Find a text",
                "The library is at the left (<b>F9</b>). Type a title or an author above it (<b>Ctrl+K</b>), in Devanagari or in Roman letters, \
                 with or without the marks. The star puts a text or a shelf first, and “Recent” has what you opened last.",
            ),
            (
                "Versions side by side",
                "Choose the Tibetan, the Chinese and the translations to show in the Versions menu, and in the settings which of them is on top. \
                 “Not aligned” says that the program found no match, not that a version lacks the passage.",
            ),
            (
                "Look a word up",
                "Double-click a Sanskrit word for its parts, their grammar and their entries in Monier-Williams. \
                 Double-click a syllable of Tibetan for the word it is in, and for the shorter and longer ones it may be; or select the word. The card has its Wylie, and how it is said after THL. \
                 The Tibetan dictionaries are among the downloads (<b>Ctrl+Shift+T</b>) if they are not here yet.",
            ),
            (
                "Notes",
                "Select words, or click the number of a row and Shift-click another, then underline them or write a note. \
                 All notes are in the Notes tab at the right. A note on the Sanskrit shows in both scripts.",
            ),
            (
                "Ask an AI",
                "The Ask tab sends the passage, the versions shown and your question to the AI service that you have set up: the program \
                 <tt>agy</tt> for Gemini, or <tt>claude</tt> for Claude. No text is sent before you ask. Save an answer to open it again without the AI.",
            ),
            (
                "More texts",
                "The button below the library, or <b>Ctrl+Shift+T</b>, has the texts that you can download from their sources, \
                 and the translations of ours to import and export. It lights up when newer texts are out: Update fetches them, \
                 and what you downloaded and wrote stays. Newer translations of ours show there too: when the window opens, it asks GitHub for them.",
            ),
        ],
    ),
    (
        "What is by AI",
        "dialog-warning-symbolic",
        &[
            (
                "In short",
                "The Sanskrit is that of printed editions and manuscripts, and so are the Tibetan and the Chinese. Most of the English is by AI, \
                 as are the analysis of the words and some of the finer work on the text. <b>Nobody has reviewed it.</b> \
                 To quote, or where much hangs on a word, see an edition.",
            ),
            (
                "English",
                "“English, DharmaNexus” and “English, ours” are by AI: the text pane at the right names the model. Ours was made from this Sanskrit \
                 and nothing else. DharmaNexus’s may follow the Tibetan or the Chinese where they differ. \
                 Translations with the name of a person are by that person, but a program matched them to the rows.",
            ),
            (
                "The analysis of words",
                "A program split and parsed the words, for DharmaNexus. The worst mistakes lose a “not”, so the word card points out where one may hide. \
                 For the Vajracchedikā and the Vimalakīrtinirdeśa AI (Gemini) went over the analysis twice; the words it corrected have a ✓.",
            ),
            (
                "What was taken out",
                "The e-texts have more in them than the works: codes, page numbers, footnotes, readings of manuscripts, headings and whole introductions \
                 in English or German. A program took out what follows a pattern, and AI (Gemini) judged the lines that were less plain. \
                 It may have left something, or, more rarely, taken a line of the work. “…” stands for syllables that the edition marks as lost.",
            ),
            (
                "Sandhi",
                "Where the editions of the Vimalakīrtinirdeśa and the Śatakatraya leave words without sandhi, AI (Gemini) added it. \
                 Point at a row to see what the edition has, or turn it off in the settings, under Text.",
            ),
            (
                "Where the Chinese stands",
                "A program matched the Tibetan and the Chinese to the rows. Where that had one Chinese paragraph for many rows of the \
                 Vimalakīrtinirdeśa and the Vajracchedikā, or none, AI (Gemini) chose which phrases go with which row. It could not change the words. \
                 A phrase without a row of its own stands beside its neighbour.",
            ),
            (
                "Titles and descriptions",
                "Sanskrit for what the catalogue says in English, such as “with the commentary of” or “cantos 1–14”, is mostly by AI (Gemini). \
                 The descriptions of texts and editions in the text pane are DharmaNexus’s, and written in part by AI.",
            ),
            (
                "Scanned texts",
                "Some texts were read from scans of books by a program, and have its misreadings. The text pane says how each was made.",
            ),
            ("Answers and proposed notes", "Those in the Ask tab come from the AI that you choose. Triveṇī checks that the rows they cite are there, not that they are right."),
        ],
    ),
    (
        "Sources and terms",
        "text-x-generic-symbolic",
        &[
            (
                "For free, and not for sale",
                "The program is under the MIT licence. The texts keep the terms of their sources, and many may be passed on only \
                 with credit, without charge and under the same terms. The text pane at the right names the edition, the source and the terms of each.",
            ),
            (
                "Sanskrit",
                "Gathered by <a href=\"https://github.com/dharmamitra/dharmanexus-sanskrit\">DharmaNexus</a> (Dharmamitra). With Triveṇī come texts from:\n\n\
                 • <a href=\"https://gretil.sub.uni-goettingen.de/\">GRETIL</a>, Göttingen: <a href=\"https://creativecommons.org/licenses/by-nc-sa/4.0/\">CC BY-NC-SA 4.0</a>\n\
                 • <a href=\"https://sa.wikisource.org/\">Sanskrit Wikisource</a>: <a href=\"https://creativecommons.org/licenses/by-sa/4.0/\">CC BY-SA 4.0</a>\n\
                 • <a href=\"https://muktabodha.org/\">Muktabodha Indological Research Institute</a>: <a href=\"https://creativecommons.org/licenses/by-nc/4.0/\">CC BY-NC 4.0</a>\n\
                 • <a href=\"https://sarit.indology.info/\">SARIT</a>: CC BY-SA 3.0 and 4.0\n\
                 • The University of Texas at Austin, Resource Library for Dharmaśāstra Studies: CC BY-SA 4.0\n\
                 • Indologists at the University of Hamburg, and Patrick Olivelle’s <i>Early Upaniṣads</i>: <a href=\"https://creativecommons.org/licenses/by/4.0/\">CC BY 4.0</a>\n\
                 • The Prakrit Digital Text Project, edited by Andrew Ollett: CC BY-SA 4.0\n\
                 • Books of 1930 and before, in the public domain in the United States; elsewhere the law may differ\n\n\
                 They were changed here: cut into rows, cleaned of signs and catalogue cards, and corrected as the pages before this say.",
            ),
            (
                "The public domain here is that of the United States",
                "Editions and translations of 1930 and before are counted as free because United States law does so. Many countries, those of the \
                 European Union among them, count 70 years from the death of the author, editor or translator instead: a book of the 1920s may still be \
                 protected there. That our AI translations and corrections are free to use rests on rulings in the United States too. \
                 If you are elsewhere, look at the edition in the text pane before you pass a text on.",
            ),
            (
                "Texts that you download",
                "The works are ancient and free to all, but for these files or the printed editions behind them we found no licence. The Digital Sanskrit \
                 Buddhist Canon also asks for permission before its files are copied; those that GRETIL has from it are under GRETIL’s licence and come with Triveṇī. \
                 The others Triveṇī does not pass on: your computer fetches them from DharmaNexus, for your own study.",
            ),
            (
                "Tibetan and Chinese",
                "The Derge canon and the Taishō, matched with the Sanskrit: <a href=\"https://github.com/dharmamitra/MITRA-parallel\">MITRA-parallel</a>, \
                 Dharmamitra, <a href=\"https://creativecommons.org/licenses/by-nc-sa/4.0/\">CC BY-NC-SA 4.0</a>.",
            ),
            (
                "English in print",
                "By the people named at each, of 1930 or before: <a href=\"https://github.com/dharmamitra/mitrasamgraha-dataset\">Mitrasaṃgraha</a>. Newer ones can be downloaded. \
                 The vulgate Rāmāyaṇa is from <a href=\"https://github.com/rahular/itihasa\">Itihāsa</a>.",
            ),
            (
                "Dictionary",
                "M. Monier-Williams, <i>A Sanskrit-English Dictionary</i>, 1899. The electronic text is by The Sanskrit Library and Thomas Malten, © 2014, from the \
                 <a href=\"https://www.sanskrit-lexicon.uni-koeln.de/\">Cologne Digital Sanskrit Dictionaries</a>, \
                 <a href=\"https://creativecommons.org/licenses/by-nc-sa/3.0/\">CC BY-NC-SA 3.0</a>. Triveṇī lays the entries out anew.",
            ),
            (
                "Tibetan dictionaries",
                "Jeffrey Hopkins, <i>Tibetan-Sanskrit-English Dictionary</i>, with Joe Wilson, Craig Preston, John Powers, Nathaniel Garson, Paul Hackett, \
                 Andres Montano and William Magee; electronic text by Dharma Drum Buddhist College, 2011, with the author’s permission: \
                 <a href=\"https://glossaries.dila.edu.tw/glossaries/JHK?locale=en\">DILA Glossaries</a>, \
                 <a href=\"https://creativecommons.org/licenses/by-sa/3.0/\">CC BY-SA 3.0</a>. Triveṇī lays the entries out anew, and passes its version on under the same licence. \
                 The small letters name who has a word where it is not Hopkins: C is Conze, L Lamotte, LCh Lokesh Chandra, N Nakamura’s index to the Ratnagotravibhāga, \
                 MSA and MV Nagao’s to the Mahāyānasūtrālaṃkāra and the Madhyāntavibhāga. It is strongest in Buddhist philosophy.\n\n\
                 The glossary of <a href=\"https://84000.co/\">84000: Translating the Words of the Buddha</a>, by the translators of its texts, as it was for download in February 2024 under \
                 <a href=\"https://creativecommons.org/licenses/by/4.0/\">CC BY 4.0</a>; 84000’s glossary of today is larger, and under other terms. Triveṇī lays the entries out anew, \
                 and links each to its page at 84000. Most are names of people and places.\n\n\
                 The <i>Mahāvyutpatti</i>, the Sanskrit-Tibetan word list of the translators of the 9th century, with Chinese added later; electronic text by Dharma Drum Buddhist College, \
                 in the public domain: <a href=\"https://glossaries.dila.edu.tw/glossaries/MVP?locale=en\">DILA Glossaries</a>.",
            ),
            (
                "Independent",
                "Those credited here have no part in Triveṇī and do not endorse it. If something of yours should not be here, say so at \
                 <a href=\"https://github.com/kyrenaios/triveni/issues\">github.com/kyrenaios/triveni</a>, and it will be taken out.",
            ),
        ],
    ),
    (
        "Keys",
        "input-keyboard-symbolic",
        &[
            (
                "Going about",
                "<b>Ctrl+K</b>  find a text\n<b>Alt+←</b>, <b>Alt+→</b>  the page before, the next\n<b>F9</b>, <b>F10</b>  the library, the pane at the right\n<b>Ctrl+Q</b>  quit",
            ),
            (
                "The text",
                "<b>Ctrl+D</b>  Devanagari or Roman letters\n<b>Ctrl+T</b>  Tibetan letters or Wylie’s\n<b>Ctrl++</b>, <b>Ctrl+−</b>  larger, smaller\n\
                 <b>Ctrl+U</b>  underline what is selected\n<b>Ctrl+M</b>  write a note on it\n<b>Ctrl+Enter</b>  save the note",
            ),
            (
                "The rest",
                "<b>Ctrl+L</b>  ask an AI\n<b>Ctrl+Shift+T</b>  downloads and our translations\n<b>Ctrl+,</b>  settings\n<b>F1</b>  this help",
            ),
        ],
    ),
];

fn page(parts: &[(&str, &str)]) -> gtk::ScrolledWindow {
    let column = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(24)
        .margin_bottom(36)
        .margin_start(24)
        .margin_end(24)
        .build();
    for (i, (heading, text)) in parts.iter().enumerate() {
        let top = if i == 0 { 0 } else { 18 };
        column.append(&gtk::Label::builder().label(*heading).xalign(0.0).wrap(true).margin_top(top).css_classes(["title-3"]).build());
        column.append(&gtk::Label::builder().label(*text).use_markup(true).xalign(0.0).wrap(true).selectable(true).css_classes(["help"]).build());
    }
    let clamp = adw::Clamp::builder().maximum_size(820).child(&column).build();
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build()
}

/// The size of a window that has much to read: most of the one behind it.
pub fn large(ui: &Ui) -> (i32, i32) {
    ((ui.window.width() * 9 / 10).min(1100), (ui.window.height() * 9 / 10).min(1200))
}

pub fn show(ui: &Rc<Ui>) {
    let pages = adw::ViewStack::new();
    for (name, icon, parts) in PAGES {
        pages.add_titled_with_icon(&page(parts), Some(name), name, icon);
    }
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::ViewSwitcher::builder().stack(&pages).policy(adw::ViewSwitcherPolicy::Wide).build()));
    let about = gtk::Button::builder().label("About").css_classes(["flat"]).tooltip_text("About Triveṇī").build();
    header.pack_start(&about);
    let bars = adw::ToolbarView::new();
    bars.add_top_bar(&header);
    bars.set_content(Some(&pages));
    let (width, height) = large(ui);
    let dialog = adw::Dialog::builder().title("Help").content_width(width).content_height(height).child(&bars).build();
    let weak = Rc::downgrade(ui);
    about.connect_clicked(move |_| {
        if let Some(ui) = weak.upgrade() {
            super::about::show(&ui);
        }
    });
    // Not with the first words selected
    dialog.set_focus(Some(&about));
    dialog.present(Some(&ui.window));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_help_is_whole() {
        for (page, _, parts) in PAGES {
            for (heading, text) in *parts {
                // Links are GTK's own, unknown to Pango
                let mut plain = text.replace("</a>", "");
                assert_eq!(text.matches("<a href=\"").count(), text.matches("</a>").count(), "{page}: {heading}");
                while let Some(at) = plain.find("<a href=\"") {
                    let end = at + plain[at..].find("\">").expect("a whole link") + 2;
                    plain.replace_range(at..end, "");
                }
                let parsed = gtk::pango::parse_markup(&plain, '\0');
                assert!(parsed.is_ok(), "{page}: {heading}: {parsed:?}");
            }
        }
    }
}
