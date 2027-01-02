//! The bridge on the texts and dictionaries that come with the app.

use std::sync::Arc;
use triveni_android::*;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../app/src/main/assets");
const ROMAN: View = View { devanagari: false, wylie: false, sandhi: true };
const SUTRA: &str = "SA_K06_bsu051_u";

fn library() -> Arc<Texts> {
    Texts::open(&format!("{ASSETS}/starter.sqlite"), &format!("{ASSETS}/translations.sqlite")).unwrap()
}

fn sutra(view: View) -> Arc<Passage> {
    library().passage(SUTRA, 0, view).unwrap().unwrap()
}

fn utf16(s: &str, from: u32, to: u32) -> String {
    String::from_utf16(&s.encode_utf16().skip(from as usize).take((to - from) as usize).collect::<Vec<_>>()).unwrap()
}

fn all_files(l: &Texts) -> Vec<String> {
    l.shelves().unwrap().into_iter().flat_map(|s| s.categories).flat_map(|c| c.works).map(|w| w.file).collect()
}

#[test]
fn nine_texts_come_with_the_app() {
    let l = library();
    assert_eq!(all_files(&l).len(), 9);
    assert!(l.find("vajracchedika").iter().any(|w| w.file == SUTRA));
    assert!(l.find("meghaduta").iter().any(|w| w.author == "Kālidāsa"));
    assert_eq!(l.work(SUTRA).unwrap().english, English::Ours);
    assert!(l.about(SUTRA).summary.contains("Subhūti"));
    let p = sutra(ROMAN);
    assert_eq!(p.label(), l.passages(SUTRA).unwrap()[0]);
    let versions = p.versions();
    assert!(versions.iter().any(|v| v.ours) && versions.iter().any(|v| v.lang == "bo") && versions.iter().any(|v| v.lang == "zh"));
    assert!(p.usual().iter().all(|u| versions.iter().any(|v| v.name == *u)));
    for line in p.lines() {
        assert_eq!(line.sides.len(), versions.len() + 1);
    }
}

/// What is chosen is what is shown there, in each script, and it goes to a spot
/// for a note and back.
#[test]
fn a_choice_is_where_it_is_shown() {
    let l = library();
    let notes = Notebook::open(":memory:").unwrap();
    let mut count = [0; 2];
    for devanagari in [false, true] {
        for wylie in [false, true] {
            for file in all_files(&l) {
                let p = l.passage(&file, 0, View { devanagari, wylie, sandhi: true }).unwrap().unwrap();
                for (row, line) in p.lines().iter().enumerate().step_by(9) {
                    for (side, shown) in line.sides.iter().enumerate() {
                        let n = shown.text.encode_utf16().count() as u32;
                        for s in &shown.styled {
                            assert!(s.start < s.end && s.end <= n, "{file} {row} {side} {s:?}");
                        }
                        for at in (0..n).step_by(11) {
                            let Some(c) = p.choose(side as u32, row as u32, at, row as u32, at) else { continue };
                            assert_eq!(utf16(&shown.text, c.from, c.to), c.text, "{file} {row} {side}");
                            assert!(!c.whole && c.side == side as u32 && c.from_row == row as u32);
                            count[0] += 1;
                            if at == 11 {
                                let id = notes.add(&p, Some(c.clone()), "", "").unwrap();
                                let back = notes.on(&p, &l).unwrap().into_iter().find(|j| j.id == id).unwrap();
                                assert!(!back.lost);
                                let m = &back.marks[0];
                                assert_eq!((m.row, m.side), (c.from_row, c.side), "{file} {c:?}");
                                assert!(m.start <= c.from && m.end >= c.to, "{file} {c:?} {m:?}");
                                notes.delete(id).unwrap();
                                count[1] += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(count[0] > 3000 && count[1] > 300, "{count:?}");
}

#[test]
fn a_drag_across_rows_takes_the_rows() {
    let p = sutra(ROMAN);
    let c = p.choose(1, 4, 3, 2, 0).unwrap();
    assert!(c.whole && (c.from_row, c.to_row) == (2, 4) && c.text.lines().count() == 3);
    assert!(c.place.contains('–'), "{}", c.place);
    assert!(p.choose(0, 9999, 0, 9999, 0).is_none() && p.choose(99, 0, 0, 0, 0).is_none());
}

#[test]
fn words_are_looked_up_in_both_languages() {
    let lexicon = Lexicon::open(ASSETS).unwrap();
    for view in [ROMAN, View { devanagari: true, wylie: true, sandhi: true }] {
        let p = sutra(view);
        let (mut sanskrit, mut tibetan, mut found) = (0, 0, [0, 0]);
        let bo = p.versions().iter().position(|v| v.lang == "bo").unwrap() as u32 + 1;
        for (row, line) in p.lines().iter().enumerate().take(40) {
            for side in [0, bo] {
                let n = line.sides[side as usize].text.encode_utf16().count() as u32;
                for at in (0..n).step_by(15) {
                    let Some(c) = p.choose(side, row as u32, at, row as u32, at) else { continue };
                    let Some(looked) = lexicon.look(&p, c).unwrap() else { continue };
                    assert_eq!(looked.tibetan, side == bo);
                    if looked.tibetan {
                        tibetan += 1;
                        assert!(!looked.wylie.is_empty() && !looked.phonetics.is_empty(), "{looked:?}");
                        assert!(looked.words.iter().all(|w| !w.phonetics.is_empty() && w.place.is_some()));
                    } else {
                        sanskrit += 1;
                        assert!((looked.first as usize) < looked.words.len());
                    }
                    if let Some(w) = looked.words.get(looked.first as usize) {
                        found[looked.tibetan as usize] += !lexicon.entries(looked.tibetan, &w.key).unwrap().is_empty() as i32;
                    }
                }
            }
        }
        assert!(sanskrit > 100 && tibetan > 100, "{sanskrit} {tibetan}");
        assert!(found[0] * 10 > sanskrit * 8 && found[1] * 10 > tibetan * 9, "{found:?} of {sanskrit}, {tibetan}");
    }
}

#[test]
fn an_answer_cites_and_proposes() {
    let p = sutra(ROMAN);
    let line = &p.lines()[2];
    let word = line.sides[0].text.split(' ').next().unwrap();
    let prompt = p.prompt(p.usual(), 0, vec![], "Why?");
    assert!(prompt.input.contains("Why?") && prompt.input.contains(word) && !modes().is_empty());
    let text = format!("**Yes** [{}], not [999].\n\n```notes\n[{{\"place\": \"{}\", \"quote\": \"{word}\", \"note\": \"N\"}}]\n```", line.reference, line.reference);
    let a = p.answer(&text);
    assert!(a.cited == 1 && a.unknown == ["999"] && !a.garbled, "{a:?}");
    assert_eq!(a.proposals[0].on.as_ref().unwrap().from_row, 2);
    assert!(a.blocks[0].spans.iter().any(|s| s.cites.as_deref() == Some(line.reference.as_str())));
}

#[test]
fn a_note_is_rewritten_and_an_answer_kept() {
    let (l, p) = (library(), sutra(ROMAN));
    let notes = Notebook::open(":memory:").unwrap();
    let id = notes.add(&p, None, "About all", "").unwrap();
    notes.rewrite(&p, &l, id, "Other").unwrap();
    let all = notes.on(&p, &l).unwrap();
    assert!(all.len() == 1 && all[0].body == "Other" && all[0].marks.is_empty() && !all[0].lost);
    let e = Exchange { question: "q".into(), answer: "a".into(), model: "m".into(), mode: modes()[0].clone() };
    notes.save(&p, e.clone()).unwrap();
    assert_eq!(notes.saved(&p).unwrap(), [e]);
    notes.forget(&p, "q").unwrap();
    assert!(notes.saved(&p).unwrap().is_empty());
}

#[test]
fn a_copy_is_checked_before_it_is_taken() {
    let dir = std::env::temp_dir().join(format!("triveni-settle-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (copy, to) = (dir.join("copy"), dir.join("library.sqlite"));
    let loader = Loader::new(to.to_str().unwrap());
    let whole = std::fs::read(format!("{ASSETS}/starter.sqlite")).unwrap();
    for bad in [&b"something else"[..], &whole[..whole.len() / 2]] {
        std::fs::write(&copy, bad).unwrap();
        assert!(loader.settle(copy.to_str().unwrap()).is_err() && !to.exists());
    }
    std::fs::write(&copy, &whole).unwrap();
    loader.settle(copy.to_str().unwrap()).unwrap();
    assert!(to.exists() && !copy.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}
