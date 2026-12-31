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

Then:

```
python3 tools/dictionary.py ~/.cache/triveni/mw/mw.txt ~/.local/share/triveni/dictionary.sqlite
python3 tools/library.py ~/.local/share/triveni/library.sqlite
```

The second takes some 20 minutes and makes a file of 1.6 GB.

Its texts are not all free to pass on. `tools/cleared.py` says which are, in
`data/sources.tsv`; for GRETIL it needs the heads of its TEI files in
`licences/gretil/`. `tools/publish.py` makes the files of a release: the library
without the others, the dictionary, and the parallels for the texts that
`tools/get.py` fetches.

## Our translations and corrections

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

`tools/headers.py` takes Muktabodha's catalogue cards off its texts, and
`tools/titles.py` has Gemini put titles with English in them into Sanskrit.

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
