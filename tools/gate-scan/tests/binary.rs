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

fn tree(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn the_workspace_is_clean_by_default() {
    let out = scan(None);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.contains("files: nothing cargo-mutants would skip"));
    assert!(out.stdout.is_empty());
}

#[test]
fn a_skipped_item_fails_and_is_annotated() {
    let root = tree("dirty");
    let src = root.join("crates/demo/src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("lib.rs"), "pub fn f() {}\npub unsafe fn g() {}\n").unwrap();
    let out = scan(Some(&root));
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.starts_with("::error file="), "{stdout}");
    assert!(
        stdout.contains("crates/demo/src/lib.rs,line=2::"),
        "{stdout}"
    );
    assert_eq!(stdout.lines().count(), 1);
}

#[test]
fn finding_no_sources_fails() {
    let root = tree("empty");
    let out = scan(Some(&root));
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("no Rust sources")
    );
    let missing = scan(Some(&root.join("missing")));
    assert_eq!(missing.status.code(), Some(1));
}

#[test]
fn an_unreadable_source_fails() {
    let root = tree("unreadable");
    let src = root.join("tools/demo/src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("main.rs"), b"fn main() {}\n\xff\n").unwrap();
    let out = scan(Some(&root));
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8(out.stderr).unwrap().contains("UTF-8"));
}
