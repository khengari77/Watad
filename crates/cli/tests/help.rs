//! Which arguments print the help, and how.

use std::process::{Command, Output};

const TITLE: &str = "Watad — explicit beat-level recognition";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_watad"))
        .args(args)
        .output()
        .unwrap()
}

/// What the binary printed, for a failure message.
fn shown(out: &Output) -> String {
    format!(
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn each_help_form_prints_the_help_and_succeeds() {
    for args in [&[][..], &["--help"], &["help"]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(0), "{args:?}\n{}", shown(&out));
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.starts_with(TITLE), "{args:?}\n{}", shown(&out));
        assert!(
            text.contains("watad scan SADR AJUZ"),
            "{args:?}\n{}",
            shown(&out)
        );
        assert!(out.stderr.is_empty(), "{args:?}\n{}", shown(&out));
    }
}

#[test]
fn help_followed_by_another_argument_is_a_usage_error() {
    let out = run(&["help", "extra"]);
    assert_eq!(out.status.code(), Some(2), "{}", shown(&out));
    assert!(out.stdout.is_empty(), "{}", shown(&out));
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.starts_with(TITLE), "{}", shown(&out));
}
