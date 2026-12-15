//! The exit status is what CI reads, so it is pinned against the binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_watad-gate-scan");

fn scan(root: Option<&Path>) -> Output {
    let mut command = Command::new(BIN);
    if let Some(root) = root {
        command.arg(root);
    }
    command.output().unwrap()
}

/// A fresh workspace with the given members, each a `(directory, manifest
/// extra)` pair, and the given files.
fn workspace(name: &str, members: &[(&str, &str)], files: &[(&str, &[u8])]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let list: Vec<_> = members.iter().map(|(dir, _)| format!("{dir:?}")).collect();
    let manifest = format!(
        "[workspace]\nresolver = \"3\"\nmembers = [{}]\n",
        list.join(", ")
    );
    fs::write(root.join("Cargo.toml"), manifest).unwrap();
    for (dir, extra) in members {
        let package = root.join(dir);
        fs::create_dir_all(&package).unwrap();
        let name = dir.replace('/', "-");
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n{extra}"
        );
        fs::write(package.join("Cargo.toml"), manifest).unwrap();
    }
    for (path, contents) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    root
}

const CLEAN: &[u8] = b"#![forbid(unsafe_code)]\npub fn f() {}\n";

#[test]
fn the_workspace_is_clean_by_default() {
    let out = scan(None);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.contains("files: nothing cargo-mutants would skip"));
    assert!(out.stdout.is_empty());
}

#[test]
fn a_clean_workspace_passes_and_counts_every_src_file() {
    let root = workspace(
        "clean",
        &[("a", ""), ("nested/b", "")],
        &[
            ("a/src/lib.rs", CLEAN),
            ("a/src/inner/deep.rs", b"pub fn g() {}"),
            ("a/src/notes.txt", b"pub unsafe fn f() {}"),
            // Tests, examples and benches are not mutated: no rules apply.
            ("a/tests/t.rs", b"#[tokio::test] async fn t() {}"),
            ("a/examples/e.rs", b"fn main() { unsafe {} }"),
            (
                "nested/b/src/main.rs",
                b"#![forbid(unsafe_code)]\nfn main() {}",
            ),
        ],
    );
    let out = scan(Some(&root));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.starts_with("3 files: "), "{stderr}");
}

#[test]
fn skipped_items_fail_and_are_annotated() {
    let root = workspace(
        "dirty",
        &[("demo", "")],
        &[
            ("demo/src/lib.rs", b"pub fn f() {}\npub unsafe fn g() {}\n"),
            ("demo/src/broken.rs", b"fn ("),
        ],
    );
    let out = scan(Some(&root));
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{stdout}");
    assert!(lines[0].starts_with("::error file=demo/src/broken.rs,line=1::cannot parse"));
    assert_eq!(
        lines[1],
        "::error file=demo/src/lib.rs,line=1::a target root without #![forbid(unsafe_code)]"
    );
    assert!(lines[2].starts_with("::error file=demo/src/lib.rs,line=2::an unsafe fn"));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(stderr, "3 problems\n");
}

#[test]
fn a_target_outside_src_fails() {
    let root = workspace(
        "outside",
        &[("demo", "[lib]\npath = \"lib.rs\"\n")],
        &[("demo/lib.rs", CLEAN), ("demo/src/other.rs", CLEAN)],
    );
    let out = scan(Some(&root));
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        stdout,
        "::error file=demo/Cargo.toml,line=1::a lib or bin target outside its package's src: \
         cargo-mutants mutates it, but gate-scan does not read it: demo/lib.rs\n"
    );
}

#[test]
fn finding_no_sources_fails() {
    let root = workspace("empty", &[], &[]);
    let out = scan(Some(&root));
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("no Rust sources"), "{stderr}");
}

#[test]
fn a_root_cargo_cannot_read_fails() {
    for root in [workspace("bare", &[], &[]).join("missing"), {
        let root = workspace("bad", &[], &[]);
        fs::write(root.join("Cargo.toml"), "[workspace").unwrap();
        root
    }] {
        let out = scan(Some(&root));
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}

#[test]
fn an_unreadable_source_fails() {
    let root = workspace(
        "unreadable",
        &[("demo", "")],
        &[("demo/src/main.rs", b"fn main() {}\n\xff\n")],
    );
    let out = scan(Some(&root));
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("UTF-8"), "{stderr}");
}
