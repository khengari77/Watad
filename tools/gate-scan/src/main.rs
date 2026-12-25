//! Flags library and binary code that cargo-mutants 27.1.0 would leave out
//! without saying so.
//!
//! cargo-mutants starts at the lib and bin targets of every workspace package,
//! as `cargo metadata` lists them, and follows `mod` declarations. This tool
//! reads the same targets. It requires each one to sit under its package's
//! `src` and to carry `#![forbid(unsafe_code)]`, and it rejects every `path`
//! attribute, also inside a macro's arguments. Without one, a module file
//! lives under its parent's directory, so every file cargo-mutants visits is
//! under some package's `src`. This tool scans every `.rs` file there.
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
//! position. A macro's arguments are searched, at any depth, for what would
//! bring in code no tool reads: `include!` or `include` renamed, a `path`
//! attribute, a `mod x;` and a `macro_rules!` (see [`smuggled`]). What is left
//! are std and dependency macros in statement or expression position, such as
//! `assert!` or `vec!`: cargo-mutants does not mutate their arguments.
//!
//! cargo-mutants leaves `verus!` code to the Verus job, which holds an exec fn
//! only to its `ensures` clause. So every `verus!` block, in any position and
//! also in a `macro_rules!` body, is read with Verus's own parser, and every
//! exec fn in it must have an `ensures` or `returns` clause. The check is that
//! the clause is there, not that it says enough. No word in the block, and no
//! attribute in the file, may mark code Verus takes on trust: see [`HOLES`].
//! Inside `verus!`, a macro in item, impl or trait position is rejected:
//! neither tool would read what it brings in. The crate that defines `verus!`
//! has other macros that wrap code the same way, so it may be named only in
//! [`VERUS_IMPORT`].
//!
//! `verus!` may appear only in the crates the Verus job verifies ([`PROVED`]).
//! The job reads their `src/lib.rs`, so they may have no other lib or bin
//! target. In those crates a condition could give cargo code that Verus never
//! sees, so the words of [`CONDITIONS`] may appear only in the forms
//! [`FORMS`], [`GHOST`] and [`IMPORT`] spell out. Every other use fails, in
//! any position, also as `cfg!` and in a macro body. [`GHOST`] and [`IMPORT`]
//! hold only as outer attributes (`#[..]`): an inner one (`#![..]`) covers its
//! whole module. [`GHOST`] holds only at module level, on
//! `use vstd::prelude::*;`, a `struct` or an `enum`.
//!
//! These rules read tokens and syntax. They do not resolve names or expand
//! macros, so they catch mistakes and the direct ways around the two tools;
//! they do not prove that cargo and Verus build the same program.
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
    Attribute, ImplItemMacro, ItemMacro, Macro, Signature, TraitItemMacro, UseRename, visit::Visit,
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
/// axioms, `admit()` and `assume(..)`, `#[automatically_derived]` (Verus skips
/// the impl it marks), `verus::internal(..)`, and `assume_new`, which makes a
/// ghost or tracked value from nothing. They are rejected anywhere in a
/// `verus!` block and in every attribute.
const HOLES: [&str; 17] = [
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
    "assume_new",
    "assume_new_fallback",
    "automatically_derived",
    "internal",
];

/// The `src` trees of the crates the Verus job verifies, as
/// `formal/check-verus.py` lists them.
const PROVED: [&str; 3] = [
    "crates/types/src/",
    "crates/daira/src/",
    "crates/checker/src/",
];

/// Words a proved crate may use only inside [`FORMS`], [`GHOST`] and
/// [`IMPORT`]. `verus_keep_ghost` is the condition Verus builds with and
/// cargo does not. `env!` and `option_env!` read variables that cargo sets
/// and the Verus job does not.
const CONDITIONS: [&str; 6] = [
    "cfg",
    "cfg_attr",
    "cfg_select",
    "env",
    "option_env",
    "verus_keep_ghost",
];

/// The attributes with a condition that a proved crate may use anywhere, as
/// [`spelled`] writes them. None can remove or replace code under Verus.
const FORMS: [&str; 5] = [
    "cfg ( test )",
    "cfg_attr ( not ( test ) , no_std )",
    "cfg_attr ( verus_keep_ghost , derive ( Structural ) )",
    "cfg_attr ( verus_keep_ghost , verifier : : opaque )",
    "cfg_attr ( verus_keep_ghost , verifier : : rlimit ( # ) )",
];

/// Allowed as an outer attribute at module level (the top of a file, or of a
/// `mod` or `verus!` body there) on [`PRELUDE`] and on an item that opens
/// with one of [`GHOST_ITEMS`] and holds no block ([`blockless`]): a type
/// that only Verus sees. In a fn body a block-scope item would shadow the
/// module-level name shipped code calls, and any other import could bring in
/// a trait whose method wins over the one cargo calls.
const GHOST: &str = "cfg ( verus_keep_ghost )";
const GHOST_ITEMS: [&str; 2] = ["struct", "enum"];
const PRELUDE: &str = "use vstd : : prelude : : * ;";

/// Allowed as an outer attribute on [`VERUS_IMPORT`] alone: Verus has
/// `verus!` built in, so only cargo needs the import.
const IMPORT: &str = "cfg ( not ( verus_keep_ghost ) )";
const VERUS_IMPORT: &str = "use verus_builtin_macros : : verus ;";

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
const ALIAS: &str = "an import that renames a macro to or from a name in gate-scan's MACROS, \
     or a macro of such a name defined outside the file MACROS names";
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
const CONDITION: &str = "a word from gate-scan's CONDITIONS outside the forms it allows in a \
     crate Verus verifies: a condition can give cargo code that Verus never sees \
     (see FORMS, GHOST and IMPORT in gate-scan)";
const UNPROVED: &str = "verus! outside the crates the Verus job verifies (gate-scan's PROVED): \
     nothing would check it";
const SECOND: &str = "a lib or bin target other than src/lib.rs in a crate Verus verifies: \
     the Verus job does not read it";
const BUILTIN: &str = "verus_builtin_macros named outside `use verus_builtin_macros::verus;`: \
     its other macros wrap code that nothing would check";
const INNER: &str = "a macro in item position inside verus!: \
     neither cargo-mutants nor gate-scan reads what it brings in";
const MOD: &str = "a mod without a body inside a macro: neither cargo-mutants nor gate-scan \
     reads the file it brings in";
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

/// `tokens` as text: one space between tokens, every punctuation character
/// on its own, and `#` for a literal.
fn spelled(tokens: impl IntoIterator<Item = TokenTree>) -> String {
    let mut out = Vec::new();
    for t in tokens {
        out.push(match t {
            TokenTree::Group(g) => format!("( {} )", spelled(g.stream())),
            TokenTree::Literal(_) => "#".to_string(),
            t => t.to_string(),
        });
    }
    out.join(" ")
}

/// The word that opens the item starting at `tokens`, after its attributes
/// and a `pub`.
fn keyword(mut tokens: &[TokenTree]) -> Option<String> {
    loop {
        tokens = match tokens {
            [TokenTree::Punct(p), TokenTree::Group(_), rest @ ..] if p.as_char() == '#' => rest,
            [TokenTree::Ident(i), rest @ ..] if i == "pub" => rest,
            [TokenTree::Ident(i), ..] => return Some(i.to_string()),
            _ => return None,
        }
    }
}

/// If `before` ends where an attribute's brackets start, whether the
/// attribute is inner: `Some(false)` after `#`, `Some(true)` after `# !`.
fn opens_attribute(before: &[TokenTree]) -> Option<bool> {
    let (before, inner) = match before {
        [rest @ .., TokenTree::Punct(bang)] if bang.as_char() == '!' => (rest, true),
        _ => (before, false),
    };
    matches!(before.last(), Some(TokenTree::Punct(p)) if p.as_char() == '#').then_some(inner)
}

/// True if `tokens` hold a `{ .. }` group, at any depth.
fn braced(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|t| match t {
        TokenTree::Group(g) => g.delimiter() == Delimiter::Brace || braced(g.stream()),
        _ => false,
    })
}

/// True if the struct or enum that starts `after` holds no block (no
/// `{ .. }` but its body and its variants' bodies) and ends with that body
/// or a `;`. An item in a block, such as an array length, a discriminant or
/// a const argument, is still a crate item, and an `impl` there is global:
/// under [`GHOST`] it would give Verus a method that shipped code does not
/// have. The body is the first `{ .. }` outside every `<..>`, which also
/// holds after a `where` clause's trailing comma; one inside `<..>` is a
/// const argument or default.
fn blockless(after: &[TokenTree]) -> bool {
    let mut depth = 0;
    for (i, t) in after.iter().enumerate() {
        let arrow = matches!(&after[..i], [.., TokenTree::Punct(m)] if m.as_char() == '-');
        match t {
            TokenTree::Punct(p) if p.as_char() == ';' => return true,
            TokenTree::Punct(p) if p.as_char() == '<' => depth += 1,
            TokenTree::Punct(p) if p.as_char() == '>' && !arrow => depth -= 1,
            TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
                return depth == 0 && bodies(g.stream());
            }
            TokenTree::Group(g) if braced(g.stream()) => return false,
            _ => {}
        }
    }
    false
}

/// True if `body`, a struct's or enum's, holds no `{ .. }` but a variant's
/// own body, right after its name, and nothing braced inside that.
fn bodies(body: TokenStream) -> bool {
    let body: Vec<_> = body.into_iter().collect();
    body.iter().enumerate().all(|(i, t)| match t {
        TokenTree::Group(g) if g.delimiter() == Delimiter::Brace => {
            let variant = match &body[..i] {
                [TokenTree::Ident(_)] => true,
                [.., TokenTree::Punct(p), TokenTree::Ident(_)] => p.as_char() == ',',
                [.., TokenTree::Group(a), TokenTree::Ident(_)] => {
                    a.delimiter() == Delimiter::Bracket
                }
                _ => false,
            };
            variant && !braced(g.stream())
        }
        TokenTree::Group(g) => !braced(g.stream()),
        _ => true,
    })
}

/// True if `attr`, the bracketed part of an attribute, is a condition a
/// proved crate may put before `after`. `module` is true at module level.
/// An inner attribute covers the whole enclosing module, not the item after
/// it, so it may only be one of [`FORMS`].
fn permitted(attr: &Group, after: &[TokenTree], module: bool, inner: bool) -> bool {
    let form = spelled(attr.stream());
    let import = spelled(after.iter().take(6).cloned());
    let ghost = spelled(after.iter().take(9).cloned()) == PRELUDE
        || (keyword(after).is_some_and(|k| GHOST_ITEMS.iter().any(|g| k == *g))
            && blockless(after));
    FORMS.iter().any(|f| form == *f)
        || (!inner && module && form == GHOST && ghost)
        || (!inner && form == IMPORT && import == VERUS_IMPORT)
}

/// True if the group after `before` is a module body: `mod x { .. }` or
/// `verus! { .. }`.
fn module_body(before: &[TokenTree]) -> bool {
    verus_call(before)
        || matches!(before, [.., TokenTree::Ident(m), TokenTree::Ident(_)] if m == "mod")
}

/// Flags every one of [`CONDITIONS`] in `tokens`, at any depth, that is not
/// inside a [`permitted`] attribute. `module` is true if `tokens` are at
/// module level.
fn conditions(tokens: TokenStream, module: bool, found: &mut Vec<Finding>) {
    let tokens: Vec<_> = tokens.into_iter().collect();
    for (i, t) in tokens.iter().enumerate() {
        match t {
            TokenTree::Ident(id) if CONDITIONS.iter().any(|c| id == c) => {
                found.push((id.span().start().line, CONDITION));
            }
            TokenTree::Group(g)
                if g.delimiter() == Delimiter::Bracket
                    && opens_attribute(&tokens[..i])
                        .is_some_and(|inner| permitted(g, &tokens[i + 1..], module, inner)) => {}
            TokenTree::Group(g) => {
                let inner = module && module_body(&tokens[..i]);
                conditions(g.stream(), inner, found);
            }
            _ => {}
        }
    }
}

/// Flags `verus_builtin_macros`, at any depth, outside [`VERUS_IMPORT`].
fn builtins(tokens: TokenStream, found: &mut Vec<Finding>) {
    let tokens: Vec<_> = tokens.into_iter().collect();
    for (i, t) in tokens.iter().enumerate() {
        match t {
            TokenTree::Ident(id) if id == "verus_builtin_macros" => {
                let from = tokens[i.saturating_sub(1)..].iter().take(6);
                if spelled(from.cloned()) != VERUS_IMPORT {
                    found.push((id.span().start().line, BUILTIN));
                }
            }
            TokenTree::Group(g) => builtins(g.stream(), found),
            _ => {}
        }
    }
}

/// Flags, at any depth in a macro's arguments, what would bring in code that
/// no tool reads: `include!` and `include` renamed, a bracket group that
/// assigns `path` (an attribute's), `mod x;`, and a `macro_rules!`, which
/// could call a macro whose name it is passed.
fn smuggled(tokens: TokenStream, found: &mut Vec<Finding>) {
    let tokens: Vec<_> = tokens.into_iter().collect();
    for (i, t) in tokens.iter().enumerate() {
        let rest = &tokens[i + 1..];
        let what = match (t, rest) {
            (TokenTree::Ident(id), [TokenTree::Punct(p), ..])
                if id == "include" && p.as_char() == '!' =>
            {
                INCLUDE
            }
            (TokenTree::Ident(id), [TokenTree::Ident(word), ..])
                if id == "include" && word == "as" =>
            {
                INCLUDE
            }
            (TokenTree::Ident(id), [TokenTree::Ident(_), TokenTree::Punct(p), ..])
                if id == "mod" && p.as_char() == ';' =>
            {
                MOD
            }
            (TokenTree::Ident(id), [TokenTree::Punct(p), ..])
                if id == "macro_rules" && p.as_char() == '!' =>
            {
                LOCAL
            }
            (TokenTree::Group(g), _) => {
                if g.delimiter() == Delimiter::Bracket && assigns(g.stream(), "path") {
                    found.push((g.span().start().line, PATH));
                }
                smuggled(g.stream(), found);
                continue;
            }
            _ => continue,
        };
        found.push((t.span().start().line, what));
    }
}

fn attribute(attr: &Attribute) -> Option<&'static str> {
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
    None
}

struct Scan<'f> {
    /// The file's path from the workspace root.
    file: &'f str,
    found: Vec<Finding>,
    /// True in a crate the Verus job verifies.
    proved: bool,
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

    fn visit_item_macro(&mut self, item: &'ast verus_syn::ItemMacro) {
        self.0.push((item.mac.bang_token.span.start().line, INNER));
    }

    fn visit_impl_item_macro(&mut self, item: &'ast verus_syn::ImplItemMacro) {
        self.0.push((item.mac.bang_token.span.start().line, INNER));
    }

    fn visit_trait_item_macro(&mut self, item: &'ast verus_syn::TraitItemMacro) {
        self.0.push((item.mac.bang_token.span.start().line, INNER));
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
        self.words(block.clone());
        self.contracts(block);
    }

    /// Flags [`HOLES`], at any depth.
    fn words(&mut self, tokens: TokenStream) {
        for t in tokens {
            match t {
                TokenTree::Ident(id) if HOLES.iter().any(|h| id == h) => {
                    self.found.push((id.span().start().line, HOLE));
                }
                TokenTree::Group(g) => self.words(g.stream()),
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
        if includes(mac) {
            self.found.push((mac.bang_token.span.start().line, INCLUDE));
        }
        smuggled(mac.tokens.clone(), &mut self.found);
        let mut inner = Vec::new();
        if mac.path.segments.last().is_some_and(|s| s.ident == "verus") {
            inner.push(mac.tokens.clone());
        } else {
            blocks(mac.tokens.clone(), &mut inner);
        }
        if !inner.is_empty() && !self.proved {
            self.found
                .push((mac.bang_token.span.start().line, UNPROVED));
        }
        for block in inner {
            self.verus(block);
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
/// forbid unsafe code and, in a crate Verus verifies, be its `src/lib.rs`.
fn scan(source: &str, file: &str, root: bool) -> Result<Vec<Finding>, syn::Error> {
    let tree = syn::parse_file(source)?;
    let mut scan = Scan {
        file,
        found: Vec::new(),
        proved: PROVED.iter().any(|src| file.starts_with(src)),
    };
    if root && !forbids_unsafe(&tree) {
        scan.found.push((1, NO_FORBID));
    }
    let tokens: TokenStream = syn::parse_str(source)?;
    raw(tokens.clone(), &mut scan.found);
    builtins(tokens.clone(), &mut scan.found);
    if scan.proved {
        if root && !file.ends_with("/src/lib.rs") {
            scan.found.push((1, SECOND));
        }
        conditions(tokens, true, &mut scan.found);
    }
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

    /// Scans `source` as a file of a crate Verus does not verify.
    fn lines(source: &str) -> Vec<Finding> {
        scan(source, "a.rs", false).unwrap()
    }

    /// Scans `source` as a file of a crate Verus verifies.
    fn proved(source: &str) -> Vec<Finding> {
        scan(source, "crates/checker/src/a.rs", false).unwrap()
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
            #[cfg(windows)]
            pub fn w() -> bool { cfg!(verus_keep_ghost) }
            unit_atoms! { Watad { } }
            pub fn k() -> Vec<u8> { vec![keep!(1)] }
            pub fn v() -> u8 { keep!(verus = { 1 }) }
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
pub fn h(x: u8) -> bool { matches!({ #[path = \"../h.rs\"] mod h; h::g(x) }, 2) }
pub fn k() { assert!({ #[path = \"../h.rs\"] mod h; h::ok() }); }
pub fn i() -> bool { matches!(include!(\"../e.rs\"), 2) }
verus! { pub fn f() -> (r: u8) ensures r == 1 { include!(\"../h.rs\") } }
pub fn l() { keep!({ #![cfg_attr(unix, path = \"d\")] mod m { } }); }
pub fn n() { keep!({ use std::include as inc; inc!(\"x.rs\") }); }
pub fn o() { keep!({ macro_rules! c { ($m:ident) => { $m!(\"x.rs\") } } c!(include) }); }
pub fn p() { keep!(keep!(std::include!(\"x.rs\"))); }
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
                (28, MOD),
                (28, PATH),
                (29, MOD),
                (29, PATH),
                (30, INCLUDE),
                (31, INCLUDE),
                (31, UNPROVED),
                (32, PATH),
                (33, INCLUDE),
                (34, LOCAL),
                (35, INCLUDE),
            ]
        );
    }

    #[test]
    fn macro_arguments_that_bring_nothing_in_pass() {
        let source = "\
pub fn f() -> u8 { keep!({ mod inline { } include_str!(\"x\"); include; let path = 1; path }) }
pub fn g() { keep!(#[doc = \"path\"] fn a() {}); keep!(f(path = 1)); keep!(mod; x;); }
pub fn h() { keep!(macro_rules; include = 1; [path]); }
pub fn i() { keep!(include path; path as u8; return path; mod n = 1); }
";
        assert_eq!(lines(source), []);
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
            proved(source),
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
            "verus! { proof fn p() { let tracked t = Tracked::<T>::assume_new(); } }",
            "verus! { proof fn p() { let ghost g = Ghost::assume_new_fallback(|| 1u8); } }",
            "verus! { #[automatically_derived] impl Eq for S {} }",
            "verus! { #[verus::internal(external_trait_blanket)] impl T for S {} }",
        ] {
            assert_eq!(proved(source), [(1, HOLE)], "{source}");
        }
        for source in [
            "#[verifier::external_body] fn f() {}",
            "#[verifier(external)] fn f() {}",
            "#[cfg_attr(verus_keep_ghost, verifier::external)] mod m;",
            "#[automatically_derived] impl Eq for S {}",
        ] {
            assert_eq!(lines(source), [(1, HOLE)], "{source}");
        }
    }

    #[test]
    fn verus_code_brings_nothing_in_unread() {
        let source = "\
verus! {
keep! { pub fn shipped(x: u8) -> u8 { x } }
impl S { keep! { fn i() {} } }
trait T { keep! { fn j() {} } }
mod gone;
mod here { fn bad() {} }
macro_rules! local { () => {} }
}
";
        assert_eq!(
            proved(source),
            [
                (2, INNER),
                (3, INNER),
                (4, INNER),
                (5, MOD),
                (6, NO_ENSURES),
                (7, INNER),
                (7, LOCAL),
            ]
        );
    }

    #[test]
    fn verus_belongs_in_the_crates_verus_verifies() {
        let source =
            "verus! { pub fn h() -> (r: u8) ensures r == 1 { 1 } spec fn s() -> u8 { 1 } }";
        assert_eq!(proved(source), []);
        assert_eq!(lines(source), [(1, UNPROVED)]);
        let nested = "pub fn f() { keep!(verus! { spec fn s() -> u8 { 1 } }); }";
        assert_eq!(proved(nested), []);
        assert_eq!(lines(nested), [(1, UNPROVED)]);
        // The Verus job reads its crates from this list.
        let script = include_str!("../../../formal/check-verus.py");
        for src in PROVED {
            let name = src.strip_prefix("crates/").unwrap();
            let name = name.strip_suffix("/src/").unwrap();
            assert!(script.contains(&format!("(\"{name}\", [")), "{name}");
        }
    }

    #[test]
    fn a_proved_crate_uses_conditions_only_in_the_listed_forms() {
        let listed = "\
#![cfg_attr(not(test), no_std)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg_attr(verus_keep_ghost, derive(Structural))]
pub struct S;
verus! {
#[cfg(verus_keep_ghost)]
/// Only Verus sees this.
#[derive(Clone)]
pub struct Ghostly { pub x: u8 }
#[cfg(verus_keep_ghost)] enum E { A }
mod inner {
    #[cfg(verus_keep_ghost)] use vstd::prelude::*;
    #[cfg(verus_keep_ghost)] pub struct G;
}
#[cfg_attr(verus_keep_ghost, verifier::opaque)]
pub open spec fn s() -> bool { true }
#[cfg_attr(verus_keep_ghost, verifier::rlimit(105))]
proof fn p() {}
}
#[cfg(verus_keep_ghost)]
pub enum F<T: Copy, const N: usize> where T: Clone { A { x: [T; N] }, #[doc = \"b\"] B(u8), #[doc = \"c\"] D { y: u8 }, C }
#[cfg(verus_keep_ghost)] struct P<const N: usize>([u8; N]);
#[cfg(verus_keep_ghost)] enum E2 { A, B { x: u8 } }
#[cfg(verus_keep_ghost)] struct H<X: Into<Vec<u8>>> { x: X }
#[cfg(verus_keep_ghost)]
pub struct R<T, F>
where
    T: Clone,
    F: Fn(T) -> T,
{
    pub x: T,
    pub f: F,
}
pub fn z() -> u8 { { 1 } }
#[cfg(test)]
mod tests { use super::*; }
mod tested { #![cfg(test)] }
";
        assert_eq!(proved(listed), []);
        // An inner attribute covers its whole module, not the item after it.
        let hidden = "#![cfg(not(verus_keep_ghost))]\nuse verus_builtin_macros::verus;";
        assert_eq!(proved(hidden), [(1, CONDITION), (1, CONDITION)]);
        let other = "\
#[cfg(not(verus_keep_ghost))] pub fn shipped() -> u8 { 0 }
#[cfg(not(verus_keep_ghost))] use other::verus;
#[cfg(not(verus_keep_ghost))] use verus_builtin_macros::other;
#[cfg(verus_keep_ghost)] pub fn twin() -> u8 { 1 }
#[cfg(verus_keep_ghost)] mod only;
#[cfg(verus_keep_ghost)] impl S {}
#[cfg_attr(verus_keep_ghost, test)] pub fn gone() {}
#[cfg_attr(verus_keep_ghost, derive(Structural), test)] pub struct Two;
#[cfg_attr(verus_keep_ghost, derive(Clone))] pub struct Other;
#[cfg_attr(verus_keep_ghost, path = \"proved.rs\")] mod imp;
#[cfg(not(verus_only))] pub fn sibling() {}
#[cfg(windows)] pub fn os() {}
#[cfg(windows)] struct W;
#[cfg(windows)] use verus_builtin_macros::verus;
#[cfg(any(test))] pub fn any() {}
pub fn body() -> bool { cfg!(verus_keep_ghost_body) }
#[cfg_attr(test, inline)] pub fn odd() {}
pub fn stmt() -> u8 { let x = 2; #[cfg(verus_keep_ghost)] let x = 1; x }
verus! {
#[cfg(not(verus_keep_ghost))] pub fn f() -> (r: u8) ensures r == 1 { 2 }
pub fn g() -> (r: bool) ensures r { cfg!(verus_keep_ghost) }
pub fn k() -> (r: u8) ensures r == 1 { let x: u8 = 2; #[cfg(verus_keep_ghost)] let x: u8 = 1; x }
}
verus! { #[cfg(verus_keep_ghost)] ![x] struct S; }
use verus_builtin_macros::verus;
#[cfg(not(verus_keep_ghost))] pub fn after_the_import() {}
pub fn clean() -> u8 { 1 }
#[cfg(verus_keep_ghost)] type T = u8;
#[cfg(verus_keep_ghost)] use crate::alt::Tr;
#[cfg(verus_keep_ghost)] use vstd::prelude::Tr;
pub fn a(t: T) -> u8 { #[cfg(verus_keep_ghost)] use crate::fake::g; g() }
pub fn b(x: u8) -> u8 { #[cfg(verus_keep_ghost)] type W = u16; x }
const _: () = { #[cfg(verus_keep_ghost)] struct C; };
pub fn c() { cfg(test); f(cfg(test)); let _ = [cfg(test)]; }
verus! {
#[cfg(verus_keep_ghost)] use crate::alt::Tr;
pub fn d() -> (r: u8) ensures r == 1 { #[cfg(verus_keep_ghost)] use crate::fake::g; g() }
}
pub fn e() { verus! { #[cfg(verus_keep_ghost)] struct V; } }
impl S { #[cfg(verus_keep_ghost)] fn i() {} }
mod m { #![cfg(verus_keep_ghost)] struct S; }
mod n { #![cfg(not(verus_keep_ghost))] use verus_builtin_macros::verus; }
verus! { #(cfg(verus_keep_ghost)) struct S; }
#[cfg(verus_keep_ghost)] struct L([u8; { impl S { fn m(&self) -> u8 { 1 } } 1 }]);
#[cfg(verus_keep_ghost)] enum D { A = { impl S { fn m(&self) -> u8 { 1 } } 0 } }
#[cfg(verus_keep_ghost)] struct N<const K: usize = { 1 }>([u8; { impl S {} 1 }]);
#[cfg(verus_keep_ghost)] enum V { A { x: [u8; { impl S {} 1 }] } }
#[cfg(verus_keep_ghost)] enum U { A([u8; { impl S {} 1 }]) }
#[cfg(verus_keep_ghost)] enum Q { A = X {} }
verus! { #[cfg(verus_keep_ghost)] struct G([u8; { impl S { fn m(&self) -> (r: u8) ensures r == 1 { 1 } } 1 }]); }
#[cfg(verus_keep_ghost)] struct W(u8) where [u8; { impl S {} 1 }]: Sized;
#[cfg(verus_keep_ghost)] struct S3 where (): Tr<{ 1 }>;
#[cfg(verus_keep_ghost)] struct A<X: Tr<{ 1 }>>([u8; { impl S {} 1 }], X);
#[cfg(verus_keep_ghost)] struct C<Y, X: Tr<u8, { 1 }>>([u8; { impl S {} 1 }], X, Y);
#[cfg(verus_keep_ghost)] struct S5<T>(T) where T: Tr<X = [u8; { impl S {} 1 }]>;
";
        let found = proved(other);
        let count = |line| found.iter().filter(|f| **f == (line, CONDITION)).count();
        let counts: Vec<_> = (1..=55).map(count).collect();
        assert_eq!(
            counts,
            [
                2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 2, 0, 2, 2, 2, 0, 2, 0, 2, 0, 2,
                2, 2, 2, 2, 2, 3, 0, 2, 2, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2
            ]
        );
        let rest: Vec<_> = found.iter().filter(|f| f.1 != CONDITION).collect();
        assert_eq!(
            rest,
            [&(3, BUILTIN), &(10, PATH), &(24, UNREAD), &(43, UNREAD)]
        );
        // Conditions that do not say cfg.
        for source in [
            "pub fn o() -> bool { option_env!(\"CARGO_CRATE_NAME\").is_some() }",
            "pub fn e() -> &'static str { env!(\"X\") }",
            "pub fn s() -> u8 { cfg_select! { _ => { 1 } } }",
        ] {
            assert_eq!(proved(source), [(1, CONDITION)], "{source}");
        }
        // Outside the proved crates, conditions are not this tool's business.
        assert_eq!(lines("#[cfg(windows)] pub fn os() {}"), []);
    }

    #[test]
    fn a_type_must_end_to_count_as_blockless() {
        let tokens = |s: &str| {
            s.parse::<TokenStream>()
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>()
        };
        assert!(blockless(&tokens("struct S;")));
        assert!(blockless(&tokens("struct S { x: u8 }")));
        assert!(!blockless(&tokens("struct S")));
        // A variant's body follows its name, and the name a `,`, an
        // attribute or nothing.
        assert!(bodies("#[doc] A { x: u8 }".parse().unwrap()));
        assert!(!bodies("(u8) A { x: u8 }".parse().unwrap()));
    }

    #[test]
    fn a_verus_block_the_parser_cannot_read_is_flagged() {
        let source = "pub fn f() {}\nverus! { fn fn }";
        assert_eq!(proved(source), [(2, UNREAD)]);
    }

    #[test]
    fn verus_reads_only_the_lib_target_of_a_proved_crate() {
        let source = "#![forbid(unsafe_code)]";
        let root = |file| scan(source, file, true).unwrap();
        assert_eq!(root("crates/checker/src/lib.rs"), []);
        assert_eq!(root("crates/checker/src/main.rs"), [(1, SECOND)]);
        assert_eq!(root("crates/checker/src/bin/x.rs"), [(1, SECOND)]);
        assert_eq!(root("crates/cli/src/main.rs"), []);
        assert_eq!(proved(source), []);
    }

    #[test]
    fn only_verus_may_be_taken_from_its_macro_crate() {
        let source = "\
use verus_builtin_macros::verus;
use verus_builtin_macros::{verus, verus_erase_ghost};
pub fn b() { verus_builtin_macros::verus_erase_ghost! { fn c() {} } }
extern crate verus_builtin_macros as v;
";
        assert_eq!(lines(source), [2, 3, 4].map(|line| (line, BUILTIN)));
        assert_eq!(proved("verus_builtin_macros::verus! {}"), [(1, BUILTIN)]);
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
        assert_eq!(
            scan(hidden, TYPES, false).unwrap(),
            [(1, ALIAS), (1, BUILTIN)]
        );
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
