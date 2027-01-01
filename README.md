# Triveṇī

Sanskrit on your desktop, each text beside its English, Tibetan and Chinese as
far as there are any. Named for the meeting of the three rivers; a sister of
[Diptych](https://github.com/kyrenaios/diptych), which has the Greek and Latin
classics.

![The Vajracchedikā in Triveṇī, with English, Chinese and Tibetan](screenshot.png)

- 2,400 texts to begin with: poetry and drama, Buddhist scriptures and treatises,
  the Vedas, the Purāṇas, śāstra and tantra; 1,200 more to download, among them
  the critical Mahābhārata
- Sanskrit in Devanagari or Roman letters, Tibetan in its own or in Wylie's
- Any number of versions side by side, or one below the other in a narrow window
- Double-click a Sanskrit word for its parts, their grammar and their entries in
  Monier-Williams
- Search by title or author, in either script, with or without diacritics
- Underline and write notes
- Ask an AI about the passage: answers cite its rows
- Native GTK 4, and works offline apart from the AI

## What to trust

**Most of the English is by AI, and nobody has reviewed it.** So are the analysis of
the words, which sometimes loses a "not", and some of the finer work on the text:
which lines are an editor's notes and were taken out, sandhi where an edition has
none, the place of the Chinese in two sūtras, and Sanskrit for the English in titles.
The help (F1) lists all of it, and the pane at the side says it for each text.
Translations with the name of a person are by that person; a program matched them to
the rows.

## Install

You need Rust, GTK 4.14, libadwaita 1.7, `glib-compile-resources` and Python 3.11.
Then:

```
make install PREFIX=$HOME/.local
```

or `make && sudo make install` for everyone. On Arch Linux there is a
[PKGBUILD](packaging/arch/PKGBUILD). Recommended typefaces: Chandas, EB Garamond,
Noto Serif Tibetan, Noto Serif CJK TC and Fira Sans.

`make uninstall` takes the program away and leaves your library, notes and
translations, which are in `~/.local/share/triveni`.

## Get the texts

At the first start Triveṇī offers to fetch its library and the dictionary, 1.1 GB,
from the [releases](https://github.com/kyrenaios/triveni/releases) here. It has the
texts that may be passed on.

The others are under **Downloads** (Ctrl+Shift+T), by their sources: your computer
fetches them from [DharmaNexus](https://github.com/dharmamitra/dharmanexus-sanskrit)
and makes them ready with the same program and the same corrections as ours.

When a new version of Triveṇī has corrected texts, the download button below the
library lights up, and **Update** on that page fetches the new library. What you
downloaded, your notes and our translations stay. Texts from the other sources have
"Correct", which puts our corrections in without fetching them again.

The same page has our own translations, to import and export. When you open it,
Triveṇī asks GitHub whether there are newer ones, and **Update…** shows them. If you
changed a translation yourself, it is replaced only if you tick it.

## Ask an AI

Answers come through a command-line program that you have set up and logged in
to: `agy` for Gemini, or `claude` for Claude. The passage, the versions shown
and your question are sent to that service.

## Take notes

Select words in the text, or click the number of a row and Shift-click another,
then choose Underline or Add note. A click on an underline shows its note, and all
of them are in the Notes tab. A note on the Sanskrit is there in both scripts.

You can also ask for notes, such as "annotate the difficult forms". The AI
proposes them, each is looked for in the passage, and you choose which to add.

An answer can be saved. Its question then comes first among the suggestions of
that passage, and opens without the AI.

Notes and saved questions are in `~/.local/share/triveni/notes.sqlite`: back it up.

## Keys

| Key | |
|---|---|
| Ctrl+Shift+T | downloads, and our translations |
| F1 | help |
| Ctrl+U, Ctrl+M | Underline what is selected, or add a note |
| Ctrl+Enter | Save the note |
| Ctrl+K | go to a text |
| Alt+← and Alt+→ | the page before, the next |
| Ctrl+D, Ctrl+T | the letters of the Sanskrit, of the Tibetan |
| Ctrl++ and Ctrl+− | larger, smaller |
| Ctrl+L | ask |
| F9, F10 | the library, the pane at the side |
| Ctrl+, | appearance |

## Terms

The program is under the [MIT licence](LICENSE). The texts are not: each keeps the
terms of its source, which the pane at the side names. Many are CC BY-NC-SA or CC
BY-NC, so **the library as a whole may be passed on only without charge, with credit
and under the same terms**. [data/sources.tsv](data/sources.tsv) has the terms of each
text, and [tools/cleared.py](tools/cleared.py) how they were found out. Our own
translations and corrections in `translations/` are by AI; as far as there are any
rights in them, they are [CC0](https://creativecommons.org/publicdomain/zero/1.0/).

**"Public domain" here means in the United States.** Editions and translations of 1930
and before are counted as free because the law there does so. Many countries, those of
the European Union among them, count 70 years from the death of the author, editor or
translator instead, so a book of the 1920s may still be protected there. That AI
translations have no copyright also rests on rulings in the United States. If you are
elsewhere, check the edition, which the pane at the side names, before you pass a text on.

Sources: DharmaNexus and MITRA-parallel (Dharmamitra), GRETIL, Sanskrit Wikisource,
Muktabodha, SARIT, the University of Texas at Austin, the University of Hamburg, the
Prakrit Digital Text Project, Patrick Olivelle, Mitrasaṃgraha, Itihāsa, and the Cologne
Digital Sanskrit Dictionaries. They have no part in Triveṇī and do not endorse it.
If something of yours should not be here, open an issue and it will be taken out.
