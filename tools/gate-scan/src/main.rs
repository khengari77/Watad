//! Flags library and binary code that cargo-mutants 27.1.0 would leave out
//! without saying so.
//!
//! cargo-mutants starts at the lib and bin targets of every workspace package,
//! as `cargo metadata` lists them, and follows `mod` declarations. This tool
//! reads the same targets. It requires each one to sit under its package's
//! `src` and to carry `#![forbid(unsafe_code)]`, and it rejects every `path`
//! attribute. Without one, a module file lives under its parent's directory,
//! so every file cargo-mutants visits is under some package's `src`. This tool
//! scans every `.rs` file there.
//!
//! In each file it applies the rules of cargo-mutants' `attrs_excluded` and
//! `fn_sig_excluded` to the syntax tree, so comments and line breaks inside an
//! attribute change nothing. Both tools match names by spelling, so a raw
//! identifier such as `r#path` is rejected wherever it appears. Plain `#[test]`
//! and `#[cfg(test)]` stay allowed: rustc builds what they mark only into
//! tests.
//!
//! cargo-mutants does not look inside macros. So every `macro_rules!` must be
//! one that [`MACROS`] names, a macro invocation in item, impl or trait
//! position must be one of [`MACROS`], and `include!` is rejected in any
//! position. What is left are std and dependency macros in statement or
//! expression position, such as `assert!` or `vec!`: cargo-mutants does not
//! mutate their arguments.
//!
//! cargo-mutants leaves `verus!` code to the Verus job, which holds an exec fn
//! only to its `ensures` clause. So every `verus!` block, in any position and
//! also in a `macro_rules!` body, is read with Verus's own parser, and every
//! exec fn in it must have an `ensures` or `returns` clause. The check is that
//! the clause is there, not that it says enough. No word in the block, and no
//! attribute in the file, may mark code Verus takes on trust: see [`HOLES`].
//! And `verus_keep_ghost`, the condition Verus builds with, may only add code
//! for Verus, so that cargo never builds code Verus does not see.
#![forbid(unsafe_code)]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use serde_json::Value;
use syn::{
    Attribute, ImplItemMacro, ItemMacro, ItemUse, Macro, Signature, TraitItemMacro, UseRename,
    UseTree, visit::Visit,
};
use verus_syn::{FnMode, visit::Visit as _};

/// Macros allowed in item position, each with the one file that may define
/// a macro of that name (none for the two that must never be redefined).
/// `verus!` code is held to its `ensures` clauses by the Verus job, and
/// `macro_rules!` only defines a macro (a `verus!` block in its body is
/// scanned as `verus!` code). The other three are `watad-types`
/// table macros that expand to `verus!` blocks (and, for `circle_seeds!`, one
/// constant).
const MACROS: [(&str, Option<&str>); 5] = [
    ("verus", None),
    ("macro_rules", None),
    ("unit_atoms", Some(TYPES)),
    ("circle_seeds", Some(TYPES)),
    ("foot_indices", Some(TYPES)),
];
const TYPES: &str = "crates/types/src/lib.rs";

fn allowed(name: &proc_macro2::Ident) -> Option<Option<&'static str>> {
    MACROS
        .iter()
        .find(|(m, _)| name == m)
        .map(|(_, home)| *home)
}

/// Words that mark code or facts Verus takes on trust: `#[verifier::external]`
/// and its relatives, the external specification forms, assumed termination,
/// axioms, `admit()` and `assume(..)`. They are rejected anywhere in a `verus!`
/// block and in every attribute.
const HOLES: [&str; 13] = [
    "external",
    "external_body",
    "external_derive",
    "external_fn_specification",
    "external_type_specification",
    "external_trait_specification",
    "external_trait_extension",
    "assume_specification",
    "assume_termination",
    "exec_allows_no_decreases_clause",
    "axiom",
    "admit",
    "assume",
];

/// The condition Verus builds with and cargo does not.
const FLAG: &str = "verus_keep_ghost";

/// Target kinds cargo-mutants mutates (`should_mutate_target`).
const KINDS: [&str; 7] = [
    "lib",
    "bin",
    "proc-macro",
    "cdylib",
    "dylib",
    "rlib",
    "staticlib",
];

/// One problem in a file: line and reason.
type Finding = (usize, &'static str);

const QUALIFIED_TEST: &str =
    "a path-qualified ...::test attribute: cargo-mutants skips the item it marks";
const MUTANTS: &str = "an attribute naming mutants: cargo-mutants may skip the item it marks";
const UNSAFE: &str = "an unsafe fn: cargo-mutants does not mutate it";
const PATH: &str = "a path attribute: it can move a module outside the scanned src trees";
const MACRO: &str = "a macro in item position: cargo-mutants does not mutate macro bodies \
     (list it in gate-scan's MACROS if that is intended)";
const ALIAS: &str = "a name from gate-scan's MACROS given to an import, or to a macro \
     defined outside the file MACROS names";
const LOCAL: &str = "a macro_rules! that gate-scan's MACROS does not name: cargo-mutants does \
     not mutate what it expands to";
const INCLUDE: &str = "include!: cargo-mutants does not read the file it pastes in";
const RAW: &str = "a raw identifier: gate-scan and cargo-mutants match names by spelling, \
     so r#path is not seen as path";
const HOLE: &str = "a word from gate-scan's HOLES: it marks code or a fact Verus takes on trust, \
     and cargo-mutants does not test it either";
const NO_ENSURES: &str = "an exec fn inside verus! without ensures: neither cargo-mutants nor Verus \
     tests what it computes (give it an ensures clause, or move it out of verus!)";
const UNREAD: &str = "a verus! block Verus's parser cannot read, so its fns cannot be checked";
const GHOST: &str = "verus_keep_ghost outside cfg(verus_keep_ghost) and \
     cfg_attr(verus_keep_ghost, ..): it can give cargo code that Verus never sees";
const NO_FORBID: &str = "a target root without #![forbid(unsafe_code)]";
const OUTSIDE: &str = "a lib or bin target outside its package's src: cargo-mutants mutates it, \
     but gate-scan does not read it";

/// Lines of the raw identifiers in `tokens`, at any depth.
fn raw(tokens: TokenStream, found: &mut Vec<Finding>) {
    for t in tokens {
        match t {
            TokenTree::Ident(i) if i.to_string().starts_with("r#") => {
                found.push((i.span().start().line, RAW));
            }
            TokenTree::Group(g) => raw(g.stream(), found),
            _ => {}
        }
    }
}

/// True if `tokens` contain `ident`, at any depth.
fn names(tokens: TokenStream, ident: &str) -> bool {
    tokens.into_iter().any(|t| match t {
        TokenTree::Ident(i) => i == ident,
        TokenTree::Group(g) => names(g.stream(), ident),
        _ => false,
    })
}

/// True if `tokens` contain `ident =`, at any depth.
fn assigns(tokens: TokenStream, ident: &str) -> bool {
    let mut previous = false;
    for t in tokens {
        match t {
            TokenTree::Punct(p) if p.as_char() == '=' && previous => return true,
            TokenTree::Group(g) if assigns(g.stream(), ident) => return true,
            TokenTree::Ident(i) => {
                previous = i == ident;
                continue;
            }
            _ => {}
        }
        previous = false;
    }
    false
}

/// True if `name(args)` is an attribute that only adds something for Verus:
/// `cfg(verus_keep_ghost)`, or `cfg_attr(verus_keep_ghost, ..)` with no `cfg`
/// in what it adds.
fn ghost_only(name: &str, args: TokenStream) -> bool {
    let args: Vec<_> = args.into_iter().collect();
    let flag = |t: &TokenTree| matches!(t, TokenTree::Ident(i) if i == FLAG);
    match (name, &args[..]) {
        ("cfg", [only]) => flag(only),
        ("cfg_attr", [first, TokenTree::Punct(comma), added @ ..]) => {
            flag(first) && comma.as_char() == ',' && !names(added.iter().cloned().collect(), "cfg")
        }
        _ => false,
    }
}

/// `import` is true on `use verus_builtin_macros::verus;`, the one item that
/// may be built for cargo alone.
fn attribute(attr: &Attribute, import: bool) -> Option<&'static str> {
    let path = attr.path();
    let last = path.segments.last()?;
    if last.ident == "test" && path.segments.len() > 1 {
        return Some(QUALIFIED_TEST);
    }
    let tokens = match &attr.meta {
        syn::Meta::List(list) => list.tokens.clone(),
        _ => TokenStream::new(),
    };
    if path.segments.iter().any(|s| s.ident == "mutants") || names(tokens.clone(), "mutants") {
        return Some(MUTANTS);
    }
    if path.is_ident("path") || assigns(tokens.clone(), "path") {
        return Some(PATH);
    }
    let trusted = |h: &&str| path.segments.iter().any(|s| s.ident == h) || names(tokens.clone(), h);
    if HOLES.iter().any(trusted) {
        return Some(HOLE);
    }
    let adds = path
        .get_ident()
        .is_some_and(|name| ghost_only(&name.to_string(), tokens.clone()));
    if names(tokens, FLAG) && !adds && !import {
        return Some(GHOST);
    }
    None
}

struct Scan<'f> {
    /// The file's path from the workspace root.
    file: &'f str,
    found: Vec<Finding>,
    /// True inside `use verus_builtin_macros::verus;`.
    import: bool,
}

/// True if `mac` is an `include!`.
fn includes(mac: &Macro) -> bool {
    mac.path
        .segments
        .last()
        .is_some_and(|s| s.ident == "include")
}

/// True if `before` ends with `verus !`.
fn verus_call(before: &[TokenTree]) -> bool {
    matches!(before, [.., TokenTree::Ident(id), TokenTree::Punct(bang)]
        if id == "verus" && bang.as_char() == '!')
}

/// The bodies of the outermost `verus! { .. }` calls in `tokens`.
fn blocks(tokens: TokenStream, out: &mut Vec<TokenStream>) {
    let tokens: Vec<_> = tokens.into_iter().collect();
    for (i, t) in tokens.iter().enumerate() {
        let TokenTree::Group(g) = t else { continue };
        if verus_call(&tokens[..i]) {
            out.push(g.stream());
        } else {
            blocks(g.stream(), out);
        }
    }
}

/// `tokens` without `macro_rules!` metavariable syntax, so that a parser can
/// read a macro body: `$x` becomes `x`, and `$( .. ) sep *` becomes its
/// contents once.
fn plain(tokens: TokenStream) -> TokenStream {
    let mut out = TokenStream::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(t) = tokens.next() {
        match t {
            TokenTree::Punct(p) if p.as_char() == '$' => {
                let Some(TokenTree::Group(g)) = tokens.peek() else {
                    continue;
                };
                out.extend(plain(g.stream()));
                tokens.next();
                // The separator, if there is one, then `*`, `+` or `?`.
                while let Some(TokenTree::Punct(p)) = tokens.next() {
                    if "*+?".contains(p.as_char()) {
                        break;
                    }
                }
            }
            TokenTree::Group(g) => {
                let mut copy = Group::new(g.delimiter(), plain(g.stream()));
                copy.set_span(g.span());
                out.extend([TokenTree::Group(copy)]);
            }
            t => out.extend([t]),
        }
    }
    out
}

/// Flags the exec fns without a contract in parsed `verus!` code.
struct Contracts<'f>(&'f mut Vec<Finding>);

impl<'ast> verus_syn::visit::Visit<'ast> for Contracts<'_> {
    fn visit_signature(&mut self, sig: &'ast verus_syn::Signature) {
        let exec = matches!(sig.mode, FnMode::Exec(_) | FnMode::Default);
        if exec && sig.spec.ensures.is_none() && sig.spec.returns.is_none() {
            self.0.push((sig.fn_token.span.start().line, NO_ENSURES));
        }
        verus_syn::visit::visit_signature(self, sig);
    }
}

impl Scan<'_> {
    /// A macro in item, impl or trait position. `include!` is flagged by
    /// `visit_macro`, in every position.
    fn invocation(&mut self, mac: &Macro) {
        let name = mac.path.segments.last();
        if !includes(mac) && name.is_none_or(|s| allowed(&s.ident).is_none()) {
            self.found.push((mac.bang_token.span.start().line, MACRO));
        }
    }

    /// A `verus!` block: its words, then its fns.
    fn verus(&mut self, block: TokenStream) {
        self.words(block.clone(), false);
        self.contracts(block);
    }

    /// Flags [`HOLES`], and `verus_keep_ghost` unless `ghost`: that is,
    /// outside an attribute that only adds something for Verus.
    fn words(&mut self, tokens: TokenStream, ghost: bool) {
        for t in tokens {
            match t {
                TokenTree::Ident(id) => {
                    if HOLES.iter().any(|h| id == h) {
                        self.found.push((id.span().start().line, HOLE));
                    }
                    if id == FLAG && !ghost {
                        self.found.push((id.span().start().line, GHOST));
                    }
                }
                TokenTree::Group(g) => {
                    let inner: Vec<_> = g.stream().into_iter().collect();
                    let adds = match &inner[..] {
                        [TokenTree::Ident(name), TokenTree::Group(args)] => {
                            g.delimiter() == Delimiter::Bracket
                                && ghost_only(&name.to_string(), args.stream())
                        }
                        _ => false,
                    };
                    self.words(g.stream(), ghost || adds);
                }
                _ => {}
            }
        }
    }

    /// Flags the exec fns without a contract in a `verus!` block, and in the
    /// `verus!` blocks inside it, which the parser keeps as unread macros.
    fn contracts(&mut self, block: TokenStream) {
        match verus_syn::parse2::<verus_syn::File>(plain(block.clone())) {
            Ok(file) => Contracts(&mut self.found).visit_file(&file),
            Err(e) => self.found.push((e.span().start().line, UNREAD)),
        }
        let mut inner = Vec::new();
        blocks(block, &mut inner);
        for block in inner {
            self.contracts(block);
        }
    }
}

impl<'ast> Visit<'ast> for Scan<'_> {
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        if let Some(what) = attribute(attr, self.import) {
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
        if includes(mac) {
            self.found.push((mac.bang_token.span.start().line, INCLUDE));
        }
        if mac.path.segments.last().is_some_and(|s| s.ident == "verus") {
            self.verus(mac.tokens.clone());
        } else {
            let mut inner = Vec::new();
            blocks(mac.tokens.clone(), &mut inner);
            for block in inner {
                self.verus(block);
            }
        }
        syn::visit::visit_macro(self, mac);
    }

    fn visit_item_macro(&mut self, item: &'ast ItemMacro) {
        self.invocation(&item.mac);
        if let Some(ident) = &item.ident {
            match allowed(ident) {
                None => self.found.push((ident.span().start().line, LOCAL)),
                Some(home) if home != Some(self.file) => {
                    self.found.push((ident.span().start().line, ALIAS));
                }
                Some(_) => {}
            }
        }
        syn::visit::visit_item_macro(self, item);
    }

    fn visit_impl_item_macro(&mut self, item: &'ast ImplItemMacro) {
        self.invocation(&item.mac);
        syn::visit::visit_impl_item_macro(self, item);
    }

    fn visit_trait_item_macro(&mut self, item: &'ast TraitItemMacro) {
        self.invocation(&item.mac);
        syn::visit::visit_trait_item_macro(self, item);
    }

    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        self.import = matches!(&item.tree, UseTree::Path(from)
            if from.ident == "verus_builtin_macros"
                && matches!(&*from.tree, UseTree::Name(name) if name.ident == "verus"));
        syn::visit::visit_item_use(self, item);
        self.import = false;
    }

    fn visit_use_rename(&mut self, rename: &'ast UseRename) {
        if allowed(&rename.rename).is_some() || allowed(&rename.ident).is_some() {
            self.found.push((rename.rename.span().start().line, ALIAS));
        }
        if rename.ident == "include" {
            self.found.push((rename.ident.span().start().line, INCLUDE));
        }
        syn::visit::visit_use_rename(self, rename);
    }
}

/// True if the file opens with `#![forbid(unsafe_code)]`.
fn forbids_unsafe(file: &syn::File) -> bool {
    // `syn::File::attrs` holds only the inner attributes.
    file.attrs.iter().any(|a| {
        a.path().is_ident("forbid")
            && a.meta
                .require_list()
                .is_ok_and(|l| names(l.tokens.clone(), "unsafe_code"))
    })
}

/// Problems in one source file, or the parse error. A target root must also
/// forbid unsafe code.
fn scan(source: &str, file: &str, root: bool) -> Result<Vec<Finding>, syn::Error> {
    let tree = syn::parse_file(source)?;
    let mut scan = Scan {
        file,
        found: Vec::new(),
        import: false,
    };
    if root && !forbids_unsafe(&tree) {
        scan.found.push((1, NO_FORBID));
    }
    raw(syn::parse_str(source)?, &mut scan.found);
    scan.visit_file(&tree);
    scan.found.sort_unstable();
    Ok(scan.found)
}

/// A workspace package: its manifest and the roots of the targets
/// cargo-mutants mutates.
struct Package {
    manifest: PathBuf,
    roots: Vec<PathBuf>,
}

impl Package {
    fn src(&self) -> PathBuf {
        self.manifest.with_file_name("src")
    }
}

fn metadata(root: &Path) -> Result<Value, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = Command::new(cargo)
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .arg("--manifest-path")
        .arg(root.join("Cargo.toml"))
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))
}

fn packages(metadata: &Value) -> Option<Vec<Package>> {
    let mutated = |target: &&Value| {
        target["kind"]
            .as_array()
            .is_some_and(|k| k.iter().any(|k| KINDS.iter().any(|m| k == m)))
    };
    metadata["packages"]
        .as_array()?
        .iter()
        .map(|p| {
            let roots = p["targets"].as_array()?.iter().filter(mutated);
            Some(Package {
                manifest: PathBuf::from(p["manifest_path"].as_str()?),
                roots: roots
                    .map(|t| t["src_path"].as_str().map(PathBuf::from))
                    .collect::<Option<_>>()?,
            })
        })
        .collect()
}

/// Every `.rs` file under `dir`. A directory reached twice, through a
/// symlink, is read once.
fn sources(dir: &Path, out: &mut BTreeSet<PathBuf>) -> std::io::Result<()> {
    let mut stack = vec![dir.to_path_buf()];
    let mut seen = BTreeSet::new();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            if !seen.insert(path.canonicalize()?) {
                continue;
            }
            for entry in fs::read_dir(&path)? {
                stack.push(entry?.path());
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.insert(path);
        }
    }
    Ok(())
}

/// Prints a GitHub error per problem; returns how many files were read and
/// how many problems were found.
fn run(root: &Path) -> Result<(usize, usize), String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let packages = packages(&metadata(&root)?).ok_or("cargo metadata: unexpected shape")?;
    let shown = |path: &Path| {
        path.strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string()
    };
    let mut problems = 0;
    let mut files = BTreeSet::new();
    let mut roots = BTreeSet::new();
    for package in &packages {
        let src = package.src();
        for target in &package.roots {
            match (target.canonicalize(), src.canonicalize()) {
                (Ok(target), Ok(src)) if target.starts_with(&src) => {
                    roots.insert(target);
                }
                _ => {
                    let manifest = shown(&package.manifest);
                    println!(
                        "::error file={manifest},line=1::{OUTSIDE}: {}",
                        shown(target)
                    );
                    problems += 1;
                }
            }
        }
        sources(&src, &mut files).map_err(|e| format!("{}: {e}", src.display()))?;
    }
    for path in &files {
        let file = shown(path);
        let source = fs::read_to_string(path).map_err(|e| format!("{file}: {e}"))?;
        let root = path.canonicalize().is_ok_and(|p| roots.contains(&p));
        match scan(&source, &file, root) {
            Ok(found) => {
                for (line, what) in found {
                    println!("::error file={file},line={line}::{what}");
                    problems += 1;
                }
            }
            Err(e) => {
                let line = e.span().start().line;
                println!("::error file={file},line={line}::cannot parse: {e}");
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
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(source: &str) -> Vec<Finding> {
        scan(source, "a.rs", false).unwrap()
    }

    #[test]
    fn test_code_and_prose_pass() {
        let source = r#"
            /// Never unsafe; cargo-mutants checks this, rustfmt keeps it.
            pub fn f(x: u8) -> u8 { x + 1 } // mutants::skip in a comment
            pub const S: &str = "unsafe mutants::skip #[diagnostic::test] path";
            #[cfg(test)]
            mod tests {
                #[test]
                fn t() { assert_eq!(super::f(1), 2); }
            }
            #[cfg(not(test))]
            #[doc = "mutants"]
            #[cfg_attr(verus_keep_ghost, verifier::opaque)]
            pub fn g() -> &'static str { include_str!("lib.rs") }
            verus! { pub fn h() -> (r: u8) ensures r == 1 { 1 } spec fn s() -> u8 { 1 } }
            unit_atoms! { Watad { } }
            pub fn k() -> Vec<u8> { vec![keep!(1)] }
            use std::path::Path as P;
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
#[cfg_attr(windows, mutants::skip)]
pub fn d() -> u8 { 1 }
#[cfg_attr(unix, cfg_attr(windows, mutants::skip))]
pub fn e() -> u8 { 1 }
pub unsafe fn f() -> u8 { 1 }
include!(\"other.rs\");
impl S { pub unsafe fn g(&self) {} }
#[path = \"../hidden.rs\"] mod hidden;
#[cfg_attr(unix, cfg_attr(all(), path = \"x.rs\"))] mod x;
keep! { pub fn h() -> u8 { 1 } }
impl S { keep! { fn i() {} } }
trait T { keep! { fn j() {} } }
use std::include as verus;
macro_rules! foot_indices { () => {} }
#[r#path = \"x.rs\"] mod x2;
#[cfg_attr(unix, r#path = \"x.rs\")] mod y;
use keep as r#verus;
macro_rules! keep { ($($t:tt)*) => { $($t)* } }
const _: () = { keep! { impl S {} } };
fn k() { include!(\"x.rs\"); let _ = include!(\"y.rs\"); }
";
        assert_eq!(
            lines(source),
            [
                (1, QUALIFIED_TEST),
                (3, QUALIFIED_TEST),
                (6, MUTANTS),
                (8, MUTANTS),
                (10, MUTANTS),
                (12, UNSAFE),
                (13, INCLUDE),
                (14, UNSAFE),
                (15, PATH),
                (16, PATH),
                (17, MACRO),
                (18, MACRO),
                (19, MACRO),
                (20, ALIAS),
                (20, INCLUDE),
                (21, ALIAS),
                (22, RAW),
                (23, RAW),
                (24, RAW),
                (25, LOCAL),
                (27, INCLUDE),
                (27, INCLUDE),
            ]
        );
    }

    #[test]
    fn an_exec_fn_in_verus_needs_a_contract() {
        let source = "\
verus! {
pub open spec fn s(x: u8) -> u8 { x } pub open spec(checked) fn c(x: u8) -> u8 { x }
pub proof fn p() ensures true {}
broadcast proof fn q() ensures true {}
pub fn bad(x: u8) -> u8 { x }
pub fn ok(x: u8) -> (r: u8) ensures r == x { x }
pub(crate) proof fn lemma(x: u8) {}
exec fn loud(x: u8) -> u8 { x }
pub fn ret(x: u8) -> (r: u8) returns x { x }
type F = fn(u8) -> u8;
impl S { proof fn lemma() {} fn inner() {} }
trait T { proof fn a(); fn b(); fn c() ensures true; }
fn returns(x: u8) -> u8 { x }
fn life<'ensures>(x: &'ensures u8) -> u8 { *x }
fn high<F: Fn(u8) -> u8>(f: F, x: u8) -> u8 requires forall|y: u8| f.ensures((x,), y) ==> y < 9 { f(x) }
fn path() -> ensures::T { ensures::T }
fn outer() ensures true { fn local() {} }
fn host() ensures true { verus! { fn deep() {} } }
}
pub fn plain() -> u8 { verus! { fn hidden() -> u8 { 1 } } hidden() }
macro_rules! m { ($n:ident) => { verus! { fn $n() {} } } }
macro_rules! n { ($($v:ident => $e:expr),*) => { verus! { fn fine(x: u8) -> (r: u8) ensures r == x { match x { $($v => $e,)* } } } other! { fn plain() {} } } }
";
        assert_eq!(
            lines(source),
            [
                (5, NO_ENSURES),
                (8, NO_ENSURES),
                (11, NO_ENSURES),
                (12, NO_ENSURES),
                (13, NO_ENSURES),
                (14, NO_ENSURES),
                (15, NO_ENSURES),
                (16, NO_ENSURES),
                (17, NO_ENSURES),
                (18, NO_ENSURES),
                (20, NO_ENSURES),
                (21, LOCAL),
                (21, NO_ENSURES),
                (22, LOCAL),
            ]
        );
    }

    #[test]
    fn nothing_in_verus_may_be_taken_on_trust() {
        for source in [
            "verus! { #[verifier::external] fn f() ensures true {} }",
            "verus! { #[verifier::external_body] fn f() ensures true {} }",
            "verus! { #[verifier::external_derive] struct S; }",
            "verus! { #[verifier::external_fn_specification] fn f() ensures true {} }",
            "verus! { #[verifier::external_type_specification] struct S(u8); }",
            "verus! { #[verifier::external_trait_specification] trait T {} }",
            "verus! { #[verifier::external_trait_extension(A via B)] trait T {} }",
            "verus! { pub assume_specification[ f ](x: u8) -> u8; }",
            "verus! { #[verifier::assume_termination] fn f() ensures true {} }",
            "verus! { #[verifier::exec_allows_no_decreases_clause] fn f() ensures true {} }",
            "verus! { axiom fn a() ensures true; }",
            "verus! { proof fn p() { admit(); } }",
            "verus! { proof fn p() { assume(false); } }",
            "#[verifier::external_body] fn f() {}",
            "#[verifier(external)] fn f() {}",
            "#[cfg_attr(verus_keep_ghost, verifier::external)] mod m;",
        ] {
            assert_eq!(lines(source), [(1, HOLE)], "{source}");
        }
    }

    #[test]
    fn verus_keep_ghost_may_only_add_code_for_verus() {
        let adds = "\
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg_attr(verus_keep_ghost, derive(Structural))]
pub struct S;
verus! {
#[cfg(verus_keep_ghost)]
pub struct Ghostly { pub x: u8 }
#[cfg_attr(verus_keep_ghost, verifier::opaque)]
pub open spec fn s() -> bool { true }
}
";
        assert_eq!(lines(adds), []);
        let hides = "\
#[cfg(not(verus_keep_ghost))] pub fn shipped() -> u8 { 0 }
#[cfg(not(verus_keep_ghost))] use other::verus;
#[cfg(not(verus_keep_ghost))] use verus_builtin_macros::other;
#[cfg_attr(verus_keep_ghost, cfg(any()))] pub fn gone() {}
#[cfg_attr(test, cfg_attr(verus_keep_ghost, inline))] pub fn odd() {}
#[cfg(any(verus_keep_ghost))] pub fn any() {}
use verus_builtin_macros::verus;
#[cfg(not(verus_keep_ghost))] pub fn after_the_import() {}
verus! {
#[cfg(not(verus_keep_ghost))] pub fn f() -> (r: u8) ensures r == 1 { 2 }
pub fn g() -> (r: bool) ensures r { cfg!(verus_keep_ghost) }
#[cfg_attr(verus_keep_ghost, cfg(any()))] pub fn h() ensures true {}
pub fn k() ensures true { keep(cfg(verus_keep_ghost)); }
}
";
        assert_eq!(
            lines(hides),
            [1, 2, 3, 4, 5, 6, 8, 10, 11, 12, 13].map(|line| (line, GHOST))
        );
    }

    #[test]
    fn a_verus_block_the_parser_cannot_read_is_flagged() {
        let source = "pub fn f() {}\nverus! { fn fn }";
        assert_eq!(lines(source), [(2, UNREAD)]);
    }

    #[test]
    fn a_table_macro_may_be_defined_only_in_its_home_file() {
        let source = "macro_rules! unit_atoms { () => {} }\nunit_atoms! {}";
        assert_eq!(scan(source, TYPES, false).unwrap(), []);
        assert_eq!(
            scan(source, "crates/lugha/src/lib.rs", false).unwrap(),
            [(1, ALIAS)]
        );
        let verus = "macro_rules! verus { ($($t:tt)*) => { $($t)* } }";
        assert_eq!(scan(verus, TYPES, false).unwrap(), [(1, ALIAS)]);
        let renamed = "use std::vec as unit_atoms;";
        assert_eq!(scan(renamed, TYPES, false).unwrap(), [(1, ALIAS)]);
        let hidden = "use verus_builtin_macros::verus as v;";
        assert_eq!(scan(hidden, TYPES, false).unwrap(), [(1, ALIAS)]);
    }

    #[test]
    fn path_must_be_assigned_to_count() {
        assert!(assigns("a = 1".parse().unwrap(), "a"));
        assert!(assigns("x, (y, a = 1)".parse().unwrap(), "a"));
        assert!(!assigns("a, = 1".parse().unwrap(), "a"));
        assert!(!assigns("a b = 1".parse().unwrap(), "a"));
        assert!(!assigns("a".parse().unwrap(), "a"));
    }

    #[test]
    fn a_target_root_must_forbid_unsafe_code() {
        let bare = "pub fn f() {}";
        assert_eq!(scan(bare, "a.rs", true).unwrap(), [(1, NO_FORBID)]);
        assert_eq!(scan(bare, "a.rs", false).unwrap(), []);
        for weak in [
            "#![deny(unsafe_code)]",
            "#![forbid(missing_docs)]",
            "#![forbid]",
            "#[forbid(unsafe_code)] pub fn g() {}",
        ] {
            assert_eq!(
                scan(weak, "a.rs", true).unwrap(),
                [(1, NO_FORBID)],
                "{weak}"
            );
        }
        let strong = "//! Doc.\n#![forbid(missing_docs, unsafe_code)]\npub fn f() {}";
        assert_eq!(scan(strong, "a.rs", true).unwrap(), []);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_loop_is_read_once() {
        let dir = std::env::temp_dir().join(format!("gate-scan-loop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(dir.join("a/m.rs"), "").unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("a/back")).unwrap();
        let mut files = BTreeSet::new();
        sources(&dir, &mut files).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(files, BTreeSet::from([dir.join("a/m.rs")]));
    }

    #[test]
    fn unparsable_source_is_an_error() {
        assert!(scan("pub fn (", "a.rs", false).is_err());
    }

    #[test]
    fn the_workspace_targets_are_found_and_clean() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let packages = packages(&metadata(&root).unwrap()).unwrap();
        let names: Vec<_> = packages.iter().map(|p| p.src()).collect();
        assert!(names.contains(&root.canonicalize().unwrap().join("tools/gate-scan/src")));
        let mut files = BTreeSet::new();
        for p in &packages {
            sources(&p.src(), &mut files).unwrap();
        }
        assert_eq!(run(&root).unwrap(), (files.len(), 0));
    }
}
