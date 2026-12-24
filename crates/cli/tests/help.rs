//! Which arguments print the help, and how.

use std::process::{Command, Output};

const TITLE: &str = "Watad — explicit beat-level recognition";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_watad"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn each_help_form_prints_the_help_and_succeeds() {
    for args in [&[][..], &["--help"], &["help"]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.starts_with(TITLE), "{args:?}");
        assert!(text.contains("watad scan SADR AJUZ"), "{args:?}");
        assert!(out.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn a_help_word_with_more_arguments_is_a_usage_error() {
    for args in [["help", "extra"], ["--help", "extra"]] {
        let out = run(&args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        let text = String::from_utf8(out.stderr).unwrap();
        assert!(text.starts_with(TITLE), "{args:?}");
    }
}
