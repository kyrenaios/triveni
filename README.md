# Triveṇī

Sanskrit texts on your desktop, each beside its Tibetan, Chinese and English
versions as far as there are any. Named for the meeting of the three rivers;
a sister of Diptych, which has the Greek and Latin classics.

- About 3,700 texts: the epics, poetry and drama, Buddhist scriptures and
  treatises, the Vedas, the Purāṇas, śāstra and tantra
- Eleven shelves with categories inside, sorted by `tools/shelves.py`; above them
  the starred texts, then those with a whole translation of ours
- Search by title or author in the sidebar (or Ctrl+K), in Devanagari or in Roman
  letters, with or without diacritics; "Shankara" and "Krishna" do as well
- The title and the author in Devanagari or Roman letters by a click on them, in a
  typeface of their own; the genitives of the authors are in `src/authors.tsv`
- Any number of versions side by side, with the Sanskrit or another language on
  top or all in one line, and one below the other where there is no room; choose
  in the Versions menu
- "Not aligned" where the program found no match: the version may still have
  the passage
- Sanskrit in Devanagari or Roman letters, Tibetan in its own or in Wylie's
- Double-click a Sanskrit word for its parts, their grammar and their entries
  in Monier-Williams
- Ask an AI about the passage: answers cite its rows

## What to trust

- **English marked AI is not reviewed.** "English, ours" was translated from
  this Sanskrit and nothing else. "English, DharmaNexus" may follow the Tibetan
  or the Chinese where they differ from the Sanskrit: it is shown where
  there is no translation of ours or in print.
- **The analysis of the words is automatic** and sometimes wrong. The worst
  mistakes lose a "not": the word card points out where one may hide.
- Printed translations were matched to the rows by a program, and may follow
  another edition.

## Install

You need Rust, GTK 4.14, libadwaita 1.7 and `glib-compile-resources`. Then
`make install PREFIX=$HOME/.local`. Recommended typefaces: Chandas, EB Garamond,
Noto Serif Tibetan, Noto Serif CJK TC and Fira Sans.

## Make the library

Triveṇī comes without texts. Put these under `~/.cache/triveni` (about 3 GB):

| What | Where |
|---|---|
| [dharmanexus-sanskrit](https://github.com/dharmamitra/dharmanexus-sanskrit): segments, translations, `SA_files.json`, `SA_category-names.json` | `nexus/segments/TEXT.json.gz`, `nexus/translations/MODEL~TEXT.json.gz`, the commit in `nexus/COMMIT` |
| DharmaNexus's list of the Chinese texts, `ZH_files.json` | `zh/` |
| [MITRA-parallel](https://github.com/dharmamitra/mitra-parallel) v3, the Sanskrit-Tibetan and Sanskrit-Chinese parts | `mitra/sa-bo.gz`, `mitra/sa-zh.gz` |
| [mitrasamgraha-dataset](https://github.com/dharmamitra/mitrasamgraha-dataset) | `mitra/mitrasamgraha-dataset/` |
| [Itihāsa](https://github.com/rahular/itihasa), the Rāmāyaṇa | `ramayana.json` |
| `mw.txt` of the [Cologne dictionaries](https://github.com/sanskrit-lexicon/csl-orig) | `mw/mw.txt` |

Then, with [pyewts](https://pypi.org/project/pyewts/) installed:

```
python3 tools/dictionary.py ~/.cache/triveni/mw/mw.txt ~/.local/share/triveni/dictionary.sqlite
python3 tools/library.py ~/.local/share/triveni/library.sqlite
```

The second takes some 20 minutes and makes a file of 1.6 GB.

The texts keep the terms of their sources, and many are for private study only.
MITRA-parallel is CC BY-NC-SA 4.0. Do not pass the library on.

## Our translations

`tools/chinese.py`, which `tools/library.py` uses, puts closing quotes and stops of
the Chinese that DharmaNexus has at the head of a segment back at the end of the
one before; those whose segment is not in the data are left out.

`tools/check_words.py` has Gemini look for errors in the word analysis of a text;
what it finds goes to `translations/words/` with the reasons in a log beside it.

`tools/translate.py` translates a text from the Sanskrit alone, 40 rows at a
time, through `agy`; it can be stopped and run again. The results are in
`translations/`, and `tools/review.py` has Gemini go over them again. Corrections to the analysis of words go in `translations/words/`,
and `tools/library.py LIBRARY --update TEXT` takes those in.

The app keeps the translations in a database of its own,
`~/.local/share/triveni/translations.sqlite`, which the library can be made again
without. Import and export them, one text or all, with the pen below the list of
texts (Ctrl+Shift+T), or take files in with `triveni --import FILE...`. Ours are
shown in place of DharmaNexus's; rows that ours lacks still have DharmaNexus's.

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

## Words written together

The texts are kept in Roman letters with a space between words, also where sandhi
joins them: `sarvair arhadbhiḥ`. Devanagari writes them together, सर्वैरर्हद्भिः, and
the spaces tell the dictionary and the notes which words are in it.

Some editions leave words without sandhi. In the Vimalakīrti and the Śatakatraya, AI
added it (`tools/sandhi.py`, `translations/sandhi/`): point at a row to see what
the edition has, or turn this off in the settings to see the edition only.

## Other editions

The Buddhacarita notes where Cowell's edition differs from Johnston's, which is
the text here (`tools/readings.py`). What only Cowell has is coloured, and words
that he reads otherwise are underlined: point at the row, or look the word up.
In all texts, what stands in square, curly or pointed brackets is dimmed.

## Keys

| Key | |
|---|---|
| Ctrl+Shift+T | Our translations |
| Ctrl+U, Ctrl+M | Underline what is selected, or add a note |
| Ctrl+Enter | Save the note |
| Ctrl+K | go to a text |
| Alt+← and Alt+→ | the page before, the next |
| Ctrl+D, Ctrl+T | the letters of the Sanskrit, of the Tibetan |
| Ctrl++ and Ctrl+− | larger, smaller |
| Ctrl+L | ask |
| F9, F10 | the library, the pane at the side |
| Ctrl+, | appearance |
