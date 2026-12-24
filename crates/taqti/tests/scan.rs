//! Each outcome of a scan, the cap, errors, and the replay of a scan.

use watad_daira::MeterName;
use watad_kitaba::{Choice, Error as KitabaError, Fault, Rule};
use watad_lugha::{
    catalog,
    meter::{MeterProfile, Scope},
};
use watad_taqti::{CAP, Error, Half, Outcome, Policy, Readings, check, classify, scan};

const SADR: &str = "قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ";
const AJUZ: &str = "بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ";
/// مفتاح الرجز: its beats fit الكامل المضمر as well as الرجز.
const RAJAZ: [&str; 2] = ["فِي أَبْحُرِ الْأَرْجَازِ بَحْرٌ يَسْهُلُ", "مُسْتَفْعِلُنْ مُسْتَفْعِلُنْ مُسْتَفْعِلُ"];
const SCOPE: Scope = Scope {
    context: 0,
    initial: false,
};

fn profiles() -> Vec<MeterProfile> {
    catalog::meters()
        .filter_map(|m| catalog::hashimi(m).unwrap())
        .collect()
}

fn beats(text: &str) -> Vec<watad_types::Beat> {
    watad_matcher::parse(text).unwrap()
}

/// A hemistich of `n` choice sites: n - 1 of C3 and the C2 at its end.
fn sites(n: usize) -> String {
    vec!["لَهُ"; n].join(" ")
}

#[test]
fn the_first_verse_of_the_muallaqa_certifies_tawil() {
    let p = profiles();
    let result = scan(&p, SCOPE, SADR, AJUZ).unwrap();
    assert_eq!(result.outcome, Outcome::Certified(MeterName::Tawil));
    // One C2 site in each half: four readings, and only the default fits.
    let chosen: Vec<_> = result
        .candidates
        .iter()
        .map(|c| (c.sadr.choices(), c.ajuz.choices()))
        .collect();
    let vectors = [
        (vec![0], vec![0]),
        (vec![0], vec![1]),
        (vec![1], vec![0]),
        (vec![1], vec![1]),
    ];
    assert_eq!(chosen, vectors);
    let first = &result.candidates[0];
    assert_eq!(first.sadr.beats(), beats("//0/0 //0/0/0 //0/0 //0//0"));
    assert_eq!(first.ajuz.beats(), beats("//0/0 //0/0/0 //0/ //0//0"));
    assert_eq!(first.meters(&p), [MeterName::Tawil]);
    for c in &result.candidates[1..] {
        assert!(c.matches.is_empty());
    }
    assert!(check(&p, SCOPE, SADR, AJUZ, &result));
}

#[test]
fn several_meters_are_ambiguous_and_listed_in_profile_order() {
    let p = profiles();
    let result = scan(&p, SCOPE, RAJAZ[0], RAJAZ[1]).unwrap();
    let both = vec![MeterName::Kamil, MeterName::Rajaz];
    assert_eq!(result.outcome, Outcome::Ambiguous(both.clone()));
    assert_eq!(result.candidates[0].meters(&p), both);
    assert!(check(&p, SCOPE, RAJAZ[0], RAJAZ[1], &result));
}

#[test]
fn a_verse_no_reading_fits_is_none() {
    let p = profiles();
    let result = scan(&p, SCOPE, "قَالَ", "قَالَ").unwrap();
    assert_eq!(result.outcome, Outcome::None);
    assert_eq!(result.candidates.len(), 4);
    assert!(result.candidates.iter().all(|c| c.matches.is_empty()));
    assert!(check(&p, SCOPE, "قَالَ", "قَالَ", &result));
}

#[test]
fn a_meter_fitted_by_two_profiles_is_still_certified() {
    let tawil = || catalog::hashimi(catalog::meters().next().unwrap());
    let p = [tawil().unwrap().unwrap(), tawil().unwrap().unwrap()];
    let result = scan(&p, SCOPE, SADR, AJUZ).unwrap();
    assert_eq!(result.outcome, Outcome::Certified(MeterName::Tawil));
    let first = &result.candidates[0];
    assert_eq!(first.matches.len(), 2);
    assert_eq!(first.meters(&p), [MeterName::Tawil]);
    assert!(Policy::DEFAULT.check(&p, SCOPE, SADR, AJUZ, &result));
    // A certificate on no profile replays nothing, though the other
    // profile keeps the outcome.
    let mut forged = result;
    forged.candidates[0].matches[1].profile = p.len();
    assert_eq!(classify(&p, &forged.candidates), forged.outcome);
    assert!(!Policy::DEFAULT.check(&p, SCOPE, SADR, AJUZ, &forged));
}

#[test]
fn past_the_cap_nothing_is_scanned() {
    let p = profiles();
    // A حشو of لَهُ: the صدر alone passes the cap.
    let over = sites(CAP + 1);
    let result = scan(&p, SCOPE, &over, "قَالَ").unwrap();
    assert_eq!(result.outcome, Outcome::TooMany { sites: CAP + 2 });
    assert!(result.candidates.is_empty());
    assert!(check(&p, SCOPE, &over, "قَالَ", &result));
    // Neither half alone, but both together.
    let (sadr, ajuz) = (sites(CAP / 2), sites(CAP / 2 + 1));
    let result = scan(&p, SCOPE, &sadr, &ajuz).unwrap();
    assert_eq!(result.outcome, Outcome::TooMany { sites: CAP + 1 });
    assert!(check(&p, SCOPE, &sadr, &ajuz, &result));
    let result = scan(&p, SCOPE, &ajuz, &sadr).unwrap();
    assert_eq!(result.outcome, Outcome::TooMany { sites: CAP + 1 });
    // Under the cap, whatever the split: the عجز's budget is what the صدر
    // leaves.
    let (sadr, ajuz) = (sites(3), sites(5));
    let result = scan(&p, SCOPE, &sadr, &ajuz).unwrap();
    assert_eq!(result.outcome, Outcome::None);
    assert_eq!(result.candidates.len(), 1 << 8);
}

#[test]
fn a_small_cap_is_reached_exactly() {
    let p = profiles();
    let policy = Policy {
        enumerated: &Choice::ALL,
        cap: 3,
    };
    let (two, one) = (sites(2), sites(1));
    let result = policy.scan(&p, SCOPE, &two, &one).unwrap();
    assert_eq!(result.outcome, Outcome::None);
    assert_eq!(result.candidates.len(), 8);
    assert!(policy.check(&p, SCOPE, &two, &one, &result));
    let result = policy.scan(&p, SCOPE, &two, &two).unwrap();
    assert_eq!(result.outcome, Outcome::TooMany { sites: 4 });
    assert!(policy.check(&p, SCOPE, &two, &two, &result));
    // The default policy's cap: a hemistich at it is read whole.
    let Readings::All(all) = Policy::DEFAULT.readings(&sites(CAP), CAP).unwrap() else {
        panic!("too many");
    };
    assert_eq!(all.len(), 1 << CAP);
    assert_eq!(
        Policy::DEFAULT.readings(&sites(CAP), CAP - 1),
        Ok(Readings::TooMany(CAP))
    );
}

#[test]
fn a_choice_left_out_takes_its_default() {
    let p = profiles();
    let ha = Policy {
        enumerated: &[Choice::Ha],
        cap: 1,
    };
    // Each half has a C2 site and the صدر a C3 site; only C3 branches.
    let result = ha.scan(&p, SCOPE, "لَهُ لَهُ", "قَالَ").unwrap();
    let chosen: Vec<_> = result
        .candidates
        .iter()
        .map(|c| (c.sadr.choices(), c.ajuz.choices()))
        .collect();
    assert_eq!(chosen, [(vec![0, 0], vec![0]), (vec![1, 0], vec![0])]);
    assert!(ha.check(&p, SCOPE, "لَهُ لَهُ", "قَالَ", &result));
    // Under the default policy the same scan does not replay: it lacks the
    // C2 readings.
    assert!(!check(&p, SCOPE, "لَهُ لَهُ", "قَالَ", &result));
    let reading = watad_kitaba::convert("لَهُ لَهُ", &[]).unwrap();
    assert_eq!((ha.open(&reading), Policy::DEFAULT.open(&reading)), (1, 2));
    assert_eq!(ha.options(&reading.sites[1]), 1);
    assert_eq!(Policy::DEFAULT.options(&reading.sites[1]), 2);
}

#[test]
fn the_vectors_are_the_product_of_the_options() {
    let reading = watad_kitaba::convert("لَهُ لَهُ", &[]).unwrap();
    let all = Policy::DEFAULT.vectors(&reading.sites);
    assert_eq!(all, [[0, 0], [0, 1], [1, 0], [1, 1]]);
    let ha = Policy {
        enumerated: &[Choice::Ha],
        cap: CAP,
    };
    assert_eq!(ha.vectors(&reading.sites), [[0, 0], [1, 0]]);
    assert_eq!(Policy::DEFAULT.vectors(&[]), [Vec::<u8>::new()]);
}

#[test]
fn an_empty_ajuz_is_a_single_line() {
    let p = profiles();
    let result = scan(&p, SCOPE, "قَالَ", "").unwrap();
    assert_eq!(result.candidates.len(), 2);
    assert!(result.candidates.iter().all(|c| c.ajuz.beats().is_empty()));
    assert!(check(&p, SCOPE, "قَالَ", "", &result));
}

#[test]
fn a_refused_hemistich_is_an_error_not_an_outcome() {
    let p = profiles();
    let refused = |half, start, end| {
        Err(Error::Text {
            half,
            error: KitabaError {
                fault: Fault::Unsupported,
                start,
                end,
            },
        })
    };
    let word = "لَكُنْ".len();
    let result = scan(&p, SCOPE, "لَكُنْ", "قَالَ").map(|s| s.outcome);
    assert_eq!(result, refused(Half::Sadr, 0, word));
    let result = scan(&p, SCOPE, "قَالَ", "لَكُنْ").map(|s| s.outcome);
    assert_eq!(result, refused(Half::Ajuz, 0, word));
    // The صدر's error comes first, and an error comes before the cap.
    let result = scan(&p, SCOPE, "لَكُنْ", "لَكُنْ").map(|s| s.outcome);
    assert_eq!(result, refused(Half::Sadr, 0, word));
    let result = scan(&p, SCOPE, &sites(CAP + 1), "لَكُنْ").map(|s| s.outcome);
    assert_eq!(result, refused(Half::Ajuz, 0, word));
    assert_eq!(Half::Sadr.name_ar(), "صدر");
    assert_eq!(Half::Ajuz.name_ar(), "عجز");
}

#[test]
fn a_refused_default_reading_is_the_error() {
    // A reading refused only under another choice cannot be built in this
    // revision (the properties check every reading meets the default's
    // sites); this is the reverse case.
    // بِهِ before a word that opens with a ساكن letter: kitaba refuses the
    // default reading, whose صلة puts two ساكن letters together. The
    // short reading alone would pass.
    let text = "بِهِ مْ قَالَ";
    assert!(watad_kitaba::convert(text, &[1]).is_ok());
    let error = watad_kitaba::convert(text, &[]).unwrap_err();
    assert_eq!(Policy::DEFAULT.readings(text, CAP), Err(error));
}

#[test]
fn a_changed_scan_does_not_replay() {
    let p = profiles();
    let fresh = || scan(&p, SCOPE, SADR, AJUZ).unwrap();
    let replays = |s: &watad_taqti::Scan| check(&p, SCOPE, SADR, AJUZ, s);
    assert!(replays(&fresh()));
    // A reading of either half that kitaba does not give.
    let mut s = fresh();
    s.candidates[0].sadr.steps[0].rule = Rule::Implied;
    assert!(!replays(&s));
    let mut s = fresh();
    s.candidates[0].ajuz.steps[0].rule = Rule::Implied;
    assert!(!replays(&s));
    // A reading left out, or an extra one.
    let mut s = fresh();
    s.candidates.pop();
    assert!(!replays(&s));
    let mut s = fresh();
    s.candidates.clear();
    assert!(!replays(&s));
    let mut s = fresh();
    let extra = fresh().candidates.remove(3);
    s.candidates.push(extra);
    assert!(!replays(&s));
    // Readings out of order.
    let mut s = fresh();
    s.candidates.swap(1, 2);
    assert!(!replays(&s));
    // A certificate on the wrong profile, or on none.
    let mut s = fresh();
    s.candidates[0].matches[0].profile = 1;
    assert!(!replays(&s));
    let mut s = fresh();
    s.candidates[0].matches[0].profile = p.len();
    assert!(!replays(&s));
    // A match taken away leaves a none the outcome must say.
    let mut s = fresh();
    s.candidates[0].matches.clear();
    assert!(!replays(&s));
    s.outcome = Outcome::None;
    assert!(replays(&s));
    // A wrong outcome.
    let mut s = fresh();
    s.outcome = Outcome::Certified(MeterName::Basit);
    assert!(!replays(&s));
    // Too many is claimed only for a verse past the cap: this one has two
    // sites, so no count replays, above the cap or not.
    let mut s = fresh();
    s.outcome = Outcome::TooMany { sites: CAP + 1 };
    assert!(!replays(&s));
    s.candidates.clear();
    assert!(!replays(&s));
    s.outcome = Outcome::TooMany { sites: CAP };
    assert!(!replays(&s));
    s.outcome = Outcome::TooMany { sites: 2 };
    assert!(!replays(&s));
}

#[test]
fn a_too_many_count_is_counted_again() {
    let p = profiles();
    let too_many = |sites| watad_taqti::Scan {
        outcome: Outcome::TooMany { sites },
        candidates: Vec::new(),
    };
    // A verse with no site, and one with two.
    assert!(!check(&p, SCOPE, "حَقٌّ", "حَقٌّ", &too_many(999)));
    assert!(!check(&p, SCOPE, "قَالَ", "قَالَ", &too_many(999)));
    // Past the cap, only the verse's own count replays.
    let over = sites(CAP + 1);
    assert!(check(&p, SCOPE, &over, "قَالَ", &too_many(CAP + 2)));
    assert!(!check(&p, SCOPE, &over, "قَالَ", &too_many(CAP + 1)));
    assert!(!check(&p, SCOPE, &over, "قَالَ", &too_many(40)));
    // Text kitaba refuses replays no claim.
    assert!(!check(&p, SCOPE, "لَكُنْ", "x", &too_many(999)));
    assert!(!check(&p, SCOPE, &over, "لَكُنْ", &too_many(CAP + 1)));
    assert!(!check(&p, SCOPE, "لَكُنْ", &over, &too_many(CAP + 1)));
    // A whole scan does not replay under a cap the verse passes.
    let small = Policy {
        enumerated: &Choice::ALL,
        cap: 1,
    };
    let whole = scan(&p, SCOPE, "قَالَ", "قَالَ").unwrap();
    assert!(check(&p, SCOPE, "قَالَ", "قَالَ", &whole));
    assert!(!small.check(&p, SCOPE, "قَالَ", "قَالَ", &whole));
    assert!(small.check(&p, SCOPE, "قَالَ", "قَالَ", &too_many(2)));
    // The right count with readings attached replays nothing: here the
    // whole scan relabelled, and past the default cap another verse's.
    let mut forged = whole;
    forged.outcome = Outcome::TooMany { sites: 2 };
    assert!(!small.check(&p, SCOPE, "قَالَ", "قَالَ", &forged));
    forged.outcome = Outcome::TooMany { sites: CAP + 2 };
    assert!(!check(&p, SCOPE, &over, "قَالَ", &forged));
}

#[test]
fn a_certificate_is_replayed_against_its_profile() {
    let p = profiles();
    let fresh = || scan(&p, SCOPE, RAJAZ[0], RAJAZ[1]).unwrap();
    let replays = |s: &watad_taqti::Scan| check(&p, SCOPE, RAJAZ[0], RAJAZ[1], s);
    assert!(replays(&fresh()));
    // الكامل's certificate under الرجز's profile and the reverse: the
    // profiles and so the outcome are unchanged, only the certificates.
    let mut s = fresh();
    let (kamil, rajaz) = s.candidates[0].matches.split_at_mut(1);
    std::mem::swap(&mut kamil[0].certificate, &mut rajaz[0].certificate);
    assert_eq!(classify(&p, &s.candidates), s.outcome);
    assert!(!replays(&s));
}

#[test]
fn classify_names_each_meter_once_in_profile_order() {
    let p = profiles();
    assert_eq!(classify(&p, &[]), Outcome::None);
    let mut s = scan(&p, SCOPE, RAJAZ[0], RAJAZ[1]).unwrap();
    // Reversing the matches does not change the order of the meters.
    s.candidates[0].matches.reverse();
    let both = Outcome::Ambiguous(vec![MeterName::Kamil, MeterName::Rajaz]);
    assert_eq!(classify(&p, &s.candidates), both);
    s.candidates[0].matches.truncate(1);
    assert_eq!(
        classify(&p, &s.candidates),
        Outcome::Certified(MeterName::Rajaz)
    );
}
