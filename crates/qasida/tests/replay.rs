//! Negative tests for the public poem replay wrapper. A certificate that was
//! not produced for this exact profile, poem and verse order must be rejected.

use watad_daira::MeterName;
use watad_lugha::{catalog, meter::MeterProfile};
use watad_qasida::{Verse, check, recognize};
use watad_types::Beat;

fn beats(text: &str) -> Vec<Beat> {
    text.chars()
        .map(|c| match c {
            '/' => Beat::Mutaharrik,
            '0' => Beat::Sakin,
            _ => unreachable!("literal beats"),
        })
        .collect()
}

fn profile(meter: MeterName) -> MeterProfile {
    catalog::hashimi(meter)
        .unwrap()
        .expect("used meter has a usage profile")
}

/// Two الهزج verses with different sadr lengths: the second arud has الكف.
fn poem() -> Vec<Verse> {
    vec![
        Verse {
            context: 0,
            sadr: beats("//0/0/0//0/0/0"),
            ajuz: beats("//0/0/0//0/0/0"),
        },
        Verse {
            context: 0,
            sadr: beats("//0/0/0//0/0/"),
            ajuz: beats("//0/0/0//0/0/0"),
        },
    ]
}

fn certified() -> (
    MeterProfile,
    Vec<Verse>,
    Vec<watad_lugha::meter::Certificate>,
) {
    let p = profile(MeterName::Hazaj);
    let verses = poem();
    let found = recognize(std::slice::from_ref(&p), &verses).unwrap();
    assert_eq!(found.len(), 1);
    let certificates = found.into_iter().next().unwrap().certificates;
    assert!(check(&p, &verses, &certificates));
    (p, verses, certificates)
}

#[test]
fn a_certificate_for_another_profile_id_is_rejected() {
    let (p, verses, mut certificates) = certified();
    certificates[0].profile.revision += 1;
    assert!(!check(&p, &verses, &certificates));

    let (_, _, mut certificates) = certified();
    certificates[1].profile.family += 1;
    assert!(!check(&p, &verses, &certificates));
}

#[test]
fn a_certificate_naming_another_form_is_rejected() {
    let (p, verses, certificates) = certified();
    let forms = p.definition().forms.len();
    assert!(forms > 1, "the test needs a profile with several forms");
    for verse in 0..certificates.len() {
        for form in (0..=forms).filter(|f| *f != certificates[verse].form) {
            let mut forged = certified().2;
            forged[verse].form = form;
            assert!(
                !check(&p, &verses, &forged),
                "verse {verse} accepted under form {form}"
            );
        }
    }
}

#[test]
fn shifted_or_out_of_range_spans_are_rejected() {
    let (p, verses, certificates) = certified();
    for verse in 0..certificates.len() {
        for half in [false, true] {
            let mut forged = certified().2;
            let steps = if half {
                &mut forged[verse].ajuz
            } else {
                &mut forged[verse].sadr
            };
            // Move the boundary between the first two feet by one beat.
            steps[0].end += 1;
            steps[1].start += 1;
            assert!(!check(&p, &verses, &forged), "verse {verse} ajuz={half}");

            let mut forged = certified().2;
            let steps = if half {
                &mut forged[verse].ajuz
            } else {
                &mut forged[verse].sadr
            };
            steps.last_mut().unwrap().end += 1;
            assert!(!check(&p, &verses, &forged), "verse {verse} ajuz={half}");

            let mut forged = certified().2;
            let steps = if half {
                &mut forged[verse].ajuz
            } else {
                &mut forged[verse].sadr
            };
            steps.pop();
            assert!(!check(&p, &verses, &forged), "verse {verse} ajuz={half}");
        }
    }
}

#[test]
fn an_unknown_alternative_is_rejected() {
    let (p, verses, mut certificates) = certified();
    certificates[1].sadr[1].choice = usize::MAX;
    assert!(!check(&p, &verses, &certificates));
}

#[test]
fn dropped_extra_or_swapped_verse_certificates_are_rejected() {
    let (p, verses, _) = certified();

    let mut dropped = certified().2;
    dropped.pop();
    assert!(!check(&p, &verses, &dropped));

    let mut extra = certified().2;
    extra.push(certified().2.remove(0));
    assert!(!check(&p, &verses, &extra));

    let mut swapped = certified().2;
    swapped.swap(0, 1);
    assert!(!check(&p, &verses, &swapped));

    assert!(!check(&p, &verses, &[]));
}

#[test]
fn certificates_do_not_transfer_to_other_input() {
    let (p, mut verses, certificates) = certified();
    verses.swap(0, 1);
    assert!(!check(&p, &verses, &certificates));

    let (_, mut verses, certificates) = certified();
    verses[0].sadr[1] = Beat::Sakin;
    assert!(!check(&p, &verses, &certificates));

    let (_, mut verses, certificates) = certified();
    verses[1].context = 1;
    assert!(!check(&p, &verses, &certificates));

    assert!(!check(&p, &[], &[]));
}

#[test]
fn certificates_do_not_transfer_to_another_profile() {
    let (_, verses, certificates) = certified();
    for meter in catalog::meters().filter(|m| *m != MeterName::Hazaj) {
        let Some(other) = catalog::hashimi(meter).unwrap() else {
            continue;
        };
        assert!(!check(&other, &verses, &certificates), "{meter:?}");
    }
}

#[test]
fn recognition_reports_only_fitting_profiles_and_rejects_an_empty_poem() {
    let profiles: Vec<_> = catalog::meters()
        .filter_map(|m| catalog::hashimi(m).unwrap())
        .collect();
    let found = recognize(&profiles, &poem()).unwrap();
    assert_eq!(found.len(), 1);
    let matched = &profiles[found[0].profile];
    assert_eq!(matched.definition().meter, MeterName::Hazaj);
    assert_eq!(found[0].certificates.len(), 2);
    assert!(check(matched, &poem(), &found[0].certificates));

    for profiles in [&profiles[..], &[]] {
        assert_eq!(
            recognize(profiles, &[]).err(),
            Some(watad_lugha::meter::Error::EmptyPoem)
        );
    }
}
