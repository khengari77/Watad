//! `watad scan-text --emit-cert FILE` and `watad verify FILE` on composed
//! certificates (`spec/certificate-v1.md` §5).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SADR: &str = "قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ";
const AJUZ: &str = "بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ";
const PASS: &str =
    "pass 1 · الطويل · profile 2000:1 · fnv1a64:deacac17fc595e1d · branch 1 · text kitaba 2\n";

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_watad"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A fresh path for this test's file.
fn path(name: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("text-cert-{name}"));
    let _ = std::fs::remove_file(&p);
    p
}

/// The composed record of the issue #1 verse, as `scan-text --emit-cert`
/// writes it.
fn emitted(name: &str) -> (PathBuf, String) {
    let p = path(name);
    let out = run(&["scan-text", SADR, AJUZ, "--emit-cert", p.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert!(stdout(&out).starts_with("certified الطويل\n"));
    assert!(
        stdout(&out).ends_with(&format!("wrote 1 certificate to {}\n", p.display())),
        "{}",
        stdout(&out)
    );
    let text = std::fs::read_to_string(&p).unwrap();
    (p, text)
}

fn verify(p: &Path) -> Output {
    run(&["verify", p.to_str().unwrap()])
}

#[test]
fn an_emitted_record_verifies() {
    let (p, text) = emitted("pass");
    assert!(text.starts_with("watad-text-certificate 1\nkitaba 2\nsadr-text قِفَا"));
    assert!(text.contains("\nwatad-certificate 1\nprofile 2000:1\n"));
    let out = verify(&p);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out), PASS);
}

#[test]
fn a_file_may_hold_both_kinds() {
    let (_, text) = emitted("mixed-text");
    let p = path("mixed-meter");
    let out = run(&[
        "scan",
        "//0/0 //0/0/0 //0/0 //0//0",
        "//0/0 //0/0/0 //0/ //0//0",
        "--emit-cert",
        p.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let meter = std::fs::read_to_string(&p).unwrap();
    // The verse certificate inside the composed record is the one `scan`
    // writes for the same beats.
    assert!(text.ends_with(&meter), "{text}");
    let both = path("mixed");
    std::fs::write(&both, format!("{meter}{text}")).unwrap();
    let out = verify(&both);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "pass 1 · الطويل · profile 2000:1 · fnv1a64:deacac17fc595e1d · branch 1\n\
         pass 2 · الطويل · profile 2000:1 · fnv1a64:deacac17fc595e1d · branch 1 · text kitaba 2\n"
    );
}

#[test]
fn every_match_of_every_reading_gets_a_record() {
    // مفتاح الرجز: its readings fit الكامل and الرجز.
    let p = path("ambiguous");
    let out = run(&[
        "scan-text",
        "فِي أَبْحُرِ الْأَرْجَازِ بَحْرٌ يَسْهُلُ",
        "مُسْتَفْعِلُنْ مُسْتَفْعِلُنْ مُسْتَفْعِلُ",
        "--emit-cert",
        p.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let shown = stdout(&out);
    assert!(shown.starts_with("ambiguous الكامل الرجز\n"), "{shown}");
    let matches = shown
        .lines()
        .filter(|l| l.starts_with("  ") && l.contains(" · profile "))
        .count();
    assert!(matches >= 2, "{shown}");
    let text = std::fs::read_to_string(&p).unwrap();
    assert_eq!(text.matches("watad-text-certificate 1\n").count(), matches);
    assert!(shown.ends_with(&format!(
        "wrote {matches} certificates to {}\n",
        p.display()
    )));
    let out = verify(&p);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let lines: Vec<_> = stdout(&out).lines().map(String::from).collect();
    assert_eq!(lines.len(), matches);
    assert!(lines.iter().any(|l| l.contains(" الكامل ")));
    assert!(lines.iter().any(|l| l.contains(" الرجز ")));
    assert!(lines.iter().all(|l| l.starts_with("pass ")));
}

#[test]
fn no_reading_or_too_many_writes_no_file() {
    let p = path("none");
    let file = p.to_str().unwrap();
    let out = run(&["scan-text", "قَالَ", "قَالَ", "--emit-cert", file]);
    assert_eq!(out.status.code(), Some(1));
    assert!(!p.exists());
    let over = vec!["لَهُ"; 13].join(" ");
    let out = run(&["scan-text", &over, "قَالَ", "--emit-cert", file]);
    assert_eq!(out.status.code(), Some(3));
    assert!(!p.exists());
    // An existing file is left as it was.
    std::fs::write(&p, "kept").unwrap();
    let out = run(&["scan-text", "قَالَ", "قَالَ", "--emit-cert", file]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "kept");
    // Refused text: exit 2, no file.
    let p = path("refused");
    let out = run(&[
        "scan-text",
        "قَالَ",
        "لَكُنْ",
        "--emit-cert",
        p.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!p.exists());
}

/// Verify a copy of the emitted record with `from` replaced by `to`.
fn tampered(name: &str, from: &str, to: &str) -> Output {
    let (_, text) = emitted(name);
    assert!(text.contains(from), "{from}");
    let p = path(&format!("{name}-tampered"));
    std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
    verify(&p)
}

fn fails(out: &Output, reason: &str) {
    assert_eq!(out.status.code(), Some(1), "{}", stderr(out));
    assert_eq!(stdout(out), format!("fail 1 · {reason}\n"));
}

#[test]
fn a_tampered_text_fails() {
    // Two words swapped: the same letters, read differently.
    let out = tampered("text", "قِفَا نَبْكِ", "نَبْكِ قِفَا");
    fails(
        &out,
        "the صدر's trace is not what kitaba gives for its text under its choices",
    );
}

#[test]
fn a_tampered_choice_fails() {
    // The other option at the عجز's last vowel: kitaba then reads it short.
    let out = tampered("choice", "ajuz-sites C2:84-88:0", "ajuz-sites C2:84-88:1");
    fails(
        &out,
        "the عجز's trace is not what kitaba gives for its text under its choices",
    );
}

#[test]
fn tampered_beats_fail() {
    // In the verse certificate: the beats no longer follow from the text.
    let out = tampered("beats", "\nsadr //0/0", "\nsadr //0//");
    fails(
        &out,
        "the صدر beats of the verse certificate are not the beats of its trace",
    );
    // In the trace: kitaba does not give that beat.
    let out = tampered("trace-beat", "sadr-trace K01:0-4:/", "sadr-trace K01:0-4:0");
    fails(
        &out,
        "the صدر's trace is not what kitaba gives for its text under its choices",
    );
    // In the meter steps: the beats follow, the certificate does not replay.
    let out = tampered("steps", " 1:12-16 ", " 0:12-16 ");
    fails(&out, "the certificate does not replay on these beats");
}

#[test]
fn two_faults_fail_at_the_first_step() {
    // The عجز's trace no longer replays (step 2) and the صدر's beats are not
    // its trace's (step 3): the earlier step is named, not the earlier half.
    let (_, text) = emitted("two-faults");
    let text = text.replacen("بَيْنَ", "بَيْنَنَ", 1).replacen(
        "\nsadr //0/0//0/0/0//0/0//0//0\n",
        "\nsadr //0/0//0/0/0//0/0//0///\n",
        1,
    );
    let p = path("two-faults-tampered");
    std::fs::write(&p, text).unwrap();
    fails(
        &verify(&p),
        "the عجز's trace is not what kitaba gives for its text under its choices",
    );
}

#[test]
fn a_wrong_revision_fails() {
    let out = tampered("revision", "kitaba 2\n", "kitaba 1\n");
    fails(
        &out,
        "the record reads its text by kitaba revision 1, not 2, this build's",
    );
    let out = tampered("profile", "profile 2000:1", "profile 2000:2");
    fails(&out, "the record names profile 2000:2, not 2000:1");
    let out = tampered("hash", "fnv1a64:deacac17", "fnv1a64:deacac18");
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).contains("profile hash fnv1a64:deacac18"));
}

#[test]
fn garbage_is_an_error() {
    let (_, good) = emitted("garbage-good");
    for (name, bytes) in [
        ("garbage", b"\xff\xfe not a certificate\n".to_vec()),
        ("cut", good.as_bytes()[..good.len() / 2].to_vec()),
        (
            "truncated",
            good.lines()
                .take(9)
                .map(|l| format!("{l}\n"))
                .collect::<String>()
                .into_bytes(),
        ),
        (
            "version",
            good.replacen("watad-text-certificate 1", "watad-text-certificate 2", 1)
                .into_bytes(),
        ),
        ("tab", good.replacen("قِفَا نَبْكِ", "قِفَا\tنَبْكِ", 1).into_bytes()),
    ] {
        let p = path(name);
        std::fs::write(&p, bytes).unwrap();
        let out = verify(&p);
        assert_eq!(out.status.code(), Some(2), "{name}");
        assert!(stdout(&out).is_empty(), "{name}");
        assert!(
            stderr(&out).starts_with(p.to_str().unwrap()),
            "{}",
            stderr(&out)
        );
    }
    let p = path("version");
    std::fs::write(
        &p,
        good.replacen("watad-text-certificate 1", "watad-text-certificate 2", 1),
    )
    .unwrap();
    assert!(
        stderr(&verify(&p)).contains("line 1: format version 2 is not 1"),
        "{}",
        stderr(&verify(&p))
    );
    let p = path("unknown");
    std::fs::write(&p, "watad-poem-certificate 1\n").unwrap();
    assert!(
        stderr(&verify(&p))
            .contains("line 1: expected `watad-certificate 1` or `watad-text-certificate 1`")
    );
}
