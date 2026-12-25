//! `watad scan --emit-cert FILE` and `watad verify FILE`.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SADR: &str = "//0/0 //0/0/0 //0/0 //0//0";
const AJUZ: &str = "//0/0 //0/0/0 //0/ //0//0";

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
    let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("cert-{name}"));
    let _ = std::fs::remove_file(&p);
    p
}

/// The certificate of the issue #1 verse, as `scan --emit-cert` writes it.
fn emitted(name: &str) -> (PathBuf, String) {
    let p = path(name);
    let out = run(&["scan", SADR, AJUZ, "--emit-cert", p.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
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
fn an_emitted_certificate_verifies() {
    let (p, text) = emitted("pass");
    assert!(text.starts_with("watad-certificate 1\nprofile 2000:1\nhash fnv1a64:"));
    let out = verify(&p);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "pass 1 · الطويل · profile 2000:1 · fnv1a64:deacac17fc595e1d · branch 1\n"
    );
}

#[test]
fn every_match_gets_a_record() {
    // Three مستفعلن a half fit الكامل (with الإضمار) and الرجز in the
    // usage catalog, so the scan has two matches.
    let p = path("many");
    let half = "/0/0//0 /0/0//0 /0/0//0";
    let out = run(&["scan", half, half, "--emit-cert", p.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let matches = stdout(&out)
        .lines()
        .filter(|l| l.contains(" · profile "))
        .count();
    assert!(matches >= 2, "{}", stdout(&out));
    let text = std::fs::read_to_string(&p).unwrap();
    let records = text.matches("watad-certificate 1\n").count();
    assert_eq!(records, matches, "{text}");
    assert!(
        stdout(&out).ends_with(&format!(
            "wrote {matches} certificates to {}\n",
            p.display()
        )),
        "{}",
        stdout(&out)
    );
    let out = verify(&p);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(stdout(&out).lines().count(), matches);
    assert!(stdout(&out).lines().all(|l| l.starts_with("pass ")));
}

#[test]
fn a_record_keeps_the_scope() {
    // البسيط's تصريع branches take context 1 and an initial verse.
    let p = path("scope");
    let file = p.to_str().unwrap();
    let sadr = "/0/0//0 /0//0 /0/0//0 ///0";
    let ajuz = sadr;
    let out = run(&[
        "scan",
        sadr,
        ajuz,
        "--meter",
        "البسيط",
        "--context",
        "1",
        "--emit-cert",
        file,
    ]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
    let out = run(&[
        "scan",
        sadr,
        ajuz,
        "--meter",
        "البسيط",
        "--context",
        "1",
        "--initial",
        "--emit-cert",
        file,
    ]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("\ncontext 1\ninitial 1\n"), "{text}");
    let out = verify(&p);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    std::fs::write(&p, text.replacen("initial 1", "initial 0", 1)).unwrap();
    let out = verify(&p);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
}

#[test]
fn no_match_writes_no_file() {
    let p = path("none");
    let out = run(&["scan", "/0/0", "/0/0", "--emit-cert", p.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(!p.exists());
}

/// Verify a copy of the emitted certificate with `from` replaced by `to`.
fn tampered(name: &str, from: &str, to: &str) -> Output {
    let (_, text) = emitted(name);
    assert!(text.contains(from), "{from}");
    let p = path(&format!("{name}-tampered"));
    std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
    verify(&p)
}

#[test]
fn tampered_beats_fail() {
    let out = tampered("beats", "sadr //0/0", "sadr //0//");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        stdout(&out),
        "fail 1 · the certificate does not replay on these beats\n"
    );
}

#[test]
fn a_tampered_certificate_fails() {
    let out = tampered("steps", "1:12-16", "0:12-16");
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).contains("does not replay"), "{}", stdout(&out));
}

#[test]
fn a_wrong_profile_hash_fails() {
    let out = tampered("hash", "fnv1a64:deacac17", "fnv1a64:deacac18");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout(&out).starts_with("fail 1 · the record's profile hash fnv1a64:deacac18"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn another_revision_or_an_unknown_profile_fails() {
    let out = tampered("revision", "profile 2000:1", "profile 2000:2");
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).contains("names profile 2000:2, not 2000:1"));
    let out = tampered("unknown", "profile 2000:1", "profile 2099:1");
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).contains("no profile of family 2099"));
}

#[test]
fn one_failing_record_fails_the_file() {
    let (_, good) = emitted("mixed");
    let bad = good.replacen("form 1", "form 0", 1);
    let p = path("mixed-file");
    std::fs::write(&p, format!("{good}{bad}")).unwrap();
    let out = verify(&p);
    assert_eq!(out.status.code(), Some(1));
    let lines: Vec<_> = stdout(&out).lines().map(String::from).collect();
    assert!(lines[0].starts_with("pass 1 "));
    assert!(lines[1].starts_with("fail 2 "));
}

#[test]
fn a_later_format_version_is_an_error() {
    let out = tampered("version", "watad-certificate 1", "watad-certificate 2");
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr(&out).contains("line 1: format version 2 is not 1"),
        "{}",
        stderr(&out)
    );
    assert!(stdout(&out).is_empty());
}

#[test]
fn garbage_is_an_error() {
    for (name, bytes) in [
        ("garbage", &b"\xff\xfe not a certificate\n"[..]),
        ("empty", b""),
        ("unterminated", b"watad-certificate 1"),
    ] {
        let p = path(name);
        std::fs::write(&p, bytes).unwrap();
        let out = verify(&p);
        assert_eq!(out.status.code(), Some(2), "{name}");
        assert!(stdout(&out).is_empty());
        assert!(
            stderr(&out).starts_with(p.to_str().unwrap()),
            "{}",
            stderr(&out)
        );
    }
}

#[test]
fn a_missing_file_is_an_error() {
    let p = path("missing");
    assert_eq!(verify(&p).status.code(), Some(2));
    let out = run(&[
        "scan",
        SADR,
        AJUZ,
        "--emit-cert",
        p.join("in-no-directory").to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn usage_errors_exit_two() {
    let (p, _) = emitted("usage");
    let file = p.to_str().unwrap();
    for args in [
        &["verify"][..],
        &["verify", file, file],
        &["verify", file, "--circle"],
        &["verify", file, "--meter", "0"],
        &["verify", file, "--context", "0"],
        &["verify", file, "--initial"],
        &["scan", SADR, AJUZ, "--emit-cert"],
        &["scan-text", "قِفَا", "نَبْكِ", "--emit-cert"],
        &["poem", file, "--emit-cert", file],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(stdout(&out).is_empty(), "{args:?}");
    }
    let out = run(&["meters", "--emit-cert", file]);
    assert_eq!(
        stderr(&out),
        "--emit-cert applies to scan and scan-text only\n"
    );
}
