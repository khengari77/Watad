//! `watad scan-text --skeleton`: each result kind, its exit status, and bad
//! input.

use std::process::{Command, Output};

/// The key of الطويل, with no marks.
const KEY: [&str; 2] = ["طويل له دون البحور فضائل", "فعولن مفاعيلن فعولن مفاعل"];

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_watad"))
        .args(args)
        .output()
        .unwrap()
}

fn shown(out: &Output) -> String {
    format!(
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

#[test]
fn the_help_names_the_skeleton_mode() {
    let text = stdout(&run(&["--help"]));
    assert!(text.contains("watad scan-text SADR AJUZ --skeleton [--meter METER]"));
    assert!(text.contains("not a reading"));
}

#[test]
fn one_surviving_meter_is_unique_and_exits_zero() {
    let out = run(&["scan-text", KEY[0], KEY[1], "--skeleton"]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    let expected = "\
unique الطويل
  صدر: no mark on 18 of 18 letters that take one
  عجز: no mark on 20 of 20 letters that take one
  الطويل · profile 2000:1
relative to the constraints U1-U8 of kitaba-v1; not a reading
";
    assert_eq!(stdout(&out), expected);
    assert!(out.stderr.is_empty(), "{}", shown(&out));
}

#[test]
fn several_surviving_meters_exit_zero() {
    let out = run(&[
        "scan-text",
        "--skeleton",
        "قفا نبك من ذكرى حبيب ومنزل",
        "بسقط اللوى بين الدخول فحومل",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    let text = stdout(&out);
    assert!(
        text.starts_with(
            "several الطويل المديد البسيط الكامل الرجز الرمل المنسرح الخفيف المتقارب المتدارك\n"
        ),
        "{}",
        shown(&out)
    );
    assert!(text.contains("  المديد · profile 2001:2\n"));
    // No beats are printed.
    assert!(!text.contains("//"), "{text}");
}

#[test]
fn a_selected_meter_narrows_the_profiles() {
    let out = run(&[
        "scan-text",
        "--skeleton",
        "قفا نبك من ذكرى حبيب ومنزل",
        "بسقط اللوى بين الدخول فحومل",
        "--meter",
        "الكامل",
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    assert!(
        stdout(&out).starts_with("unique الكامل\n"),
        "{}",
        shown(&out)
    );
}

#[test]
fn no_surviving_meter_exits_one() {
    let out = run(&["scan-text", "قال", "قال", "--skeleton"]);
    assert_eq!(out.status.code(), Some(1), "{}", shown(&out));
    let expected = "\
none
  صدر: no mark on 2 of 2 letters that take one
  عجز: no mark on 2 of 2 letters that take one
relative to the constraints U1-U8 of kitaba-v1; not a reading
No match in the selected profiles.
";
    assert_eq!(stdout(&out), expected);
}

#[test]
fn refused_text_and_bad_options_exit_two() {
    let cases: [(&[&str], &str); 5] = [
        (
            &["scan-text", "قx", "قال", "--skeleton"],
            "صدر: Unknown at bytes 2..3 «x»\n",
        ),
        (
            &["scan-text", "قال", "قال ههنا", "--skeleton"],
            "عجز: Unsupported at bytes 7..15 «ههنا»\n",
        ),
        (
            &["scan-text", "قَاَ", "قال", "--skeleton"],
            "صدر: Marks at bytes 4..8 «اَ»\n",
        ),
        (
            &[
                "scan-text",
                "قال",
                "قال",
                "--skeleton",
                "--emit-cert",
                "x.cert",
            ],
            "--emit-cert does not apply to --skeleton: no reading is found\n",
        ),
        (
            &["scan", "/", "/", "--skeleton"],
            "--skeleton applies to scan-text only\n",
        ),
    ];
    for (args, error) in cases {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?} {}", shown(&out));
        assert_eq!(stderr(&out), error, "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    assert!(!std::path::Path::new("x.cert").exists());
}
