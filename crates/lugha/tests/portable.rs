//! Portable certificates (`spec/certificate-v1.md` §2): round trip, the one
//! canonical form, totality of decoding, and replay of tampered records.
use proptest::prelude::*;
use watad_daira::MeterName;
use watad_lugha::{
    catalog,
    identity::ContentHash,
    meter::{MeterProfile, ProfileId, Scope},
    portable::{self, DecodeError, Portable, Rejection},
};
use watad_types::Beat;

fn beats(codes: impl IntoIterator<Item = u8>) -> Vec<Beat> {
    codes
        .into_iter()
        .map(|b| {
            if b == 1 {
                Beat::Mutaharrik
            } else {
                Beat::Sakin
            }
        })
        .collect()
}

/// The beats of form `f` taking alternative `picks[i] % len` at slot `i`.
fn sample(p: &MeterProfile, f: usize, picks: &[usize]) -> (Vec<Beat>, Vec<Beat>) {
    let form = &p.kernel().forms[f];
    let half = |slots: &[watad_checker::language::Slot], offset: usize| {
        beats(slots.iter().enumerate().flat_map(|(i, slot)| {
            let k = picks.get(offset + i).copied().unwrap_or(0) % slot.words.len();
            slot.words[k].clone()
        }))
    };
    (half(&form.sadr, 0), half(&form.ajuz, form.sadr.len()))
}

/// The record of the first certificate `p` finds for its form `f`'s first
/// alternatives, under the form's own context.
fn record(p: &MeterProfile, f: usize) -> Portable {
    let form = &p.kernel().forms[f];
    let scope = Scope {
        context: form.context,
        initial: form.initial_only,
    };
    let (sadr, ajuz) = sample(p, f, &[]);
    let c = p.recognize(scope, &sadr, &ajuz).unwrap().unwrap();
    Portable::new(p, scope, &sadr, &ajuz, &c).unwrap()
}

fn tawil() -> MeterProfile {
    catalog::hashimi(MeterName::Tawil).unwrap().unwrap()
}

/// The issue #1 verse, الطويل branch 1 (`docs/CLI.md`).
const TAWIL: &str = "watad-certificate 1\n\
profile 2000:1\n\
hash fnv1a64:deacac17fc595e1d\n\
context 0\n\
initial 0\n\
form 1\n\
sadr //0/0//0/0/0//0/0//0//0\n\
ajuz //0/0//0/0/0//0///0//0\n\
sadr-steps 0:0-5 0:5-12 0:12-17 0:17-23\n\
ajuz-steps 0:0-5 0:5-12 1:12-16 0:16-22\n";

fn tawil_record() -> Portable {
    let p = tawil();
    let sadr = parse("//0/0//0/0/0//0/0//0//0");
    let ajuz = parse("//0/0//0/0/0//0///0//0");
    let scope = Scope {
        context: 0,
        initial: false,
    };
    let c = p.recognize(scope, &sadr, &ajuz).unwrap().unwrap();
    Portable::new(&p, scope, &sadr, &ajuz, &c).unwrap()
}

fn parse(s: &str) -> Vec<Beat> {
    beats(s.bytes().map(|b| u8::from(b == b'/')))
}

#[test]
fn the_tawil_verse_encodes_to_the_documented_text() {
    let r = tawil_record();
    assert_eq!(r.encode(), TAWIL);
    assert_eq!(portable::decode(TAWIL.as_bytes()), Ok(vec![r.clone()]));
    assert_eq!(r.verify(&tawil()), Ok(()));
    let p = r.verify_builtin().unwrap();
    assert_eq!(p.definition().id, r.profile);
}

#[test]
fn a_record_keeps_the_certificate_it_was_made_from() {
    let r = tawil_record();
    let c = r.certificate();
    assert_eq!(c.profile, r.profile);
    assert_eq!(c.context, r.scope.context);
    assert_eq!(c.form, 1);
    assert_eq!(c.sadr, r.sadr_steps);
    assert_eq!(c.ajuz, r.ajuz_steps);
    assert!(tawil().check(r.scope, &r.sadr, &r.ajuz, &c));
}

#[test]
fn a_certificate_that_does_not_replay_gets_no_record() {
    let r = tawil_record();
    let mut c = r.certificate();
    c.form = 0;
    assert!(Portable::new(&tawil(), r.scope, &r.sadr, &r.ajuz, &c).is_none());
}

#[test]
fn every_form_of_every_catalog_profile_round_trips_and_verifies() {
    for m in catalog::meters() {
        let mut profiles = vec![catalog::circle(m).unwrap()];
        profiles.extend(catalog::hashimi(m).unwrap());
        for p in &profiles {
            for f in 0..p.kernel().forms.len() {
                let r = record(p, f);
                assert_eq!(r.profile, p.definition().id);
                assert_eq!(r.hash, p.content_hash());
                let text = r.encode();
                assert_eq!(portable::decode(text.as_bytes()), Ok(vec![r.clone()]));
                assert_eq!(r.verify(p), Ok(()));
                assert!(r.verify_builtin().is_ok(), "{text}");
            }
        }
    }
}

#[test]
fn a_file_holds_records_one_after_another() {
    let p = catalog::hashimi(MeterName::Hazaj).unwrap().unwrap();
    let records = vec![tawil_record(), record(&p, 0)];
    let text = portable::encode(&records);
    assert_eq!(text, format!("{TAWIL}{}", records[1].encode()));
    assert_eq!(portable::decode(text.as_bytes()), Ok(records));
}

fn tampered(from: &str, to: &str) -> Vec<Portable> {
    assert!(TAWIL.contains(from), "{from}");
    portable::decode(TAWIL.replacen(from, to, 1).as_bytes()).unwrap()
}

#[test]
fn tampered_beats_do_not_replay() {
    for (from, to) in [
        ("sadr //", "sadr /0"),
        (
            "ajuz //0/0//0/0/0//0///0//0\n",
            "ajuz //0/0//0/0/0//0///0//\n",
        ),
        ("sadr //0/0//0/0/0//0/0//0//0\n", "sadr\n"),
    ] {
        let r = tampered(from, to);
        assert_eq!(r[0].verify(&tawil()), Err(Rejection::Replay), "{to}");
    }
}

#[test]
fn a_tampered_certificate_does_not_replay() {
    for (from, to) in [
        ("form 1", "form 0"),
        ("form 1", "form 99"),
        ("context 0", "context 1"),
        ("0:17-23", "0:17-22"),
        ("1:12-16", "0:12-16"),
        ("1:12-16", "9:12-16"),
        ("ajuz-steps 0:0-5 0:5-12 1:12-16 0:16-22\n", "ajuz-steps\n"),
        (" 0:16-22\n", "\n"),
    ] {
        let r = tampered(from, to);
        assert_eq!(r[0].verify(&tawil()), Err(Rejection::Replay), "{to}");
    }
}

#[test]
fn an_initial_only_branch_needs_the_initial_flag() {
    // الطويل has no initial-only branch; البسيط's تصريع branches are.
    let p = catalog::hashimi(MeterName::Basit).unwrap().unwrap();
    let f = (0..p.kernel().forms.len())
        .find(|f| p.kernel().forms[*f].initial_only)
        .unwrap();
    let r = record(&p, f);
    assert!(r.scope.initial);
    assert_eq!(r.verify(&p), Ok(()));
    let mut r = r;
    r.scope.initial = false;
    let text = r.encode();
    let r = portable::decode(text.as_bytes()).unwrap().remove(0);
    assert_eq!(r.verify(&p), Err(Rejection::Replay));
}

#[test]
fn a_record_names_both_the_id_and_the_content_hash() {
    let p = tawil();
    let r = tampered("2000:1", "2000:2");
    assert_eq!(
        r[0].verify(&p),
        Err(Rejection::Profile {
            expected: ProfileId {
                family: 2000,
                revision: 1
            },
            found: ProfileId {
                family: 2000,
                revision: 2
            },
        })
    );
    let r = tampered("fc595e1d", "fc595e1e");
    assert_eq!(
        r[0].verify(&p),
        Err(Rejection::Hash {
            expected: ContentHash(0xdeac_ac17_fc59_5e1d),
            found: ContentHash(0xdeac_ac17_fc59_5e1e),
        })
    );
    // Checked against another profile, the id is the first thing to differ.
    let basit = catalog::hashimi(MeterName::Basit).unwrap().unwrap();
    assert!(matches!(
        tawil_record().verify(&basit),
        Err(Rejection::Profile { .. })
    ));
}

#[test]
fn a_profile_this_build_lacks_is_unknown() {
    for family in [0, 999, 1022, 2002, 2099, 3000] {
        let r = tampered("2000:1", &format!("{family}:1"));
        assert_eq!(
            r[0].verify_builtin().err(),
            Some(Rejection::Unknown { family })
        );
    }
}

#[test]
fn by_family_finds_circle_and_usage_profiles() {
    for m in catalog::meters() {
        let id = m.id() as u16;
        let c = catalog::by_family(1000 + id).unwrap().unwrap();
        assert_eq!(
            c.definition().id,
            catalog::circle(m).unwrap().definition().id
        );
        let u = catalog::by_family(2000 + id)
            .unwrap()
            .map(|p| p.definition().id);
        let expected = catalog::hashimi(m).unwrap().map(|p| p.definition().id);
        assert_eq!(u, expected);
    }
    assert!(catalog::by_family(1022).unwrap().is_none());
    assert!(catalog::by_family(3000).unwrap().is_none());
}

fn decode_error(text: &[u8]) -> DecodeError {
    portable::decode(text).unwrap_err()
}

#[test]
fn a_later_format_version_is_refused() {
    for v in ["2", "10", "01"] {
        let text = TAWIL.replacen("watad-certificate 1", &format!("watad-certificate {v}"), 1);
        assert_eq!(
            decode_error(text.as_bytes()),
            DecodeError::Version {
                line: 1,
                version: v.into()
            }
        );
    }
    let second = format!(
        "{TAWIL}{}",
        TAWIL.replacen("certificate 1", "certificate 2", 1)
    );
    assert!(matches!(
        decode_error(second.as_bytes()),
        DecodeError::Version { line: 11, .. }
    ));
}

#[test]
fn only_the_canonical_form_decodes() {
    assert_eq!(decode_error(b""), DecodeError::Empty);
    assert_eq!(
        decode_error(TAWIL.trim_end().as_bytes()),
        DecodeError::Unterminated
    );
    for (from, to, line) in [
        ("watad-certificate 1", "watad-certificate", 1),
        ("watad-certificate 1", "watad-certificate x", 1),
        ("watad-certificate 1", "Watad-certificate 1", 1),
        ("profile 2000:1", "profile 2000:01", 2),
        ("profile 2000:1", "profile 2000", 2),
        ("profile 2000:1", "profile +2000:1", 2),
        ("profile 2000:1", "profile 70000:1", 2),
        ("profile 2000:1", "profile  2000:1", 2),
        (
            "hash fnv1a64:deacac17fc595e1d",
            "hash fnv1a64:DEACAC17FC595E1D",
            3,
        ),
        (
            "hash fnv1a64:deacac17fc595e1d",
            "hash fnv1a64:deacac17fc595e1",
            3,
        ),
        (
            "hash fnv1a64:deacac17fc595e1d",
            "hash sha256:deacac17fc595e1d",
            3,
        ),
        ("context 0", "context 00", 4),
        ("context 0", "context 65536", 4),
        ("initial 0", "initial 2", 5),
        ("initial 0", "initial false", 5),
        ("form 1", "form -1", 6),
        ("form 1", "form 1 ", 6),
        ("form 1", "form", 6),
        ("sadr //", "sadr 1/", 7),
        ("sadr //", "sadr  //", 7),
        ("ajuz //", "sajuz //", 8),
        ("sadr-steps 0:0-5", "sadr-steps 0:0-5 ", 9),
        ("sadr-steps 0:0-5", "sadr-steps 0:0-05", 9),
        ("sadr-steps 0:0-5 0:5-12", "sadr-steps 0:0-5  0:5-12", 9),
        ("sadr-steps 0:0-5", "sadr-steps 0-0:5", 9),
        ("ajuz-steps 0:0-5", "ajuz-steps 0:0", 10),
        ("0:16-22\n", "0:16-22\r\n", 10),
    ] {
        assert!(TAWIL.contains(from), "{from}");
        let text = TAWIL.replacen(from, to, 1);
        assert!(
            matches!(decode_error(text.as_bytes()), DecodeError::Malformed { line: l, .. } if l == line),
            "{to}: {:?}",
            portable::decode(text.as_bytes())
        );
    }
}

#[test]
fn an_empty_value_is_its_key_alone() {
    let empty = TAWIL
        .replacen("ajuz //0/0//0/0/0//0///0//0\n", "ajuz\n", 1)
        .replacen(
            "ajuz-steps 0:0-5 0:5-12 1:12-16 0:16-22\n",
            "ajuz-steps\n",
            1,
        );
    let r = portable::decode(empty.as_bytes()).unwrap();
    assert!(r[0].ajuz.is_empty() && r[0].ajuz_steps.is_empty());
    assert_eq!(r[0].encode(), empty);
    for (from, to, line) in [
        ("ajuz //0/0//0/0/0//0///0//0\n", "ajuz \n", 8),
        (
            "ajuz-steps 0:0-5 0:5-12 1:12-16 0:16-22\n",
            "ajuz-steps \n",
            10,
        ),
    ] {
        let text = TAWIL.replacen(from, to, 1);
        assert!(
            matches!(decode_error(text.as_bytes()), DecodeError::Malformed { line: l, .. } if l == line),
            "{to}"
        );
    }
}

#[test]
fn a_number_too_large_for_its_field_is_malformed() {
    for (from, to, line) in [
        ("form 1", "form 99999999999999999999", 6),
        ("0:16-22", "0:16-99999999999999999999", 10),
    ] {
        let text = TAWIL.replacen(from, to, 1);
        assert!(
            matches!(decode_error(text.as_bytes()), DecodeError::Malformed { line: l, .. } if l == line),
            "{to}"
        );
    }
}

#[test]
fn a_truncated_record_names_the_missing_line() {
    let lines: Vec<&str> = TAWIL.lines().collect();
    for n in 1..lines.len() {
        let text: String = lines[..n].iter().map(|l| format!("{l}\n")).collect();
        assert!(
            matches!(decode_error(text.as_bytes()), DecodeError::Malformed { line, .. } if line == n + 1),
            "{n}"
        );
    }
    let extra = format!("{TAWIL}\n");
    assert!(matches!(
        decode_error(extra.as_bytes()),
        DecodeError::Malformed { line: 11, .. }
    ));
}

proptest! {
    /// Certificates `recognize` finds on beats drawn from a profile's own
    /// alternatives round-trip, verify, and stop verifying when a beat flips.
    #[test]
    fn recognized_certificates_round_trip_and_replay(
        meter in 0usize..22,
        circle in any::<bool>(),
        f in any::<usize>(),
        picks in prop::collection::vec(any::<usize>(), 0..12),
        flip in any::<usize>(),
        byte in any::<usize>(),
        value in any::<u8>(),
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
        let c = p.recognize(scope, &sadr, &ajuz).unwrap();
        prop_assume!(c.is_some());
        let r = Portable::new(&p, scope, &sadr, &ajuz, &c.unwrap()).unwrap();
        let text = r.encode();
        prop_assert_eq!(portable::decode(text.as_bytes()), Ok(vec![r.clone()]));
        prop_assert_eq!(r.verify(&p), Ok(()));
        prop_assert!(r.verify_builtin().is_ok());

        let mut flipped = r.clone();
        let i = flip % sadr.len();
        flipped.sadr[i] = match sadr[i] {
            Beat::Mutaharrik => Beat::Sakin,
            Beat::Sakin => Beat::Mutaharrik,
        };
        prop_assert_eq!(flipped.verify(&p), Err(Rejection::Replay));

        // One changed byte: refused, or a different record whose encoding
        // is exactly the changed bytes.
        let mut bytes = text.into_bytes();
        let at = byte % bytes.len();
        prop_assume!(bytes[at] != value);
        bytes[at] = value;
        if let Ok(records) = portable::decode(&bytes) {
            prop_assert_eq!(portable::encode(&records).into_bytes(), bytes);
            prop_assert_ne!(records, vec![r]);
        }
    }

    /// Decoding is total, and what it accepts is canonical and holds one or
    /// more records (spec §2).
    #[test]
    fn decoding_arbitrary_bytes_never_panics(
        bytes in prop::collection::vec(any::<u8>(), 0..256),
        prefix in 0usize..TAWIL.len(),
    ) {
        for input in [bytes.clone(), [TAWIL.as_bytes()[..prefix].to_vec(), bytes].concat()] {
            if let Ok(records) = portable::decode(&input) {
                prop_assert!(!records.is_empty());
                prop_assert_eq!(portable::encode(&records).into_bytes(), input.clone());
            }
        }
    }
}

#[test]
fn the_example_in_the_spec_is_the_encoding() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/certificate-v1.md");
    let spec = std::fs::read_to_string(path).unwrap();
    let example = spec.split("## 4. Example").nth(1).unwrap();
    let block = example
        .split("```text\n")
        .nth(1)
        .and_then(|b| b.split("```").next())
        .unwrap();
    assert_eq!(block, TAWIL);
    assert_eq!(block, tawil_record().encode());
}
