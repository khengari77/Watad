//! The seed gold file, the committed results, and the binary.

use std::process::Command;

use watad_eval::{Outcome, SEED, evaluate, json, parse_gold, profiles};

const RESULTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/results/seed-v1.json");

#[test]
fn every_seed_row_recognizes_as_its_check_column_says() {
    let profiles = profiles();
    let verses = parse_gold(&std::fs::read_to_string(SEED).unwrap(), &profiles).unwrap();
    for verse in &verses {
        let outcome = watad_eval::recognize(&profiles, &verse.gold[0], &verse.gold[1]).unwrap();
        let meters = match &outcome {
            Outcome::Certified(m) => vec![*m],
            Outcome::Ambiguous(ms) => ms.clone(),
            other => panic!("{}: {other:?}", verse.id),
        };
        assert!(meters.contains(&verse.meter), "{}: {meters:?}", verse.id);
        let names: Vec<_> = meters.iter().map(|m| m.name_ar()).collect();
        let check = format!("kitaba-v1 rules, by Claude; matcher: {}", names.join(" "));
        assert_eq!(verse.check, check, "{}", verse.id);
    }
    // Every meter of the profiles has a row.
    for p in &profiles {
        let meter = p.definition().meter;
        assert!(verses.iter().any(|v| v.meter == meter), "{meter:?}");
    }
}

#[test]
fn the_committed_results_are_those_of_the_seed() {
    let profiles = profiles();
    let verses = parse_gold(&std::fs::read_to_string(SEED).unwrap(), &profiles).unwrap();
    let summary = evaluate("seed-v1.tsv", &verses, &profiles).unwrap();
    // After a change that moves a number, regenerate the file with
    // `cargo run -p watad-eval -- --json tools/eval/results/seed-v1.json`
    // and report the diff.
    assert_eq!(std::fs::read_to_string(RESULTS).unwrap(), json(&summary));
}

#[test]
fn the_binary_reports_on_the_seed_and_fails_on_a_bad_argument() {
    let bin = env!("CARGO_BIN_EXE_watad-eval");
    let out = Command::new(bin).output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.starts_with("watad-eval · seed-v1.tsv · 27 verses"),
        "{stdout}"
    );
    let out = Command::new(bin).arg("--bad").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(stderr, format!("watad-eval: {}\n", watad_eval::USAGE));
    assert!(out.stdout.is_empty());
}
