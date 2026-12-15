//! Flags library and binary code that cargo-mutants 27.1.0 would skip without
//! saying so, so the CI mutants gate cannot be bypassed by an attribute.
//!
//! The rules mirror `attrs_excluded` and `fn_sig_excluded` in cargo-mutants'
//! `visit.rs`. They are applied to the syntax tree, so comments and line breaks
//! inside an attribute change nothing. Plain `#[test]` and `#[cfg(test)]` stay
//! allowed: they mark test code, which cargo-mutants rightly skips.
#![forbid(unsafe_code)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use proc_macro2::{TokenStream, TokenTree};
use syn::{Attribute, Macro, Signature, visit::Visit};

/// One skipped item: line and reason.
type Finding = (usize, &'static str);

const QUALIFIED_TEST: &str =
    "a path-qualified ...::test attribute: cargo-mutants skips the item it marks";
const CFG_TEST: &str =
    "a cfg naming test beyond cfg(test): cargo-mutants skips the item even when it is compiled";
const MUTANTS: &str = "an attribute naming mutants: cargo-mutants may skip the item it marks";
const UNSAFE: &str = "an unsafe fn: cargo-mutants does not mutate it";
const INCLUDE: &str = "include!: cargo-mutants does not mutate included code";

fn names(tokens: TokenStream, ident: &str) -> bool {
    tokens.into_iter().any(|t| match t {
        TokenTree::Ident(i) => i == ident,
        TokenTree::Group(g) => names(g.stream(), ident),
        _ => false,
    })
}

fn attribute(attr: &Attribute) -> Option<&'static str> {
    let path = attr.path();
    let last = path.segments.last()?;
    if last.ident == "test" && path.segments.len() > 1 {
        return Some(QUALIFIED_TEST);
    }
    let tokens = match &attr.meta {
        syn::Meta::Path(_) => TokenStream::new(),
        syn::Meta::List(list) => list.tokens.clone(),
        syn::Meta::NameValue(nv) => quote::ToTokens::to_token_stream(&nv.value),
    };
    if path.segments.iter().any(|s| s.ident == "mutants") || names(tokens.clone(), "mutants") {
        return Some(MUTANTS);
    }
    if path.is_ident("cfg") && names(tokens.clone(), "test") && tokens.to_string() != "test" {
        return Some(CFG_TEST);
    }
    None
}

#[derive(Default)]
struct Scan {
    found: Vec<Finding>,
}

impl<'ast> Visit<'ast> for Scan {
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        if let Some(what) = attribute(attr) {
            self.found.push((attr.pound_token.span.start().line, what));
        }
        syn::visit::visit_attribute(self, attr);
    }

    fn visit_signature(&mut self, sig: &'ast Signature) {
        if let Some(token) = sig.unsafety {
            self.found.push((token.span.start().line, UNSAFE));
        }
        syn::visit::visit_signature(self, sig);
    }

    fn visit_macro(&mut self, mac: &'ast Macro) {
        if mac
            .path
            .segments
            .last()
            .is_some_and(|s| s.ident == "include")
        {
            let line = mac.bang_token.span.start().line;
            self.found.push((line, INCLUDE));
        }
        syn::visit::visit_macro(self, mac);
    }
}

/// Findings in one source file, or the parse error.
fn scan(source: &str) -> Result<Vec<Finding>, syn::Error> {
    let file = syn::parse_file(source)?;
    let mut scan = Scan::default();
    scan.visit_file(&file);
    Ok(scan.found)
}

/// Every `.rs` file under the `src` of each crate in `crates/` and `tools/`.
fn files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut stack = Vec::new();
    for group in ["crates", "tools"] {
        let Ok(entries) = fs::read_dir(root.join(group)) else {
            continue;
        };
        for entry in entries {
            stack.push(entry?.path().join("src"));
        }
    }
    let mut out = Vec::new();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path)? {
                stack.push(entry?.path());
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

/// Prints a GitHub error per finding; returns how many files were read and
/// how many problems were found.
fn run(root: &Path) -> std::io::Result<(usize, usize)> {
    let files = files(root)?;
    let mut problems = 0;
    for path in &files {
        let shown = path.strip_prefix(root).unwrap_or(path).display();
        match scan(&fs::read_to_string(path)?) {
            Ok(found) => {
                for (line, what) in found {
                    println!("::error file={shown},line={line}::{what}");
                    problems += 1;
                }
            }
            Err(e) => {
                let line = e.span().start().line;
                println!("::error file={shown},line={line}::cannot parse: {e}");
                problems += 1;
            }
        }
    }
    Ok((files.len(), problems))
}

fn main() -> ExitCode {
    let root = std::env::args_os().nth(1).map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    );
    match run(&root) {
        Ok((0, _)) => {
            eprintln!("no Rust sources under {}", root.display());
            ExitCode::FAILURE
        }
        Ok((files, 0)) => {
            eprintln!("{files} files: nothing cargo-mutants would skip unannounced");
            ExitCode::SUCCESS
        }
        Ok((_, problems)) => {
            eprintln!("{problems} problems");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{}: {e}", root.display());
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(source: &str) -> Vec<Finding> {
        scan(source).unwrap()
    }

    #[test]
    fn test_code_and_prose_pass() {
        let source = r#"
            /// Never unsafe; cargo-mutants checks this, rustfmt keeps it.
            pub fn f(x: u8) -> u8 { x + 1 } // mutants::skip in a comment
            pub const S: &str = "unsafe mutants::skip #[diagnostic::test]";
            #[cfg(test)]
            mod tests {
                #[test]
                fn t() { assert_eq!(super::f(1), 2); }
            }
            #[cfg(not(feature = "x"))]
            pub fn g() -> &'static str { include_str!("lib.rs") }
        "#;
        assert_eq!(lines(source), []);
    }

    #[test]
    fn every_skip_route_is_flagged_on_its_line() {
        let source = "\
#[diagnostic::/* hidden */test]
pub fn a() -> u8 { 1 }
#[rustfmt::
  test]
pub fn b() -> u8 { 1 }
#[mutants::skip]
pub fn c() -> u8 { 1 }
#[cfg_attr(any(), mutants::skip)]
pub fn d() -> u8 { 1 }
#[cfg(any(test, not(test)))]
pub fn e() -> u8 { 1 }
pub unsafe fn f() -> u8 { 1 }
include!(\"other.rs\");
impl S { pub unsafe fn g(&self) {} }
";
        assert_eq!(
            lines(source),
            [
                (1, QUALIFIED_TEST),
                (3, QUALIFIED_TEST),
                (6, MUTANTS),
                (8, MUTANTS),
                (10, CFG_TEST),
                (12, UNSAFE),
                (13, INCLUDE),
                (14, UNSAFE),
            ]
        );
    }

    #[test]
    fn a_name_value_attribute_naming_mutants_is_flagged() {
        assert_eq!(lines("#[doc = mutants!()]\npub fn f() {}"), [(1, MUTANTS)]);
        assert_eq!(lines("#[doc = \"mutants\"]\npub fn f() {}"), []);
    }

    #[test]
    fn unparsable_source_is_an_error() {
        assert!(scan("pub fn (").is_err());
    }

    #[test]
    fn the_workspace_sources_are_found_and_clean() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let found = files(&root).unwrap();
        let this = root.join("tools/gate-scan/src/main.rs");
        assert!(found.contains(&this));
        assert!(found.contains(&root.join("crates/lugha/src/lib.rs")));
        assert!(found.iter().all(|f| f.extension().unwrap() == "rs"));
        // Only src trees: integration tests, examples and benches are not mutated.
        assert!(found.iter().all(|f| {
            f.strip_prefix(&root)
                .unwrap()
                .components()
                .nth(2)
                .unwrap()
                .as_os_str()
                == "src"
        }));
        assert_eq!(run(&root).unwrap(), (found.len(), 0));
    }

    #[test]
    fn findings_are_counted_per_file() {
        let root = std::env::temp_dir().join(format!("gate-scan-{}", std::process::id()));
        let src = root.join("crates/demo/src/inner");
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join("a.rs"),
            "pub unsafe fn f() {}\n#[foo::test]\nfn g() {}",
        )
        .unwrap();
        fs::write(src.join("b.txt"), "pub unsafe fn f() {}").unwrap();
        fs::write(root.join("crates/demo/src/broken.rs"), "fn (").unwrap();
        let result = run(&root);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(result.unwrap(), (2, 3));
    }
}
