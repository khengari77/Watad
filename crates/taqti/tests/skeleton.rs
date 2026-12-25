//! Underspecified input: the meters a verse with missing marks may fit, the
//! cap, determinism, replay, and soundness through to the meters.

use proptest::prelude::*;
use watad_daira::MeterName;
use watad_kitaba::Fault;
use watad_lugha::{
    catalog,
    meter::{MeterProfile, Scope},
};
use watad_taqti::skeleton::{Outcome, Scan, WORK, check, scan, scan_with};
use watad_taqti::{Error, Half};
use watad_types::Beat;

const SADR: &str = "قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ";
const AJUZ: &str = "بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ";
/// The key of الطويل, with no marks.
const KEY: [&str; 2] = ["طويل له دون البحور فضائل", "فعولن مفاعيلن فعولن مفاعل"];
const SCOPE: Scope = Scope {
    context: 0,
    initial: false,
};

fn profiles() -> Vec<MeterProfile> {
    catalog::meters()
        .filter_map(|m| catalog::hashimi(m).unwrap())
        .collect()
}

/// The text with every mark but the dagger alif taken away.
fn bare(text: &str) -> String {
    text.chars()
        .filter(|c| !('\u{64B}'..='\u{652}').contains(c))
        .collect()
}

fn run(sadr: &str, ajuz: &str) -> Scan {
    let p = profiles();
    let result = scan(&p, SCOPE, sadr, ajuz).unwrap();
    assert!(check(&p, SCOPE, sadr, ajuz, &result));
    result
}

#[test]
fn the_key_of_al_tawil_with_no_marks_leaves_one_meter() {
    let result = run(KEY[0], KEY[1]);
    assert_eq!(result.outcome, Outcome::Unique(MeterName::Tawil));
    assert_eq!(result.survivors.len(), 1);
    assert_eq!((result.markable, result.unmarked), ([18, 20], [18, 20]));
}

#[test]
fn the_muallaqa_verse_with_no_marks_leaves_several() {
    let result = run(&bare(SADR), &bare(AJUZ));
    let Outcome::Several(meters) = &result.outcome else {
        panic!("{:?}", result.outcome);
    };
    assert_eq!(meters.len(), 10);
    assert_eq!(meters[0], MeterName::Tawil);
    // Vocalized, it leaves only الطويل.
    let full = run(SADR, AJUZ);
    assert_eq!(full.outcome, Outcome::Unique(MeterName::Tawil));
}

#[test]
fn a_set_that_fits_no_profile_is_none() {
    let result = run("قال", "قال");
    assert_eq!(result.outcome, Outcome::None);
    assert!(result.survivors.is_empty());
}

#[test]
fn a_single_line_form_takes_an_empty_ajuz() {
    let p = profiles();
    let result = scan(&p, SCOPE, &bare(SADR), "").unwrap();
    assert!(check(&p, SCOPE, &bare(SADR), "", &result));
    for s in &result.survivors {
        assert!(s.ajuz.is_empty());
    }
}

#[test]
fn the_same_verse_gives_the_same_scan() {
    let (a, b) = (run(&bare(SADR), &bare(AJUZ)), run(&bare(SADR), &bare(AJUZ)));
    assert_eq!(a.outcome, b.outcome);
    let witnesses = |s: &Scan| -> Vec<_> {
        s.survivors
            .iter()
            .map(|v| {
                (
                    v.profile,
                    v.sadr.clone(),
                    v.ajuz.clone(),
                    v.certificate.form,
                )
            })
            .collect()
    };
    assert_eq!(witnesses(&a), witnesses(&b));
}

#[test]
fn every_survivor_is_shown_by_strings_of_both_sets() {
    let p = profiles();
    let (s, a) = (bare(SADR), bare(AJUZ));
    let result = run(&s, &a);
    let (ss, aa) = (
        watad_kitaba::skeleton(&s).unwrap(),
        watad_kitaba::skeleton(&a).unwrap(),
    );
    for v in &result.survivors {
        assert!(ss.accepts(&v.sadr) && aa.accepts(&v.ajuz));
        assert!(p[v.profile].check(SCOPE, &v.sadr, &v.ajuz, &v.certificate));
    }
    // The survivors are in profile order, each once.
    assert!(
        result
            .survivors
            .windows(2)
            .all(|w| w[0].profile < w[1].profile)
    );
}

#[test]
fn the_cap_stops_the_search_and_reports_nothing() {
    let p = profiles();
    let (s, a) = (bare(SADR), bare(AJUZ));
    for cap in [0, 1, 100] {
        let result = scan_with(&p, SCOPE, &s, &a, cap).unwrap();
        assert_eq!(result.outcome, Outcome::TooMany { cap });
        assert!(result.survivors.is_empty());
        assert!(check(&p, SCOPE, &s, &a, &result));
    }
    // The default cap is far from reached on the usage profiles.
    assert!(
        scan_with(&p, SCOPE, &s, &a, WORK / 64)
            .is_ok_and(|r| r.outcome != Outcome::TooMany { cap: WORK / 64 })
    );
}

#[test]
fn a_tampered_scan_does_not_replay() {
    let p = profiles();
    let (s, a) = (bare(SADR), bare(AJUZ));
    let fresh = || scan(&p, SCOPE, &s, &a).unwrap();
    let fails = |result: Scan| assert!(!check(&p, SCOPE, &s, &a, &result));
    // A witness that is not in its set.
    let mut r = fresh();
    r.survivors[0].sadr = vec![Beat::Sakin; r.survivors[0].sadr.len()];
    fails(r);
    let mut r = fresh();
    r.survivors[0].ajuz.push(Beat::Sakin);
    fails(r);
    // A survivor left out, or the order swapped.
    let mut r = fresh();
    r.survivors.remove(0);
    fails(r);
    let mut r = fresh();
    r.survivors.swap(0, 1);
    fails(r);
    // A survivor named twice.
    let mut r = fresh();
    r.survivors.insert(1, fresh().survivors.remove(0));
    fails(r);
    // A certificate on another profile.
    let mut r = fresh();
    r.survivors[0].profile = r.survivors[1].profile;
    fails(r);
    let mut r = fresh();
    r.survivors[0].profile = p.len();
    fails(r);
    // Another outcome, or other counts.
    let mut r = fresh();
    r.outcome = Outcome::Unique(MeterName::Tawil);
    fails(r);
    let mut r = fresh();
    r.unmarked[1] += 1;
    fails(r);
    let mut r = fresh();
    r.markable[0] -= 1;
    fails(r);
    // Another text.
    let r = fresh();
    assert!(!check(&p, SCOPE, SADR, &a, &r));
    assert!(!check(&p, SCOPE, &s, "قx", &r));
    // A too-many claim the search does not make, or one with survivors.
    let mut r = fresh();
    r.outcome = Outcome::TooMany { cap: WORK };
    r.survivors.clear();
    fails(r);
    let mut r = scan_with(&p, SCOPE, &s, &a, 5).unwrap();
    r.survivors = fresh().survivors;
    fails(r);
}

#[test]
fn refused_text_is_an_error_naming_its_half() {
    let p = profiles();
    let e = scan(&p, SCOPE, "قx", "قx").err().unwrap();
    let Error::Text { half, error } = e else {
        panic!()
    };
    assert_eq!((half, error.fault), (Half::Sadr, Fault::Unknown));
    let e = scan(&p, SCOPE, "قال", "قال ههنا").err().unwrap();
    let Error::Text { half, error } = e else {
        panic!()
    };
    assert_eq!(
        (half, error.fault, error.start),
        (Half::Ajuz, Fault::Unsupported, 7)
    );
}

/// A letter of the spelled verses, as in `composed.rs`.
const CONSONANTS: [char; 10] = ['ب', 'ت', 'د', 'ر', 'س', 'ع', 'ق', 'م', 'ن', 'ج'];
const BEFORE_ALIF: [char; 6] = ['ت', 'د', 'ر', 'س', 'ع', 'ن'];

/// A spelling of `beats`: a متحرك letter with a vowel, then for a ساكن a
/// letter with a sukun or the long vowel of that vowel. A word break may
/// come before any متحرك letter.
fn spell(beats: &[Beat], picks: &[usize]) -> String {
    let mut out = String::new();
    let mut pick = picks.iter().cycle().copied();
    let mut vowel = None;
    for (i, beat) in beats.iter().enumerate() {
        let k = pick.next().unwrap_or(0);
        match beat {
            Beat::Mutaharrik => {
                if i > 0 && k % 3 == 0 {
                    out.push(' ');
                }
                let long = beats.get(i + 1) == Some(&Beat::Sakin) && k % 2 == 1;
                let letters: &[char] = if long { &BEFORE_ALIF } else { &CONSONANTS };
                out.push(letters[k % letters.len()]);
                let v = ['\u{64E}', '\u{64F}', '\u{650}'][(k / 7) % 3];
                out.push(v);
                vowel = long.then_some(v);
            }
            Beat::Sakin => match vowel.take() {
                Some('\u{64E}') => out.push('ا'),
                Some('\u{64F}') => out.push('و'),
                Some(_) => out.push('ي'),
                None => {
                    out.push(CONSONANTS[k % CONSONANTS.len()]);
                    out.push('\u{652}');
                }
            },
        }
    }
    out
}

/// The beats of form `f`, taking alternative `picks[i] % len` at slot `i`.
fn sample(p: &MeterProfile, f: usize, picks: &[usize]) -> (Vec<Beat>, Vec<Beat>) {
    let form = &p.kernel().forms[f];
    let beat = |b: &u8| {
        if *b == 1 {
            Beat::Mutaharrik
        } else {
            Beat::Sakin
        }
    };
    let half = |slots: &[watad_checker::language::Slot], offset: usize| {
        slots
            .iter()
            .enumerate()
            .flat_map(|(i, slot)| {
                let k = picks.get(offset + i).copied().unwrap_or(0) % slot.words.len();
                slot.words[k].iter().map(beat).collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    (half(&form.sadr, 0), half(&form.ajuz, form.sadr.len()))
}

proptest! {
    /// A verse spelled from beats a profile allows, with its marks taken
    /// away (all, or every other letter's): the profile survives.
    #[test]
    fn a_profile_that_fits_the_vocalized_verse_survives_without_its_marks(
        meter in 0usize..22,
        circle in any::<bool>(),
        f in any::<usize>(),
        picks in prop::collection::vec(any::<usize>(), 1..24),
        every in 1usize..4,
    ) {
        let m = catalog::meters().nth(meter).unwrap();
        let p = match (circle, catalog::hashimi(m).unwrap()) {
            (false, Some(p)) => p,
            _ => catalog::circle(m).unwrap(),
        };
        let f = f % p.kernel().forms.len();
        let form = &p.kernel().forms[f];
        let scope = Scope { context: form.context, initial: true };
        let (sadr, ajuz) = sample(&p, f, &picks);
        prop_assume!(p.recognize(scope, &sadr, &ajuz).unwrap().is_some());
        let (s, a) = (spell(&sadr, &picks), spell(&ajuz, &picks[1..]));
        let profiles = [p];
        // The vocalized verse fits.
        let vocalized = watad_taqti::scan(&profiles, scope, &s, &a).unwrap();
        prop_assume!(vocalized.outcome == watad_taqti::Outcome::Certified(m));
        // Strip the marks of every `every`-th letter.
        let strip = |text: &str| {
            let mut n = 0;
            text.chars()
                .filter(|c| {
                    if !('\u{64B}'..='\u{652}').contains(c) {
                        n += 1;
                        return true;
                    }
                    n % every != 0
                })
                .collect::<String>()
        };
        let (s, a) = (strip(&s), strip(&a));
        let result = scan(&profiles, scope, &s, &a).unwrap();
        prop_assert_eq!(&result.outcome, &Outcome::Unique(m), "{} / {}", s, a);
        prop_assert!(check(&profiles, scope, &s, &a, &result));
    }
}
