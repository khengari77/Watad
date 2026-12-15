//! Catalog facts that are documented or carried in certificates, and source
//! restrictions that the profile data must respect.

use watad_checker::named::{Change, Zihaf};
use watad_daira::MeterName;
use watad_lugha::{
    catalog,
    meter::{MeterProfile, ProfileId},
};
use watad_types::FootId;

fn profiles() -> Vec<MeterProfile> {
    catalog::meters()
        .flat_map(|m| {
            [
                Some(catalog::circle(m).unwrap()),
                catalog::hashimi(m).unwrap(),
            ]
        })
        .flatten()
        .collect()
}

/// docs/API.md: circle profiles are `1000 + id` revision 1; usage profiles
/// are `2000 + id`, revision 2 for the compact profiles and 1 otherwise.
#[test]
fn built_in_profile_ids_match_the_documented_scheme() {
    let mut usage = 0;
    for meter in catalog::meters() {
        let id = meter.id() as u16;
        assert_eq!(
            catalog::circle(meter).unwrap().definition().id,
            ProfileId {
                family: 1000 + id,
                revision: 1
            },
            "{meter:?}"
        );
        if let Some(p) = catalog::hashimi(meter).unwrap() {
            usage += 1;
            let compact = matches!(
                meter,
                MeterName::Madid
                    | MeterName::Wafir
                    | MeterName::Ramal
                    | MeterName::Khafif
                    | MeterName::Mujtathth
            );
            assert_eq!(
                p.definition().id,
                ProfileId {
                    family: 2000 + id,
                    revision: if compact { 2 } else { 1 }
                },
                "{meter:?}"
            );
        }
    }
    assert_eq!(usage, 16);
}

/// «العصب والعقل لا يكونان إلا في مفاعلتن»: no built-in profile may offer
/// either zihaf on any other foot.
#[test]
fn asb_and_aql_appear_only_on_mafalatun() {
    let mut seen = 0;
    for p in profiles() {
        let d = p.definition();
        let feet = d.meter.feet();
        for (f, form) in d.forms.iter().enumerate() {
            for half in [&form.sadr, &form.ajuz] {
                for (slot, recipes) in half.iter().enumerate() {
                    for change in recipes.iter().flatten() {
                        if let Change::Zihaf(z) = change
                            && z.restricted_to_mafalatun()
                        {
                            seen += 1;
                            assert_eq!(
                                feet[slot],
                                FootId::Mafalatun,
                                "{:?} form {f} slot {slot}: {}",
                                d.meter,
                                z.name_ar()
                            );
                        }
                    }
                }
            }
        }
    }
    // The check must not pass vacuously: الوافر uses both.
    assert!(seen > 0);
    assert!(Zihaf::Asb.restricted_to_mafalatun() && Zihaf::Aql.restricted_to_mafalatun());
    let others = [
        Zihaf::Khabn,
        Zihaf::Idmar,
        Zihaf::Waqs,
        Zihaf::Tayy,
        Zihaf::Qabd,
        Zihaf::Kaf,
    ];
    assert!(others.iter().all(|z| !z.restricted_to_mafalatun()));
}

/// A non-final foot of المضارع is never سالم: every recipe in that slot
/// carries exactly one zihaf, القبض or الكف.
#[test]
fn mudari_non_final_feet_are_never_salim() {
    let p = catalog::hashimi(MeterName::Mudari).unwrap().unwrap();
    for form in &p.definition().forms {
        for half in [&form.sadr, &form.ajuz] {
            let Some((_, body)) = half.split_last() else {
                continue;
            };
            assert!(!body.is_empty());
            for recipes in body {
                assert!(!recipes.is_empty());
                for recipe in recipes {
                    // الخرم may be added on the initial foot; the zihaf stays.
                    let zihafs: Vec<_> = recipe
                        .iter()
                        .filter(|c| matches!(c, Change::Zihaf(_)))
                        .collect();
                    assert!(
                        matches!(
                            zihafs[..],
                            [Change::Zihaf(Zihaf::Qabd)] | [Change::Zihaf(Zihaf::Kaf)]
                        ),
                        "{recipe:?}"
                    );
                }
            }
        }
    }
}
