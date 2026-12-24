//! Properties of the enumeration, over random text with many choice sites.

use proptest::prelude::*;
use watad_kitaba::{Choice, Reading, check, convert};
use watad_lugha::{catalog, meter::Scope};
use watad_taqti::{Policy, Readings};

/// Pieces of text. Most are a letter with a vowel, so that a ه ends many
/// words (C3) and a hemistich often ends with a vowel (C2); وَا before a
/// doubled letter gives C1. The last few make some texts errors.
const PIECES: [&str; 22] = [
    "هُ", "هِ", "هُ", "قَ", "مِ", "لُ", "بَ", "دْ", "نْ", "مٌ", "بًا", "وَا", "تَّ", "لَّ", "ا", "ال", " ", " ",
    " ", "\u{652}", "ه", "x",
];

/// The choice vectors `policy` allows at `sites`, computed here and not by
/// the crate: each enumerated site takes every option of its choice, any
/// other site only option 0.
fn product(policy: &Policy, reading: &Reading) -> Vec<Vec<u8>> {
    let mut out = vec![Vec::new()];
    for site in &reading.sites {
        let n = if policy.enumerated.contains(&site.choice) {
            site.choice.options()
        } else {
            1
        };
        let mut next = Vec::new();
        for v in &out {
            for option in 0..n {
                let mut w = v.clone();
                w.push(option);
                next.push(w);
            }
        }
        out = next;
    }
    out
}

fn text(picks: &[usize]) -> String {
    picks.iter().map(|p| PIECES[*p]).collect()
}

const POLICIES: [Policy; 3] = [
    Policy::DEFAULT,
    Policy {
        enumerated: &[Choice::Ha],
        cap: 4,
    },
    Policy {
        enumerated: &[Choice::Wasl, Choice::End],
        cap: 2,
    },
];

proptest! {
    #[test]
    fn the_readings_are_every_choice_vector_once_and_each_replays(
        picks in prop::collection::vec(0..PIECES.len(), 0..14),
        which in 0..POLICIES.len(),
    ) {
        let policy = POLICIES[which];
        let text = text(&picks);
        let default = convert(&text, &[]);
        match policy.readings(&text, policy.cap) {
            Err(error) => {
                // Errors of kitaba stay errors; this table's only refused
                // readings are refused by default too.
                prop_assert_eq!(default, Err(error));
            }
            Ok(Readings::TooMany(sites)) => {
                let default = default.unwrap();
                prop_assert!(sites > policy.cap);
                prop_assert_eq!(sites, policy.open(&default));
            }
            Ok(Readings::All(all)) => {
                let default = default.unwrap();
                prop_assert!(policy.open(&default) <= policy.cap);
                prop_assert_eq!(&all[0], &default);
                let chosen: Vec<_> = all.iter().map(Reading::choices).collect();
                prop_assert_eq!(chosen, product(&policy, &default));
                for reading in &all {
                    prop_assert!(check(&text, reading));
                    // Every reading meets the same sites as the default.
                    let at = |r: &Reading| -> Vec<_> {
                        r.sites.iter().map(|s| (s.choice, s.start, s.end)).collect()
                    };
                    prop_assert_eq!(at(reading), at(&default));
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A whole scan replays, whatever its outcome.
    #[test]
    fn a_scan_replays(
        sadr in prop::collection::vec(0..PIECES.len(), 0..10),
        ajuz in prop::collection::vec(0..PIECES.len(), 0..10),
        which in 0..POLICIES.len(),
    ) {
        // A small cap keeps each scan to at most 16 readings.
        let policy = Policy { cap: 4, ..POLICIES[which] };
        let profiles: Vec<_> = catalog::meters()
            .filter_map(|m| catalog::hashimi(m).unwrap())
            .collect();
        let scope = Scope { context: 0, initial: false };
        let (sadr, ajuz) = (text(&sadr), text(&ajuz));
        if let Ok(result) = policy.scan(&profiles, scope, &sadr, &ajuz) {
            prop_assert!(policy.check(&profiles, scope, &sadr, &ajuz, &result));
        }
    }
}
