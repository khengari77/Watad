<div align="center">

# وتد · Watad

**Arabic prosody, modeled through structure.**

Rust libraries and a command-line tool for the circles, meters, and transformations of علم العروض.

[Quick start](#quick-start) · [Rust API](docs/API.md) · [CLI](docs/CLI.md) · [Verification](formal/README.md)

</div>

Watad models سبب and وتد explicitly, derives meters from al-Khalīl's five
circles, and recognizes verse against versioned profiles. Each match includes
a certificate that can be checked against the original input.

Two feet can have the same rhythm and different structure. مستفعلن and
مستفعِ لن share a beat pattern but place their وتد differently. Watad preserves
that distinction when applying زحاف and عِلّة.

## Features

- Five circles, 22 rotations, and usage profiles for the sixteen used meters.
- Structural transformations with original-letter coordinates and ownership checks.
- Exact beat recognition and replayable span certificates, which
  `watad scan --emit-cert` writes to a [versioned text file](spec/certificate-v1.md)
  and `watad verify` replays. `watad scan-text --emit-cert` writes each
  fitting reading of a verse given as text with its trace, so that `verify`
  replays the text's beats as well as their meter.
- Whole-poem checks for meter, ضرب class, context, and existence requirements.
- A Rust mathematical core whose annotated executable source is checked by Verus.

Input is **explicit prosodic beats**: `/` or `1` for متحرك, and `0` for ساكن.
`watad-kitaba` converts one fully vocalized hemistich to beats by a written
[rule table](spec/orthography/kitaba-v1.md), with a
[lexical table](spec/orthography/lexicon-v1.md) of words whose spelling does
not show how they are read (هذا، الله، عمرو …). It reports an error where the
tables have no rule, and for a list of such words that the lexical table
does not cover. Where the marks allow two readings it takes a stated default
unless the caller chooses. `watad-taqti` tries every reading those choices
allow and reports one meter, several, none, or too many readings to try;
`watad scan-text` runs it on a verse and shows the words each foot covers.
Text with missing marks is outside that contract, and some of it is read
wrongly without an error. `watad scan-text --skeleton` takes such text in a
separate mode: it gives no beats, only the meters that some beat string its
letters allow fits, under the written constraints of
[kitaba-v1, Missing marks](spec/orthography/kitaba-v1.md#missing-marks). A
single meter there is a claim relative to those constraints, not a reading.

## Quick start

Install the Rust toolchain in [rust-toolchain.toml](rust-toolchain.toml), then
run these commands from the repository:

```sh
cargo run -p watad-cli -- meters
cargo run -p watad-cli -- example الهزج
cargo run -p watad-cli -- scan '//0/0/0 //0/0/0' '//0/0/0 //0/0/0' --meter الهزج
cargo run -p watad-cli -- scan-text 'قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ' 'بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ'
cargo run -p watad-cli -- scan-text --skeleton 'طويل له دون البحور فضائل' 'فعولن مفاعيلن فعولن مفاعل'
```

For a poem, save one verse per line in `poem.beats`:

```text
//0/0/0 //0/0/0 | //0/0/0 //0/0/0
//0/0/0 //0/0/0 | //0/0/0 //0/0/0
```

```sh
cargo run -p watad-cli -- poem poem.beats --meter الهزج
```

Use `--circle` to select unchanged circle forms, including unused rotations.
Usage profiles and circle profiles are distinct authorities.

## Libraries

| Crate | Purpose |
| --- | --- |
| `watad-types` | Beats, سبب/وتد units, and structural foot identities |
| `watad-daira` | Circles, rotations, meters, and retained layouts |
| `watad-tahwil` | Mechanical زحاف and عِلّة operations |
| `watad-lugha` | Source profiles, named recipes, and `MeterProfile` |
| `watad-checker` | Verified structural, recognition, and certificate contracts |
| `watad-matcher` | Beat parsing, verse recognition, and explanations |
| `watad-qasida` | Whole-poem recognition and certificate replay |
| `watad-kitaba` | Fully vocalized text to beats, with a replayable trace; the beat strings text with missing marks may give |
| `watad-taqti` | Every reading of a vocalized verse, scanned and classified; composed certificates; the meters text with missing marks may fit |

Runnable examples and generated symbol documentation:

```sh
cargo run -p watad-matcher --example scan
cargo run -p watad-qasida --example poem
cargo doc --workspace --no-deps --open
```

To browse the compiled catalog as an Arabic circle → meter → foot graph, run
`cargo run -p watad-explorer` and open http://127.0.0.1:3030. It is a local,
read-only development tool, outside the proof boundary; see
[its README](tools/explorer/README.md).

See the [API guide](docs/API.md) for profile selection, error semantics,
contexts, certificates, and custom definitions. Workspace version `0.0.0`
does not promise stable APIs. Certificate files carry a format version and the
content hash of their profile ([format 1](spec/certificate-v1.md)), and a
composed record also the kitaba revision of its text; a later build may refuse
an older version, profile or revision.

## Guarantees and scope

Recognition exhausts the selected finite profile. A negative result means no
derivation exists in that declared language. Certificates are checked against
externally selected authority. Poem recognition searches complete assignments,
including ambiguous verses and required witnesses.

Historical source interpretation and coverage of competing schools are separate
from mathematical correctness for declared rules. Contexts such as تصريع and
ردف are supplied by the caller; beat patterns do not establish rhyme evidence.
Allocation failure and process resource limits remain environmental limits.

- [Profile coverage and source conventions](spec/profiles/classical-v1.md)
- [Types and structural identity](docs/TYPES.md)
- [Proof scope and reproduction](formal/README.md)
- [Mathematical specifications and proof explanations](docs/proofs.md)

## Evaluation

`cargo run -p watad-eval` measures text → beats → meter on a gold file and
prints the baselines of issue #1 beside `watad-kitaba` and `watad-taqti`:
exact hemistich beats, beat edit distance, and certified, ambiguous, none,
error and too-many-readings rates with meter accuracy on the certified verses. It also strips
the seed's marks three ways and measures how often the skeleton mode leaves one meter, and
whether it is right. It runs offline on a 27-verse seed that is
machine-derived and checked by recognition, not read by people, so it cannot
yet say whether the rule table matches recitation. See
[its README](tools/eval/README.md).

## Build and check

```sh
cargo fmt --all --check
PROPTEST_CASES=512 cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --locked
scripts/smoke.sh   # runs the examples and copies of the quick-start commands above
```

Pull requests also run `cargo mutants --in-diff`. Outside `verus!`, every
mutant on a changed line must be caught by a workspace test, and so must the
whole-body replacements of every function whose body changed. Other lines of a
touched function are not re-checked, so an older survivor there stays until
someone edits its line. cargo-mutants mutates only library and binary code. It
leaves out tests, examples and benches, methods named `new`, `impl Default`
blocks, empty functions, other macro bodies, constants, data files and anything
beyond its own operators. Code inside `verus!` is held by the Verus job to its
`ensures` clauses instead, so gate-scan requires one on every exec fn there.
The mutants job reads no cargo-mutants config file. On every push, the check
job runs `tools/gate-scan`. It takes the lib and bin targets from
`cargo metadata`, as cargo-mutants does, and fails unless each sits under its
package's `src` with `#![forbid(unsafe_code)]`. It rejects `#[path]`, also in
a macro's arguments, so every module cargo-mutants follows is under some `src`,
and in every `.rs` file there it fails on a path-qualified `...::test`
attribute, an attribute naming `mutants`, an `unsafe fn`, and any raw
identifier such as `r#path`, which both tools would read as a different name.
It fails on a `macro_rules!` other than the `watad-types` table macros, on
`include!` anywhere, and on a macro invocation in item, impl or trait position
other than `verus!` and those table macros. In any macro's arguments, at any
depth, it also fails on `include` renamed, on a `mod` without a body and on a
`macro_rules!`. The arguments of std and dependency macros in statement or
expression position, such as `assert!`, are not mutated.

gate-scan also reads every `verus!` block, in any position and in a
`macro_rules!` body, with Verus's own parser. It fails on an exec fn without an
`ensures` or `returns` clause; it checks that the clause is there, not what it
says. It fails on any word of its `HOLES` list in a `verus!` block or in an
attribute: `external` and its relatives, the external specification forms,
assumed termination, `axiom`, `admit`, `assume`, `assume_new`,
`automatically_derived` and `internal`. Inside `verus!` it fails on a macro in
item, impl or trait position, and, as in any macro, on a `mod` without a body.

`verus!` may appear only in the three crates the Verus job verifies. In those
crates a condition could give cargo code that Verus never sees, so `cfg`,
`cfg_attr` and `verus_keep_ghost` may appear only in these forms, and fail
anywhere else, also as `cfg!` and in a macro body:

- `cfg(test)` and `cfg_attr(not(test), no_std)`;
- `cfg(verus_keep_ghost)` on `use vstd::prelude::*;` and on a `struct` or
  `enum`, only at module level: the top of a file, or of a `mod` or `verus!`
  body there, not in a fn body or block. The struct or enum may hold no block:
  no `{ .. }` written in it but its body and its variants' bodies, since an
  `impl` in an array length, a discriminant, a const argument or a `where`
  clause is global and would give Verus a method that shipped code does not
  have. Its body is the first `{ .. }` outside every `<..>`, also after a
  `where` clause's trailing comma;
- `cfg(not(verus_keep_ghost))` on `use verus_builtin_macros::verus;`;
- these two only as outer attributes, `#[..]`: an inner `#![..]` would cover
  the whole module, not the item after it;
- `cfg_attr(verus_keep_ghost, ..)` adding `derive(Structural)`,
  `verifier::opaque` or `verifier::rlimit(..)`.

These rules read tokens and syntax. They catch mistakes and the direct ways
around the two tools; they do not prove that cargo and Verus build the same
program. Known gaps: `use vstd::prelude::*;`, which only Verus sees, can change
what a name or method call in shipped code resolves to, by shadowing a name from
the std prelude or by bringing a trait into scope, and a struct or enum that
only Verus sees can shadow a name cargo takes from a glob import or the
prelude; an exec `const` or `static` in `verus!` needs no contract; the
arguments of a macro in statement or expression position are searched only for
`verus!`, conditions, `include!`, `path` attributes, `mod x;` and
`macro_rules!`; a macro call in a Verus-only struct or enum is not expanded,
so a block it would bring in is not seen; and the three table macros are
trusted by name. The check job
also fails on a `.cargo` path or a `.gitattributes` file. None of this stops a
pull request from editing the workflow or gate-scan itself.

## License

[MIT](LICENSE).
