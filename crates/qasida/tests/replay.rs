//! Negative tests for the public poem replay wrapper. A certificate that was
//! not produced for this exact profile, poem and verse order must be rejected,
//! and so must certificates that are each legal alone but break a poem-level
//! condition: one darb class, the initial-only position, or a requirement.

use watad_daira::MeterName;
use watad_lugha::{
    Zihaf, catalog,
    meter::{Certificate, Definition, MeterProfile, Scope},
    program::Change,
};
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

fn verse(context: u16, sadr: &str, ajuz: &str) -> Verse {
    Verse {
        context,
        sadr: beats(sadr),
        ajuz: beats(ajuz),
    }
}

/// A certificate for one verse alone, at the given poem position.
fn verse_certificate(p: &MeterProfile, v: &Verse, initial: bool) -> Certificate {
    p.recognize(
        Scope {
            context: v.context,
            initial,
        },
        &v.sadr,
        &v.ajuz,
    )
    .unwrap()
    .expect("each verse is legal alone")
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

fn certified() -> (MeterProfile, Vec<Verse>, Vec<Certificate>) {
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
fn another_alternative_for_the_same_slot_is_rejected() {
    let (p, verses, certificates) = certified();
    // Verse 2's arud carries الكف; the sound alternative exists but does not
    // derive these beats.
    let original = certificates[1].sadr[1].choice;
    let alternatives = p.definition().forms[certificates[1].form].sadr[1].len();
    assert!(alternatives > 1, "the arud slot needs a real alternative");
    for choice in (0..alternatives).chain([usize::MAX]) {
        if choice == original {
            continue;
        }
        let mut forged = certified().2;
        forged[1].sadr[1].choice = choice;
        assert!(!check(&p, &verses, &forged), "choice {choice}");
    }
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

    // A different but legal verse: verse 1 now has verse 2's kaff'd sadr.
    let (_, mut verses, certificates) = certified();
    verses[0].sadr = verses[1].sadr.clone();
    verse_certificate(&p, &verses[0], true);
    assert!(!check(&p, &verses, &certificates));

    let (_, mut verses, certificates) = certified();
    verses[1].context = 1;
    assert!(!check(&p, &verses, &certificates));

    assert!(!check(&p, &[], &[]));
}

#[test]
fn certificates_do_not_transfer_to_another_profile() {
    let (_, verses, certificates) = certified();
    let mut checked = 0;
    for meter in catalog::meters().filter(|m| *m != MeterName::Hazaj) {
        let Some(other) = catalog::hashimi(meter).unwrap() else {
            continue;
        };
        assert!(!check(&other, &verses, &certificates), "{meter:?}");
        checked += 1;
    }
    assert_eq!(checked, 15);
}

/// The profile id alone is not the authority: a profile that keeps الهزج's id
/// but drops the كف licence must reject the kaff'd verse on its trace.
#[test]
fn the_same_profile_id_without_the_licence_rejects_the_certificate() {
    let (p, verses, certificates) = certified();
    let kaf = vec![Change::Zihaf(Zihaf::Kaf)];
    let d = p.definition();
    let mut forms = d.forms.clone();
    let mut removed = 0;
    for form in &mut forms {
        for slot in form.sadr.iter_mut().chain(form.ajuz.iter_mut()) {
            let before = slot.len();
            slot.retain(|recipe| *recipe != kaf);
            removed += before - slot.len();
        }
    }
    assert!(removed > 0, "الهزج must license الكف somewhere");
    let strict = MeterProfile::new(Definition {
        id: d.id,
        meter: d.meter,
        source: d.source,
        binding: d.binding,
        forms,
        requirements: d.requirements.clone(),
    })
    .unwrap();
    assert_eq!(strict.definition().id, d.id);
    // The sound verse alone is still accepted under the strict profile.
    let sound = &verses[..1];
    let found = recognize(std::slice::from_ref(&strict), sound).unwrap();
    assert_eq!(found.len(), 1);
    assert!(check(&strict, sound, &found[0].certificates));
    assert!(!check(&strict, &verses, &certificates));
}

/// Each verse is legal alone, but the poem binds one darb class.
#[test]
fn verses_of_different_darb_classes_are_rejected() {
    let p = profile(MeterName::Hazaj);
    // A sound darb, then a محذوف darb.
    let verses = vec![
        Verse {
            context: 0,
            sadr: beats("//0/0/0//0/0/0"),
            ajuz: beats("//0/0/0//0/0/0"),
        },
        Verse {
            context: 0,
            sadr: beats("//0/0/0//0/0/0"),
            ajuz: beats("//0/0/0//0/0"),
        },
    ];
    assert!(
        recognize(std::slice::from_ref(&p), &verses)
            .unwrap()
            .is_empty()
    );
    let c0 = verse_certificate(&p, &verses[0], true);
    let c1 = verse_certificate(&p, &verses[1], false);
    let class = |c: &Certificate| p.definition().forms[c.form].class;
    assert_ne!(class(&c0), class(&c1));
    assert!(!check(&p, &verses, &[c0, c1]));
}

/// The tasri verse is initial-only; swapping verses and certificates together
/// keeps every certificate on its own verse, so only position can reject.
#[test]
fn a_tasri_verse_and_its_certificate_cannot_move_off_the_first_line() {
    let p = profile(MeterName::Hazaj);
    let tasri = || verse(catalog::TASRI, "//0/0/0//0/0", "//0/0/0//0/0");
    let plain = || verse(0, "//0/0/0//0/0/0", "//0/0/0//0/0");
    let verses = vec![tasri(), plain()];
    let found = recognize(std::slice::from_ref(&p), &verses).unwrap();
    assert_eq!(found.len(), 1);
    let mut certificates = found.into_iter().next().unwrap().certificates;
    assert!(check(&p, &verses, &certificates));
    assert!(p.definition().forms[certificates[0].form].initial_only);
    certificates.swap(0, 1);
    assert!(!check(&p, &[plain(), tasri()], &certificates));
}

/// Each verse uses Wafir's altered shortened arud and is legal alone, but the
/// poem never shows the sound arud that the requirement group demands.
#[test]
fn a_poem_that_misses_its_requirement_group_is_rejected() {
    let p = profile(MeterName::Wafir);
    assert!(!p.definition().requirements.is_empty());
    let altered = || verse(0, "//0///0//0/0/0", "//0///0//0///0");
    let verses = vec![altered(), altered(), altered()];
    assert!(
        recognize(std::slice::from_ref(&p), &verses)
            .unwrap()
            .is_empty()
    );
    let certificates: Vec<_> = verses
        .iter()
        .enumerate()
        .map(|(i, v)| verse_certificate(&p, v, i == 0))
        .collect();
    let class = p.definition().forms[certificates[0].form].class;
    assert!(
        certificates
            .iter()
            .all(|c| p.definition().forms[c.form].class == class)
    );
    assert!(!check(&p, &verses, &certificates));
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
