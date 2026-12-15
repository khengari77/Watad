//! Catalog facts that are documented or carried in certificates, and source
//! restrictions that the profile data must respect.

use std::collections::HashSet;

use watad_checker::catalog::lower_slots;
use watad_checker::named::{Change, Illa, Zihaf};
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

/// Certificates name a profile by id, so no two built-in profiles may share
/// one, and the circle and usage families must not overlap.
#[test]
fn built_in_profile_ids_are_distinct() {
    let all = profiles();
    assert_eq!(all.len(), 38);
    let ids: HashSet<_> = all
        .iter()
        .map(|p| (p.definition().id.family, p.definition().id.revision))
        .collect();
    assert_eq!(ids.len(), all.len());
    let circle: HashSet<_> = catalog::meters()
        .map(|m| catalog::circle(m).unwrap().definition().id.family)
        .collect();
    let usage: HashSet<_> = catalog::meters()
        .filter_map(|m| catalog::hashimi(m).unwrap())
        .map(|p| p.definition().id.family)
        .collect();
    assert!(circle.is_disjoint(&usage));
}

/// «العصب والعقل لا يكونان إلا في مفاعلتن». The verified normaliser enforces
/// this for every profile, built-in or not: a recipe with either zihaf lowers
/// only on مفاعلتن. Loosening that gate fails here.
#[test]
fn asb_and_aql_lower_only_on_mafalatun() {
    assert!(FootId::ALL.iter().enumerate().all(|(i, f)| f.id() == i));
    let mut restricted = 0;
    for z in Zihaf::ALL {
        if !z.restricted_to_mafalatun() {
            continue;
        }
        restricted += 1;
        for foot in FootId::ALL {
            let ok = lower_slots(&[foot], &[vec![vec![Change::Zihaf(z)]]]).is_ok();
            assert_eq!(ok, foot == FootId::Mafalatun, "{foot:?} {}", z.name_ar());
        }
    }
    assert_eq!(restricted, 2, "exactly العصب and العقل are restricted");
    assert!(Zihaf::Asb.restricted_to_mafalatun() && Zihaf::Aql.restricted_to_mafalatun());
}

/// spec/profiles/classical-v1.md: in المضارع the first مفاعيلن must carry
/// القبض or الكف. Each recipe for that slot has exactly one of the two
/// zihafs; the only other change allowed is الخرم. This pins the recipe data;
/// `source_examples.rs` pins the same rule on recognised verses.
#[test]
fn mudari_first_mafailun_carries_qabd_or_kaf() {
    let p = catalog::hashimi(MeterName::Mudari).unwrap().unwrap();
    let feet = p.definition().meter.feet();
    let mut checked = 0;
    for form in &p.definition().forms {
        assert_eq!(form.feet, 2);
        for half in [&form.sadr, &form.ajuz] {
            let Some((_, body)) = half.split_last() else {
                continue;
            };
            for (slot, recipes) in body.iter().enumerate() {
                assert_eq!(feet[slot], FootId::Mafailun);
                assert!(!recipes.is_empty());
                for recipe in recipes {
                    checked += 1;
                    let (zihafs, rest): (Vec<_>, Vec<_>) =
                        recipe.iter().partition(|c| matches!(c, Change::Zihaf(_)));
                    assert!(
                        matches!(
                            zihafs[..],
                            [Change::Zihaf(Zihaf::Qabd)] | [Change::Zihaf(Zihaf::Kaf)]
                        ),
                        "{recipe:?}"
                    );
                    assert!(
                        matches!(rest[..], [] | [Change::Illa(Illa::Kharm)]),
                        "{recipe:?}"
                    );
                }
            }
        }
    }
    assert!(checked > 0);
}
