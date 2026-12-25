//! Content identity of the built-in profiles (`spec/certificate-v1.md` §1).
//!
//! Each catalog profile's hash is pinned here. An edit to a profile changes
//! its hash, so this test fails and the edit shows in review: update the pin,
//! and the profile's revision with it.
use std::collections::BTreeSet;
use watad_checker::verse::BindingPolicy;
use watad_daira::MeterName;
use watad_lugha::{
    catalog,
    identity::{self, ContentHash},
    meter::{DarbClass, Definition, Form, MeterProfile, ProfileId},
};

/// `(meter id, circle profile hash, usage profile hash)`, in circle order.
const PINS: &[(usize, u64, Option<u64>)] = &[
    (0, 0x4e54bdc4b6e0e211, Some(0xdeacac17fc595e1d)),
    (1, 0x32fa59adedc8b17d, Some(0xf23dea3e3bd04438)),
    (2, 0x08d0f1af131d6891, None),
    (3, 0x080afab3b9d341d1, Some(0x7d7f3e7b327ce867)),
    (4, 0x279a6551da302ff1, None),
    (5, 0x3c2afa6b315f295f, Some(0x492dc5bead2b658e)),
    (6, 0x702ad73be8ecb3b7, Some(0x062d8e5103927dd0)),
    (7, 0x16752788309a7a37, None),
    (8, 0xe3b993f424f158ad, Some(0x32c74987c5b74425)),
    (9, 0xc29270714208b2cd, Some(0x35abc00abb881639)),
    (10, 0xe2621f5d3cd259ad, Some(0x66d1d79c580c4520)),
    (11, 0x9bc48f23b00cdaf9, Some(0x3d55eb54f121308f)),
    (12, 0xeba5a542d5b7bf25, None),
    (13, 0x47c748bebacfdd59, None),
    (14, 0x5e6ecafbdea3c999, Some(0x56e276d1525c9dc4)),
    (15, 0xac410c246c0a16f1, Some(0xeb91ab4481025028)),
    (16, 0x719f3a53cbed0659, Some(0x123822e33f1d4f0e)),
    (17, 0x216d89b34bf15759, Some(0x54eb7c08e9de0024)),
    (18, 0xbf73dc634c27b555, Some(0xf962500c145dc9e8)),
    (19, 0x3266e702de38adb9, None),
    (20, 0x128d445aac2f52a1, Some(0x7e1d7156992be40f)),
    (21, 0x6f7a8ae198093b21, Some(0x48995b05de7ace86)),
];

#[test]
fn every_catalog_profile_has_its_pinned_hash() {
    let found: Vec<_> = catalog::meters()
        .map(|m| {
            (
                m.id(),
                catalog::circle(m).unwrap().content_hash().0,
                catalog::hashimi(m).unwrap().map(|p| p.content_hash().0),
            )
        })
        .collect();
    assert_eq!(found, PINS);
}

#[test]
fn the_38_catalog_hashes_are_distinct() {
    let hashes: BTreeSet<u64> = PINS
        .iter()
        .flat_map(|(_, c, u)| std::iter::once(*c).chain(*u))
        .collect();
    assert_eq!(hashes.len(), 22 + 16);
}

#[test]
fn fnv1a64_matches_the_published_test_vectors() {
    assert_eq!(identity::fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(identity::fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(identity::fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn a_hash_is_written_with_its_algorithm_and_sixteen_digits() {
    assert_eq!(ContentHash(0xab).to_string(), "fnv1a64:00000000000000ab");
}

fn form() -> Form {
    Form {
        constraints: vec![],
        feet: 2,
        context: 0,
        initial_only: false,
        class: DarbClass(0),
        sadr: vec![vec![vec![]]; 2],
        ajuz: vec![vec![vec![]]; 2],
    }
}

fn hazaj(
    id: ProfileId,
    binding: BindingPolicy,
    forms: Vec<Form>,
    requirements: Vec<Vec<usize>>,
) -> MeterProfile {
    MeterProfile::new(Definition {
        id,
        meter: MeterName::Hazaj,
        source: "identity test",
        binding,
        forms,
        requirements,
    })
    .unwrap()
}

const ID: ProfileId = ProfileId {
    family: 9900,
    revision: 1,
};

#[test]
fn the_canonical_form_is_the_documented_text() {
    let mut second = form();
    second.context = 1;
    second.initial_only = true;
    second.class = DarbClass(3);
    second.ajuz = vec![];
    second.feet = 2;
    let p = hazaj(
        ID,
        BindingPolicy::Unconstrained,
        vec![form(), second],
        vec![vec![0, 1]],
    );
    assert_eq!(
        p.canonical_form(),
        "watad-profile 1\n\
         binding free\n\
         form context=0 initial-only=0 class=0\n\
         sadr 1101010 1101010\n\
         ajuz 1101010 1101010\n\
         form context=1 initial-only=1 class=3\n\
         sadr 1101010 1101010\n\
         ajuz\n\
         requirement 0 1\n"
    );
    assert_eq!(
        p.content_hash(),
        ContentHash(identity::fnv1a64(p.canonical_form().as_bytes()))
    );
}

#[test]
fn identity_follows_content_not_the_id() {
    let base = hazaj(ID, BindingPolicy::FixedDarbClass, vec![form()], vec![]);
    let renamed = hazaj(
        ProfileId {
            family: 9901,
            revision: 7,
        },
        BindingPolicy::FixedDarbClass,
        vec![form()],
        vec![],
    );
    assert_eq!(base.content_hash(), renamed.content_hash());

    let mut edits = vec![
        hazaj(ID, BindingPolicy::Unconstrained, vec![form()], vec![]),
        hazaj(
            ID,
            BindingPolicy::FixedDarbClass,
            vec![form()],
            vec![vec![0]],
        ),
        hazaj(
            ID,
            BindingPolicy::FixedDarbClass,
            vec![form(), form()],
            vec![],
        ),
    ];
    let mut f = form();
    f.context = 2;
    edits.push(hazaj(ID, BindingPolicy::FixedDarbClass, vec![f], vec![]));
    let mut f = form();
    f.initial_only = true;
    edits.push(hazaj(ID, BindingPolicy::FixedDarbClass, vec![f], vec![]));
    let mut f = form();
    f.class = DarbClass(1);
    edits.push(hazaj(ID, BindingPolicy::FixedDarbClass, vec![f], vec![]));
    let mut f = form();
    f.feet = 1;
    f.sadr.pop();
    f.ajuz.pop();
    edits.push(hazaj(ID, BindingPolicy::FixedDarbClass, vec![f], vec![]));
    let mut f = form();
    f.ajuz = vec![];
    edits.push(hazaj(ID, BindingPolicy::FixedDarbClass, vec![f], vec![]));
    for edit in &edits {
        assert_ne!(
            edit.content_hash(),
            base.content_hash(),
            "{}",
            edit.canonical_form()
        );
    }
}

#[test]
fn rules_are_part_of_the_canonical_form() {
    // المديد's usage profile has adjacency rules (spec/profiles/classical-v1.md).
    let madid = catalog::hashimi(MeterName::Madid).unwrap().unwrap();
    let text = madid.canonical_form();
    let rules = madid
        .kernel()
        .forms
        .iter()
        .map(|f| f.sadr_rules.len() + f.ajuz_rules.len())
        .sum::<usize>();
    assert!(rules > 0);
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("sadr-rule ") || l.starts_with("ajuz-rule "))
            .count(),
        rules
    );
}
