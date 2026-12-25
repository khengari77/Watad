# Rust API

Watad accepts explicit beats and an externally selected meter profile. Generated
`cargo doc` pages provide the full symbol reference; this guide covers the
public recognition path. The workspace crates can be used as local path
dependencies. These examples do not assume publication on crates.io.

| Task | Entry points |
| --- | --- |
| Parse beats | `watad_matcher::parse` |
| Vocalized text to beats | `watad_kitaba::convert`, `watad_kitaba::check` |
| Every reading of a verse, scanned | `watad_taqti::scan`, `watad_taqti::check` |
| A foot's words | `watad_taqti::cover` |
| Text with missing marks: its beat-string set, and the meters it may fit | `watad_kitaba::skeleton`, `watad_taqti::skeleton::scan`, `watad_taqti::skeleton::check` |
| Certificate files | `watad_lugha::portable`, `watad_taqti::composed` |
| Enumerate meters | `watad_lugha::catalog::meters` |
| Usage profile | `watad_lugha::catalog::hashimi` |
| Unchanged circle profile | `watad_lugha::catalog::circle` |
| Verse recognition | `watad_matcher::recognize` |
| Checked explanation | `watad_matcher::explain` |
| Whole-poem recognition | `watad_qasida::recognize` |
| Whole-poem replay | `watad_qasida::check` |
| Custom source authority | `watad_lugha::meter::MeterProfile::new` |

Buildable examples: [scan.rs](../crates/matcher/examples/scan.rs) and
[poem.rs](../crates/qasida/examples/poem.rs).

## Beat input

`watad_matcher::parse(&str)` returns `Result<Vec<Beat>, ParseError>`.
`/` and `1` become `Beat::Mutaharrik`; `0` becomes `Beat::Sakin`.
Whitespace is ignored. Other characters produce `ParseError { byte, character }`,
where `byte` is the UTF-8 byte offset in the original string. Empty input parses
to an empty vector, but does not match a nonempty sadr.

The parser does not infer Arabic pronunciation, vocalization, or orthography.
`watad_kitaba::convert` turns one fully vocalized hemistich into beats under
the rules of [kitaba-v1](../spec/orthography/kitaba-v1.md) and the words of
[lexicon-v1](../spec/orthography/lexicon-v1.md); it is separate from
the parser and from recognition.

`watad_taqti::scan(profiles, scope, sadr, ajuz)` reads a verse given as text
under every choice vector its sites allow, recognizes each pair of readings
with `watad_matcher::recognize`, and returns a `Scan`: an `Outcome`
(`Certified`, `Ambiguous`, `None`, or `TooMany` past `watad_taqti::CAP`
choice sites) and every reading with its matches. Text kitaba refuses is an
`Error`, not an outcome. `watad_taqti::check` replays a scan. `Policy`
chooses which choices are enumerated and the cap; `scan` uses
`Policy::DEFAULT`, which enumerates all of them.

`watad_kitaba::skeleton(text)` reads a hemistich whose marks may be missing
and returns a `Skeleton`: the set of beat strings its vocalizations may give
under the constraints U1–U8 of kitaba-v1's "Missing marks", held as an
automaton (`start`, `step`, `accepting`, `accepts`). It is not a reading and
has no trace. `watad_taqti::skeleton::scan(profiles, scope, sadr, ajuz)`
intersects the two sets with each profile's language and returns which
profiles survive, each with one string of each set that it accepts and its
certificate for them (evidence that it survives, not a reading), and an
`Outcome`: `Unique`, `Several`, `None`, or `TooMany` past
`skeleton::WORK` automaton steps. `skeleton::check` replays the survivors
and the outcome; that no other profile survives is the search's claim.

## Profile selection

`catalog::hashimi(meter)` returns `Result<Option<MeterProfile>, Error>`:
`Some` contains a usage profile, while `None` means the rotation has no built-in
usage profile. `catalog::circle(meter)` returns an unchanged circle profile
for any of the 22 rotations.

`MeterProfile` owns immutable authority. `definition()` exposes source recipes;
`structured()` exposes original-base/program data; `kernel()` exposes the
lowered finite language. `is_circle_bound()` reports circle-origin binding; it
is always true for a `MeterProfile`, whose only constructor binds the circle.

Circle profiles use family `1000 + meter.id()` with revision `1`; usage profiles
use `2000 + meter.id()`. The compact Madid, Wafir, Ramal, Khafif and Mujtath
profiles use revision `2`; other built-in usage profiles retain revision `1`.
The revision changes identify changed form/choice certificate coordinates.
IDs label definitions; they are
not hashes, authentication, or substitutes for the actual profile data.
`content_hash()` is the 64-bit FNV-1a of `canonical_form()`, the lowered
kernel and requirement groups as text, without the id
([certificate-v1](../spec/certificate-v1.md) §1). It follows content, so it
changes when a profile is edited, but it is a checksum, not a cryptographic
hash. `crates/lugha/tests/profile_identity.rs` pins it for every built-in
profile. `catalog::by_family(family)` returns the built-in profile of a family:
circle or usage.
See [coverage and conventions](../spec/profiles/classical-v1.md).

## Verse recognition and explanation

`watad_matcher::recognize(profiles, scope, sadr, ajuz)` returns a `Vec<Match>`
inside a `Result`. Each match contains a supplied-profile index and one
certificate. An empty vector means none of those profiles matches. It does not
enumerate every possible derivation within a matching profile.

For a single profile, `profile.recognize(scope, sadr, ajuz)` returns
`Result<Option<Certificate>, Error>`. Replay with
`profile.check(scope, sadr, ajuz, certificate)`.

`Scope { context, initial }` is supplied separately from the certificate.
`initial` is a caller assertion for a single-verse call; beats do not establish
verse position. `context` selects declared form metadata.

`watad_matcher::explain` replays a certificate before using its indices. It
returns original `FootId` values, named `Change` recipes, and half-open spans,
or `None` for invalid claims. Spans index parsed beats, not bytes or Arabic
characters.

## Whole poems

`watad_qasida::Verse` contains `context: u16`, `sadr: Vec<Beat>` and
`ajuz: Vec<Beat>`. Pass an ordered slice to
`watad_qasida::recognize(profiles, verses)`.

Each result selects one supplied profile and provides one certificate per
verse. Initial position comes from the verse index. The solver enforces
binding classes and every existence requirement, revisiting ambiguous readings
when necessary. `watad_qasida::check(profile, verses, certificates)` replays
the entire assignment. Individually valid verses can still fail poem checking.

Lower-level `MeterProfile::recognize_poem` and `check_poem` accept
`watad_checker::poem::Input` with encoded `u8` beats. Use the qasida adapter
for `Beat` values.

## Contexts and single-line forms

The core treats context numbers as profile-defined data. Built-in usage profiles
define `0` ordinary, `1` initial تصريع, `2` supplied ردف evidence for Basit's
conditional cut darb, and `3` that evidence combined with initial تصريع.
Unsupported contexts yield no match. Custom profiles may define other meanings.

A single-line form has no ajuz slots and requires empty ajuz input and empty
ajuz certificate steps. The sadr is never copied to fabricate an ajuz.
Ordinary two-half forms do not match empty ajuz.

## Certificates

`Certificate` records profile ID, context, form index and sadr/ajuz span steps.
Its public fields are untrusted claims. Check against the expected profile,
scope and original input before indexing or displaying a derivation.

Form order and alternative indices are observable: a certificate belongs to
the exact definition used for replay. Matching IDs alone do not make different
definitions interchangeable.

`watad_lugha::portable` writes a certificate with its scope and beats as text
([certificate-v1](../spec/certificate-v1.md) §2). `Portable::new(profile,
scope, sadr, ajuz, certificate)` makes a record only if the certificate
replays; it names the profile's id and content hash. `encode` and
`portable::encode` write one record or a file of them; `portable::decode`
reads only the canonical form, is total, and returns a `DecodeError` for
anything else, including another format version. A decoded record is a claim:
`verify(profile)` accepts it only if the id and the content hash are the
profile's and `profile.check` replays it, and `verify_builtin()` does the same
against this build's catalog. A `Rejection` says which step failed.

`watad_taqti::composed` writes a reading of a verse given as text together
with a certificate of its beats ([certificate-v1](../spec/certificate-v1.md)
§5). `Composed::new(profile, scope, (sadr, reading), (ajuz, reading),
certificate)` makes a record only if each reading is what kitaba gives for its
text and the certificate replays on their beats. `composed::decode` reads a
file of records of either kind, as `composed::Record`, and `composed::encode`
writes one. `Composed::verify(profile)` replays each trace with
`watad_kitaba::check`, requires the verse certificate's beats to be the
traces', then verifies the verse certificate, and rejects with the first
failure in that order (both traces before either half's beats, the صدر
first); `verify_builtin()` takes the
profile from this build's catalog. A record is one reading and one match: it
names no `Outcome`, so it does not say that a verse is certified.

`watad_taqti::cover(text, reading, beats)` gives the bytes and the words
(from 1, between spaces, a run of tatweels alone being no word) of `text` that
the beats `beats` of `reading` come from. A word split between two feet is
covered by both, and so is a letter whose beats fall in both (for example a
doubled letter); certificate-v1 §5 defines it.

## Custom definitions

`Definition` contains `id`, `meter`, `source`, `binding`, `forms` and
`requirements`. Forms carry retained foot counts, contexts, initial-only flags,
darb classes, original-letter exclusions and sadr/ajuz recipe alternatives.

`MeterProfile::new` validates provenance, layout, recipes, requirements and
structured validity, then binds original feet to the selected circle sequence.
Equal-surface feet cannot substitute for different structural ownership.

Forms retain per-foot alternatives and original-letter exclusion rules without
enumerating their complete verse products. Slot and original-letter indices in
`watad_checker::adjacency::Rule` are zero-based. Rule references must be valid
for every candidate program. A declared rule forbids selecting the two named
deletions together; it does not forbid storing those alternatives in the same
form. Recognition and certificate replay both check the selected combination.
The lowered kernel retains corresponding per-alternative deletion flags.

Each requirement group names source-form indices and requires a selected form
from that group somewhere in the poem. `FixedDarbClass` requires a common
class; `Unconstrained` omits that restriction. Neither grants absent recipes.

See [catalog compilation](../spec/catalog-compilation.md) for ordering,
duplicates, range unions and constraints. The generic structured-profile API is
available through `watad_checker::profile` for lower-level supplied authority.

## Errors and negative results

| Result | Meaning |
| --- | --- |
| `Ok(None)` from one profile | No derivation in that profile/context |
| `Ok(vec![])` from matcher/qasida | No supplied profile matches |
| `Error::MissingSource` | Empty or whitespace-only source provenance |
| `Error::Layout` | Invalid retained-foot count or half layout |
| `Error::Recipe(...)` | Invalid named recipe |
| `Error::Profile` | Invalid structured profile or profile validation failure |
| `Error::Requirement` | Empty requirement group or nonexistent form reference |
| `Error::EmptyPoem` | Empty poem recognition input |
| `false` from a checker | Claims fail the selected authority/input relation |

A complete negative exhausts the declared finite search. There is no heuristic
cutoff reported as no-match. Exact search can be exponential; allocation failure
and process limits are environmental limits, not language results.

See [transformations](../spec/transformations.md) for named mechanics.
