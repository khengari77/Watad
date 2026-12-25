//! The skeleton set is sound relative to `convert`: for a text that
//! `convert` reads, with the marks of some letters taken away, every way of
//! putting marks back that the input contract allows, read under every
//! choice vector, gives beats in the set.

use proptest::prelude::*;
use watad_kitaba::{Fault, convert, skeleton};
use watad_types::Beat;

const SPEC: &str = include_str!("../../../spec/orthography/kitaba-v1.md");

const SHADDA: char = '\u{651}';
const SUKUN: char = '\u{652}';
const DAGGER: char = '\u{670}';

/// The whole marks a consonant may be given: none, a vowel, a sukun, a
/// tanwin, and a vowel or tanwin with a shadda.
const MARKS: [&str; 14] = [
    "",
    "\u{64E}",
    "\u{64F}",
    "\u{650}",
    "\u{652}",
    "\u{651}\u{64E}",
    "\u{651}\u{64F}",
    "\u{651}\u{650}",
    "\u{64B}",
    "\u{64C}",
    "\u{64D}",
    "\u{651}\u{64B}",
    "\u{651}\u{64C}",
    "\u{651}\u{64D}",
];

/// A letter with its marks, or a space or tatweel (no letter).
#[derive(Debug, Clone)]
struct Unit {
    letter: Option<char>,
    marks: Vec<char>,
    /// The first letter of its word.
    first: bool,
}

fn mark(c: char) -> bool {
    ('\u{64B}'..='\u{652}').contains(&c) || c == DAGGER
}

fn units(text: &str) -> Vec<Unit> {
    let mut out: Vec<Unit> = Vec::new();
    let mut open = true;
    for c in text.chars() {
        if mark(c) && out.last().is_some_and(|u| u.letter.is_some()) {
            out.last_mut().unwrap().marks.push(c);
            continue;
        }
        let letter = !(c == ' ' || c == '\u{640}' || mark(c));
        out.push(Unit {
            letter: letter.then_some(c),
            marks: if letter { vec![] } else { vec![c] },
            first: letter && open,
        });
        if c == ' ' {
            open = true;
        } else if letter {
            open = false;
        }
    }
    out
}

fn render(units: &[Unit]) -> String {
    units
        .iter()
        .flat_map(|u| u.letter.into_iter().chain(u.marks.iter().copied()))
        .collect()
}

/// A letter that can carry marks other than the dagger alif.
fn consonant(u: &Unit) -> bool {
    u.letter
        .is_some_and(|c| !matches!(c, 'ا' | 'ٱ' | 'ى' | 'آ'))
}

/// The beats of every reading of `text`, under every choice vector.
fn readings(text: &str) -> Vec<Vec<Beat>> {
    let mut out = Vec::new();
    let mut todo: Vec<Vec<u8>> = vec![vec![]];
    while let Some(prefix) = todo.pop() {
        let Ok(reading) = convert(text, &prefix) else {
            continue;
        };
        match reading.sites.get(prefix.len()) {
            None => out.push(reading.beats()),
            Some(site) => {
                for option in 0..site.choice.options() {
                    let mut next = prefix.clone();
                    next.push(option);
                    todo.push(next);
                }
            }
        }
    }
    out
}

/// The marks letter `u` may be given when it shows only its written ones:
/// every whole mark that keeps them, and no added sukun or shadda on a
/// word's first letter.
fn fillings(u: &Unit) -> Vec<String> {
    let dagger = u.marks.contains(&DAGGER);
    let written: Vec<char> = u.marks.iter().copied().filter(|c| *c != DAGGER).collect();
    MARKS
        .iter()
        .filter(|m| written.iter().all(|c| m.contains(*c)))
        .filter(|m| {
            !u.first
                || (!m.contains(SUKUN) || written.contains(&SUKUN))
                    && (!m.contains(SHADDA) || written.contains(&SHADDA))
        })
        .map(|m| {
            let mut m = m.to_string();
            if dagger {
                m.push(DAGGER);
            }
            m
        })
        .collect()
}

/// Every vocalization of `units` with letters `open` filled in.
fn vocalizations(units: &[Unit], open: &[usize]) -> Vec<String> {
    let mut out = vec![units.to_vec()];
    for &i in open {
        let mut next = Vec::new();
        for v in &out {
            for m in fillings(&units[i]) {
                let mut v = v.clone();
                v[i].marks = m.chars().collect();
                next.push(v);
            }
        }
        out = next;
    }
    out.iter().map(|v| render(v)).collect()
}

/// Checks soundness for `text` with the marks of letters `open` taken away
/// (all of them, or only those `keep` names).
fn sound(text: &str, open: &[usize], keep: &dyn Fn(usize, char) -> bool) -> Result<(), String> {
    if convert(text, &[]).is_err() {
        return Ok(());
    }
    let mut stripped = units(text);
    for &i in open {
        let marks = &mut stripped[i].marks;
        marks.retain(|c| *c == DAGGER || keep(i, *c));
    }
    let shown = render(&stripped);
    let set = skeleton(&shown).map_err(|e| format!("{shown}: {e:?}"))?;
    for v in vocalizations(&stripped, open) {
        for beats in readings(&v) {
            if !set.accepts(&beats) {
                let b: String = beats.iter().map(|b| b.symbol()).collect();
                return Err(format!("{text} → {shown}: {v} gives {b}, not in the set"));
            }
        }
    }
    Ok(())
}

fn strip_all(_: usize, _: char) -> bool {
    false
}

/// The texts of the spec's vectors.
fn vectors() -> Vec<&'static str> {
    SPEC.lines()
        .filter(|l| l.starts_with("| V") && l[3..].starts_with(|c: char| c.is_ascii_digit()))
        .map(|l| l.split('|').nth(2).unwrap().trim())
        .collect()
}

#[test]
fn every_vector_with_one_or_two_near_letters_stripped_is_in_its_set() {
    let vectors = vectors();
    assert_eq!(vectors.len(), 80);
    for text in vectors {
        let u = units(text);
        let open: Vec<usize> = (0..u.len()).filter(|i| consonant(&u[*i])).collect();
        sound(text, &[], &strip_all).unwrap();
        for (n, &i) in open.iter().enumerate() {
            sound(text, &[i], &strip_all).unwrap();
            // Letters act on their neighbours, so pairs of near letters.
            for &j in open[n + 1..].iter().take(3) {
                sound(text, &[i, j], &strip_all).unwrap();
            }
        }
    }
}

#[test]
fn every_vector_stripped_whole_holds_its_own_beats() {
    for text in vectors() {
        let u = units(text);
        let mut bare = u.clone();
        for b in &mut bare {
            b.marks.retain(|c| *c == DAGGER || b.letter.is_none());
        }
        let set = skeleton(&render(&bare)).unwrap();
        for beats in readings(text) {
            assert!(set.accepts(&beats), "{text}");
        }
    }
}

/// Pieces of text that `convert` mostly reads, as in `properties.rs`.
const PIECES: [&str; 40] = [
    "هَذَا",
    "عَمْرٌو",
    "أُولَئِكَ",
    "اللَّهِ",
    "هُ",
    "هِ",
    "قَ",
    "مِ",
    "لُ",
    "بَ",
    "وَ",
    "يَ",
    "فَ",
    "كَ",
    "لِ",
    "بِ",
    "دْ",
    "لْ",
    "وْ",
    "يْ",
    "نْ",
    "قَّ",
    "لَّ",
    "مٌ",
    "بٍ",
    "بًا",
    "تًى",
    "ا",
    "ا",
    "ى",
    "و",
    "ي",
    "ال",
    "ٱل",
    "آ",
    "إ",
    "هَٰ",
    " ",
    " ",
    " ",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    /// Random text, a few letters with some or all of their marks taken
    /// away, and every way of putting marks back.
    #[test]
    fn random_text_with_marks_missing_is_in_its_set(
        picks in prop::collection::vec(0..PIECES.len(), 1..10),
        chosen in prop::collection::vec(any::<prop::sample::Index>(), 0..4),
        kept in any::<u8>(),
    ) {
        let text: String = picks.iter().map(|p| PIECES[*p]).collect();
        let u = units(&text);
        let consonants: Vec<usize> = (0..u.len()).filter(|i| consonant(&u[*i])).collect();
        let mut open: Vec<usize> = Vec::new();
        if !consonants.is_empty() {
            for c in &chosen {
                let i = *c.get(&consonants);
                if !open.contains(&i) {
                    open.push(i);
                }
            }
        }
        // Some letters keep a shadda, others a vowel or tanwin.
        let keep = move |i: usize, c: char| match (kept >> (i % 4)) & 3 {
            1 => c == SHADDA,
            2 => c != SHADDA,
            _ => false,
        };
        prop_assert_eq!(sound(&text, &open, &keep), Ok(()));
    }
}

#[test]
fn written_marks_convert_never_reads_are_errors() {
    for (text, at) in [
        ("قَاَ", 4),
        ("قّْ", 0),
        ("قٌٰ", 0),
        ("قُٰ", 0),
        ("قْٰ", 0),
        ("آَ", 0),
        ("ٱّ", 0),
        ("قَىَ", 4),
        ("قَىّ", 4),
        ("قَاٰ", 4),
    ] {
        let e = skeleton(text).unwrap_err();
        assert_eq!((e.fault, e.start), (Fault::Marks, at), "{text}");
    }
    assert_eq!(skeleton("قx").unwrap_err().fault, Fault::Unknown);
    // A word that kitaba refuses by its letters, with no entry it fits.
    let e = skeleton("قال ههنا").unwrap_err();
    assert_eq!((e.fault, e.start), (Fault::Unsupported, 7));
    // A word of the table is read by its entry.
    assert!(skeleton("هذا").is_ok());
    // A dagger alif on ى is read.
    assert!(skeleton("عَلَىٰ").is_ok());
}
