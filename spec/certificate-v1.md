# Portable certificates, format 1

A verse certificate (`watad_checker::verse::Certificate`) says which branch of
a profile a verse takes and which alternative each foot slot takes, at which
beats. In memory it is checked by `MeterProfile::check`. This file defines a
text form for it, so that a certificate made by one build can be checked by
another, and an identity for profiles that follows their content.
`watad_lugha::identity` and `watad_lugha::portable` implement it;
`watad scan --emit-cert FILE` writes it and `watad verify FILE` checks it
([CLI](../docs/CLI.md)). `crates/lugha/tests/portable.rs` checks §4 against
the code, and `crates/lugha/tests/profile_identity.rs` pins the hash of every
built-in profile.

Both texts are ASCII, one field per line, every line ending in `\n`. Numbers
are decimal with no sign and no leading zero (`0` itself is allowed).

## 1. Profile content hash

A profile id (`ProfileId { family, revision }`) is a label set by hand. After
an edit, the same label can name different content. So a profile also has a
content hash: 64-bit FNV-1a (offset basis `0xcbf29ce484222325`, prime
`0x100000001b3`) of the profile's canonical text, written `fnv1a64:` and
sixteen lowercase hexadecimal digits.

The canonical text covers what replay and recognition read: the lowered
kernel (`MeterProfile::kernel`), which `MeterProfile::check` runs, and the poem
requirement groups, which `check_poem` runs. (The binding and each form's class
are read by recognition and `check_poem`, not by `check`; they are covered so
that the hash also serves poem certificates.) It leaves out the id, so two
labels with one lowered kernel and one set of requirements share a hash; and
the source string, named recipes and circle origin, which none of these read.
Two definitions with the same beat language but alternatives or slots in
another order get different hashes, as they must: a certificate names
alternatives by position. Lines, in order:

```text
watad-profile 1
binding fixed|free
```

then for each form, in form order:

```text
form context=C initial-only=0|1 class=K
sadr W W …
ajuz W W …
sadr-rule LEFT RIGHT FLAGS FLAGS
ajuz-rule LEFT RIGHT FLAGS FLAGS
```

`sadr` and `ajuz` give one field per foot slot, separated by a space; a field
is the slot's alternatives in order, separated by `,`; an alternative is its
beats, `1` moving and `0` still. A single-line form has `ajuz` with no field.
There is one `sadr-rule` or `ajuz-rule` line per lowered choice rule, in rule
order: the two slot indices, then the deletion flags of each slot's
alternatives as `0` and `1`. Last comes one line per requirement group,
`requirement` and its branch indices.

What the hash claims. FNV-1a is a checksum, not a cryptographic hash. An edit
to a profile changes its hash unless the edit happens to collide, which for an
unintended edit is a chance of about 2⁻⁶⁴ (a change to one byte of the
canonical text always changes it: each step of FNV-1a is a bijection on the
state); the pins in
`profile_identity.rs` make any edit to what the canonical text covers in a
built-in profile fail a test. An edit that leaves it unchanged (the source
string, the meter name, or a recipe that lowers to the same kernel) moves no
pin, by design. It is
not collision-resistant: someone who wants two different profiles with one
hash can make them. So the hash is no signature and no authentication, and
nothing sound rests on it. A certificate is accepted only after replay against
the verifier's own profile (§3); the hash only says whether that profile has
the content the certificate was made against.

## 2. Certificate record

One record is ten lines, in this order:

| Line | Meaning |
| --- | --- |
| `watad-certificate 1` | The format and its version |
| `profile FAMILY:REVISION` | The profile id the certificate names |
| `hash fnv1a64:HHHHHHHHHHHHHHHH` | That profile's content hash (§1) when the record was made |
| `context N` | The scope's context (`0` ordinary, `1` تصريع, `2` ردف, `3` both) |
| `initial 0` or `initial 1` | Whether the caller asserted an initial verse |
| `form N` | The branch, by index |
| `sadr BEATS` | The sadr's beats, `/` moving and `0` still |
| `ajuz BEATS` | The ajuz's beats |
| `sadr-steps STEP STEP …` | One step per foot slot: `CHOICE:START-END` |
| `ajuz-steps STEP STEP …` | The same for the ajuz |

A step names the alternative taken in its slot and its half-open beat span.
A line whose value is empty is its key alone: `ajuz` and `ajuz-steps` for a
single-line form. A file is one or more records, one after another, with
nothing between them; an empty file is not a certificate file. A record may
appear more than once; each copy is its own claim and is verified and counted
again, so N passes need not be N distinct verses.

Decoding reads only this form. A second space, a trailing space, `\r`, a
leading zero, an uppercase hex digit, a blank line or a missing line is an
error, so every file that decodes is the encoding of what it decodes to, and
equal records have equal bytes. A first line `watad-certificate N` with
another version is refused as a version this build does not read. Decoding is
total: any bytes give records or an error, never a panic.

## 3. Verification

A decoded record is a claim. `Portable::verify` accepts it against a profile
`P` only if

1. the record's id is `P`'s id,
2. the record's hash is `P`'s content hash, and
3. `P.check(scope, sadr, ajuz, certificate)` holds, with the scope, beats and
   steps of the record.

`watad verify` takes `P` from this build's catalog by the record's family:
`1000 + id` is a circle profile, `2000 + id` a usage profile
(`catalog::by_family`).

What a pass establishes: step 3 is the machine-checked `verse::check`, so the
record's beats derive from branch `form` of `P` under the record's scope, by
the steps given (docs/proofs.md §7). Steps 1 and 2 add that `P` carries the
label the certificate names and, up to §1's checksum, the content it was made
against.

What it does not establish: that the beats are those of any text (kitaba's
trace is a separate claim, and composing the two is the next format); that no
other profile or branch fits the beats, which is recognition's exhaustive claim
and is not replayed from a file; that the caller's context and initial
assertions are true; who made the record; or anything about a profile this
build does not have.

## 4. Example

The verse of issue #1, قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ, as
`watad scan '//0/0 //0/0/0 //0/0 //0//0' '//0/0 //0/0/0 //0/ //0//0'
--emit-cert FILE` writes it: الطويل, usage profile 2000:1, branch 1.

```text
watad-certificate 1
profile 2000:1
hash fnv1a64:deacac17fc595e1d
context 0
initial 0
form 1
sadr //0/0//0/0/0//0/0//0//0
ajuz //0/0//0/0/0//0///0//0
sadr-steps 0:0-5 0:5-12 0:12-17 0:17-23
ajuz-steps 0:0-5 0:5-12 1:12-16 0:16-22
```

In the ajuz, step `1:12-16` takes alternative 1 of the third slot: فعولن with
القبض, four beats.
