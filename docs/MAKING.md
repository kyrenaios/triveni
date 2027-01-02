# How the library is made

## Make the library

This makes all of it anew, from the sources. Nobody needs it to use Triveṇī.
Put these under `~/.cache/triveni` (about 3 GB):

| What | Where |
|---|---|
| [dharmanexus-sanskrit](https://github.com/dharmamitra/dharmanexus-sanskrit): segments, translations, `SA_files.json`, `SA_category-names.json` | `nexus/segments/TEXT.json.gz`, `nexus/translations/MODEL~TEXT.json.gz`, the commit in `nexus/COMMIT` |
| DharmaNexus's list of the Chinese texts, `ZH_files.json` | `zh/` |
| [MITRA-parallel](https://github.com/dharmamitra/mitra-parallel) v3, the Sanskrit-Tibetan and Sanskrit-Chinese parts | `mitra/sa-bo.gz`, `mitra/sa-zh.gz` |
| [mitrasamgraha-dataset](https://github.com/dharmamitra/mitrasamgraha-dataset) | `mitra/mitrasamgraha-dataset/` |
| [Itihāsa](https://github.com/rahular/itihasa), the Rāmāyaṇa | `ramayana.json` |
| `mw.txt` of the [Cologne dictionaries](https://github.com/sanskrit-lexicon/csl-orig) | `mw/mw.txt` |
| `HopkinsDict.xml`, in the [TEI of Hopkins's dictionary](https://glossaries.dila.edu.tw/glossaries/JHK?locale=en) at DILA | `hopkins/HopkinsDict.xml` |
| `glossary-download.xml` of 84000, of February 2024, when it was under CC BY: it is [in an old commit](https://github.com/christiansteinert/tibetan-dictionary/blob/1ebfad5751be194d0f53f008d2a57ac7999b0a1c/_input/dictionaries/conversion/84000/glossary-download.xml) of Christian Steinert's dictionary. Later ones are under CC BY-NC-ND | `84000/glossary-download.xml` |
| `mahavyutpatti.dila.tei.p5.xml`, in the [TEI of the Mahāvyutpatti](https://glossaries.dila.edu.tw/glossaries/MVP?locale=en) at DILA | `mahavyutpatti/mahavyutpatti.dila.tei.p5.xml` |

Then:

```
python3 tools/dictionary.py ~/.cache/triveni/mw/mw.txt ~/.local/share/triveni/dictionary.sqlite
python3 tools/tibetan.py hopkins ~/.cache/triveni/hopkins/HopkinsDict.xml ~/.local/share/triveni
python3 tools/tibetan.py 84000 ~/.cache/triveni/84000/glossary-download.xml ~/.local/share/triveni
python3 tools/tibetan.py mahavyutpatti ~/.cache/triveni/mahavyutpatti/mahavyutpatti.dila.tei.p5.xml ~/.local/share/triveni
python3 tools/library.py ~/.local/share/triveni/library.sqlite
```

The last takes some 20 minutes and makes a file of 1.6 GB.

Its texts are not all free to pass on. `tools/cleared.py` says which are, in
`data/sources.tsv`; for GRETIL it needs the heads of its TEI files in
`licences/gretil/`. `tools/publish.py` makes the files of a release: the library
without the others, the dictionaries, and the parallels for the texts that
`tools/get.py` fetches.

## Our translations and corrections

`tools/chinese.py`, which `tools/library.py` uses, puts closing quotes and stops of
the Chinese that DharmaNexus has at the head of a segment back at the end of the
one before; those whose segment is not in the data are left out.

`tools/check_words.py` has Gemini look for errors in the word analysis of a text;
what it finds goes to `translations/words/` with the reasons in a log beside it.

`tools/translate.py` translates a text from the Sanskrit alone, 40 rows at a
time, through `agy`; it can be stopped and run again. The results are in
`translations/`, and `tools/review.py` has Gemini go over them again. Corrections to
the analysis of words go in `translations/words/`, and `tools/library.py LIBRARY
--update TEXT` takes those in.

The app keeps the translations in a database of its own,
`~/.local/share/triveni/translations.sqlite`, which the library can be made again
without. Import and export them, one text or all, with the pen below the list of
texts (Ctrl+Shift+T), or take files in with `triveni --import FILE...`. Ours are
shown in place of DharmaNexus's; rows that ours lacks still have DharmaNexus's.

To publish a translation, or a correction to one, commit `translations/TEXT.json`, run
`tools/ours.py`, and commit the `translations/published.json` that it writes. Every
Triveṇī looks at that list on GitHub's main branch and offers what is newer, without
a release. A text that is not finished stays out of git.

`tools/headers.py` takes Muktabodha's catalogue cards off its texts, and
`tools/titles.py` has Gemini put titles with English in them into Sanskrit.

## What editors and typists added

The e-texts mix the works with codes, page numbers, footnotes, readings of
manuscripts, and headings or whole introductions in English and German.
`tools/clean.py` takes out what follows a pattern, as `tools/library.py` makes a
text. For lines that are less plain, `tools/notes.py` asks Gemini whether they belong
to the work; `tools/notes.py --write` puts what it judged into `translations/clean/`,
with the sum of each line, so that a line that has changed since is left alone.
`tools/shorten.py` then has Gemini shorten the English that stood partly for lines
that are gone: it names the words to take out, and words that are not there are not
taken. The result is in `translations/english/`. It says only where those words stand,
for not all of these translations may be passed on. Run in this order: `notes.py`,
`notes.py --write`, `notes.py --between`, `notes.py --write`, `shorten.py`,
`shorten.py --write`.

A code in brackets before a verse, as in the Atharvaveda, becomes the number of the
row. What a commentator cites, `’’ [RV_4,30.1] iti`, stays. From DharmaNexus's English
`clean.english` takes the codes and what the model said of its task ("The provided text
ends abruptly").

## A new release of the texts

```
python3 tools/publish.py LIBRARY.sqlite DICTIONARY.sqlite TIBETAN_DIR OUT_DIR texts-3
```

makes the six files of the release and writes their sizes and sums, and the tag, into
`data/downloads.json`. Put the files into a GitHub release with that tag **before** the
commit is pushed. Whoever has the new version of the program then sees "Newer texts are
out" under Downloads. `tools/get.py update` fetches the new library beside the old one and
takes over the texts that differ; texts that were downloaded from a source are made anew
from what is on the disk. When `tools/library.py` or `tools/clean.py` makes the texts
otherwise than before, raise `BUILDER` in `tools/library.py`.

To try a release before it is out, set `TRIVENI_RELEASE` to an address that has its files.

## Words written together

The texts are kept in Roman letters with a space between words, also where sandhi
joins them: `sarvair arhadbhiḥ`. Devanagari writes them together, सर्वैरर्हद्भिः, and
the spaces tell the dictionary and the notes which words are in it.

Some editions leave words without sandhi. In the Vimalakīrti and the Śatakatraya, AI
added it (`tools/sandhi.py`, `translations/sandhi/`): point at a row to see what
the edition has, or turn this off in the settings to see the edition only.

## Words in Tibetan

Tibetan marks its syllables, not its words, and the library has it so. On a click
`src/tibetan.rs` looks for the longest words of the dictionaries in the phrase, and
offers the shorter ones beside them. Endings such as `-'i`, `-s` and `-r` are taken
off where the whole has no entry. The names of 84000 come second where they would take
the place of a common word: `lag` is a hand before it is a star.

## Other editions

The Buddhacarita notes where Cowell's edition differs from Johnston's, which is
the text here (`tools/readings.py`). What only Cowell has is coloured, and words
that he reads otherwise are underlined: point at the row, or look the word up.
In all texts, what stands in square, curly or pointed brackets is dimmed.
