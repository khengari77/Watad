//! Generated invariants, with shrinkable persisted seeds, and exhaustive
//! ownership checks over every foot.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use watad_lugha::{CompoundZihaf, Zihaf};
use watad_tahwil::{apply_compound_checked, apply_zihaf_checked};
use watad_types::{Beat, Foot, FootId};

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/properties.proptest-regressions")
        ))),
        .. ProptestConfig::default()
    })]

    #[test]
    fn beat_projection_preserves_actual_workspace_values(
        letters in prop::collection::vec(any::<bool>(), 0..257),
    ) {
        use watad_checker::adapter;
        let beats: Vec<_> = letters.iter().map(|moving| if *moving { Beat::Mutaharrik } else { Beat::Sakin }).collect();
        let codes = adapter::encode_beats(&beats);
        prop_assert_eq!(codes.len(), beats.len());
        for (&beat, &code) in beats.iter().zip(&codes) {
            prop_assert_eq!(code, if beat.symbol() == '/' { 1 } else { 0 });
        }
        let mut changed = beats.clone();
        if let Some(first) = changed.first_mut() {
            *first = if *first == Beat::Sakin { Beat::Mutaharrik } else { Beat::Sakin };
        } else {
            changed.push(Beat::Sakin);
        }
        prop_assert_ne!(&codes, &adapter::encode_beats(&changed));
    }

    #[test]
    fn letter_origins_reconstruct_original_indices(id in 0usize..11, input in any::<usize>()) {
        let foot = Foot::of(FootId::from_id(id));
        let total: usize = foot.units().iter().map(|u| u.beat_count()).sum();
        let index = input % total;
        let origin = foot.unit_at_letter(index).unwrap();
        let prefix: usize = foot.units()[..origin.unit_index].iter().map(|u| u.beat_count()).sum();
        prop_assert_eq!(prefix + origin.offset, index);
        prop_assert_eq!(origin.unit, foot.units()[origin.unit_index]);
        prop_assert!(origin.offset < origin.unit.beat_count());
        prop_assert!(foot.unit_at_letter(total.saturating_add(input)).is_none());
    }
}

/// Every checked zihaf that succeeds targets the second letter of a سبب, for
/// simple and compound zihaf alike. This is a kernel-free statement of the
/// branch logic in `apply_zihaf_checked`; `morphology.rs` compares the same
/// operations against the Verus kernel, which is the stronger check.
#[test]
fn checked_zihaf_successes_strike_only_the_second_letter_of_a_sabab() {
    let mut successes = 0;
    for id in 0..11 {
        let foot = Foot::of(FootId::from_id(id));
        let mut targets: Vec<Vec<Zihaf>> = Vec::new();
        for z in Zihaf::ALL {
            if apply_zihaf_checked(foot, z).is_ok() {
                targets.push(vec![z]);
            }
        }
        for c in CompoundZihaf::ALL {
            if apply_compound_checked(foot, c).is_ok() {
                targets.push(c.components().to_vec());
            }
        }
        for zihafs in targets {
            successes += 1;
            for z in zihafs {
                let at = z.position().one_based() as usize - 1;
                let origin = foot.unit_at_letter(at).unwrap();
                assert!(origin.unit.is_sabab(), "{id} {z:?}");
                assert_eq!(origin.offset, 1, "{id} {z:?}");
            }
        }
    }
    // Pinned: a change in ownership data shows up as a different count.
    assert_eq!(successes, 27);
}
