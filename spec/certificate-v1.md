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

§5 adds a second kind of record, the composed certificate: a verse given as
text, the trace `watad-kitaba` gives each hemistich under stated choices, and
the verse certificate of the beats those traces give. `watad_taqti::composed`
implements it, `watad scan-text --emit-cert FILE` writes it, and `watad verify
FILE` checks both kinds. `crates/taqti/tests/composed.rs` checks §5's example
against the code.

The texts are one field per line, every line ending in `\n`. Every line is
ASCII but a composed record's two text lines, which are UTF-8. Numbers are
decimal with no sign and no leading zero (`0` itself is allowed).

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
nothing between them; an empty file is not a certificate file. Its records may
be of either kind (§5), in any order. A record may appear more than once; each
copy is its own claim and is verified and counted again, so N passes need not
be N distinct verses.

Decoding reads only this form. A second space, a trailing space, `\r`, a
leading zero, an uppercase hex digit, a blank line or a missing line is an
error, so every file that decodes is the encoding of what it decodes to, and
equal records have equal bytes. A first line `watad-certificate N` with
another version is refused as a version this build does not read. Decoding is
total: any bytes give records or an error, never a panic.
`watad_lugha::portable::decode` reads records of this kind only, and refuses a
composed record at its first line; `watad_taqti::composed::decode` reads both.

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

What it does not establish: that the beats are those of any text (a composed
record adds that claim, §5); that no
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

## 5. Composed certificates

A composed record is eight lines, then a verse certificate of §2, ten lines:

| Line | Meaning |
| --- | --- |
| `watad-text-certificate 1` | The record kind and the format version |
| `kitaba N` | The kitaba revision both traces were made under (`watad_kitaba::REVISION`). It names the rule table and the lexical table together: revision 2 is [kitaba-v1](orthography/kitaba-v1.md) with [lexicon-v1](orthography/lexicon-v1.md) |
| `sadr-text TEXT` | The صدر, byte for byte as it was read |
| `sadr-trace STEP STEP …` | kitaba's trace of it, in text order |
| `sadr-sites SITE SITE …` | The choice sites the trace met, in text order |
| `ajuz-text TEXT` | The عجز |
| `ajuz-trace STEP STEP …` | Its trace |
| `ajuz-sites SITE SITE …` | Its sites |
| the ten lines of §2 | The verse certificate of the traces' beats |

A step is one rule applied to one letter: `RULE:START-END:BEAT`, or
`RULE:START-END` for a step that gives no beat. `RULE` is a rule id of
kitaba-v1 (`K01` to `K18`) or an entry id of lexicon-v1 (`L01` to `L23`),
`START-END` the letter's half-open byte span in `TEXT`, with its marks, and
`BEAT` `/` or `0`. A letter can have more than one step (a doubled letter has
`K03` then `K01`). A site is `CHOICE:START-END:OPTION`: a choice id of
kitaba-v1 (`C1` to `C3`), the byte span of the letter it was met at and the
option taken. The options of a hemistich's sites, in order, are its choice
vector. A line with no value is its key alone, as in §2: a hemistich with no
site, and all three lines of an empty عجز (a single-line form).

Decoding reads only this form, as in §2. `TEXT` is any UTF-8 with no control
character (so no tab and no `\r`); every other line is held to §2's rules,
and so is the verse certificate. A first line `watad-text-certificate N` with
another version is refused as a version this build does not read. A reader of
§2 alone refuses the record at its first line, so it never misreads one.

### Verification

`Composed::verify` accepts a record against a profile `P` only if

1. `kitaba N` is this build's revision;
2. for each hemistich, kitaba run again on `TEXT` with the record's choice
   vector gives exactly the record's trace and sites (`watad_kitaba::check`),
   so every step, span, beat and site is replayed and none is read on trust;
3. the beats of each trace, its steps' beats in order, are the beats on the
   verse certificate's `sadr` or `ajuz` line; and
4. the verse certificate verifies against `P` (§3).

`watad verify` takes `P` as in §3, from the family the verse certificate names.
The steps are checked in this order, step 2 for both hemistichs before step 3
for either, and within each of those two steps the صدر before the عجز. A
record that fails is refused with the first failure in that order.

What a pass establishes: `TEXT`, read by the tables of revision `N` with these
choices, gives these beats, by this trace (kitaba's replay, which is ordinary
Rust, tested and not proved: [proofs](../docs/proofs.md) §13); and those beats
derive from branch `form` of `P` under the record's scope (§3, machine-checked).

What it does not establish: anything §3 does not; that the text's تشكيل is
the recited one, which is the caller's contract; anything about a mark the
trace does not record, such as which vowel a متحرك carries (the رويّ's حركة
included), since the trace records rules and the `TEXT` line alone holds the
vowels, so texts kitaba reads alike (حَبِيبٌ for حَبِيبٍ) each give a valid
record of their own; that the tables match how poetry is read, which is
measured (`tools/eval`), not proved; and anything about the verse's other
readings. A record is one reading and one match. In
particular it does not establish that the verse is certified, one meter across
every reading: that needs every reading the choice sites allow and recognition
over a stated selection of profiles, which `watad_taqti::scan` computes and
`watad_taqti::check` replays, and neither is written to a file. So a composed
record names no result kind, and `watad verify` reports none; `watad
scan-text` establishes one again.

### Feet and words

A record maps each foot to the words it covers without storing the map. A step
of the verse certificate (§2's `CHOICE:START-END`, not a choice site above)
covers beats `START` to `END - 1` of its hemistich. Each of those beats comes
from one step of the trace (counting only the steps that give a beat) and each
step from one letter. The foot covers those letters, and the text from the
first byte of its first letter to the last byte of its last; it covers a word,
a run of the text between spaces that holds a letter, counted from 1, when it
covers one of the word's letters. A run of tatweels alone, which kitaba skips,
is no word. So where a foot ends inside a word, the word is covered by both
feet, each with its own letters. Every foot of the built-in catalog opens with
a متحرك, so a foot ends inside a letter only between a `0` and a `/` that the
letter gives. In kitaba-v1 only a doubled letter does (`K03` gives `0`, then
the letter its own `/`), and it is covered by both feet when a foot ends after
that `0`, whatever else the letter gives (a doubled letter with tanwin gives
`0` `/` `0`). A letter that is not doubled and gives `/` then `0` (tanwin, آ,
the dagger alif, a lengthened last vowel, a صلة, a ساكن the lexical table
adds) is always in one foot. A letter that gives no beat (همزة الوصل dropped,
the assimilated لام) is in a foot's text only when it lies between two letters
of the foot. `watad_taqti::cover` computes this and `watad scan-text` prints
it.

### Example

The verse of issue #1 as `watad scan-text 'قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ
وَمَنْزِلِ' 'بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ' --emit-cert FILE`
writes it. Of its four readings only the default one fits, so the file holds
one record; its last ten lines are §4's record.

```text
watad-text-certificate 1
kitaba 2
sadr-text قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ
sadr-trace K01:0-4:/ K01:4-8:/ K05:8-10:0 K01:11-15:/ K02:15-19:0 K01:19-23:/ K01:24-28:/ K02:28-32:0 K01:33-37:/ K02:37-41:0 K01:41-45:/ K05:45-47:0 K01:48-52:/ K01:52-56:/ K05:56-58:0 K01:58-62:/ K04:58-62:0 K01:63-67:/ K01:67-71:/ K02:71-75:0 K01:75-79:/ K01:79-83:/ K17:79-83:0
sadr-sites C2:79-83:0
ajuz-text بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ
ajuz-trace K01:0-4:/ K01:4-8:/ K02:8-12:0 K01:12-16:/ K10:17-19 K12:19-21 K03:21-27:0 K01:21-27:/ K01:27-31:/ K05:31-33:0 K01:34-38:/ K02:38-42:0 K01:42-46:/ K10:47-49 K12:49-51 K03:51-57:0 K01:51-57:/ K01:57-61:/ K05:61-63:0 K01:63-67:/ K01:68-72:/ K01:72-76:/ K02:76-80:0 K01:80-84:/ K01:84-88:/ K17:84-88:0
ajuz-sites C2:84-88:0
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

In the عجز, `K10:17-19` is the ا of اللِّوَى, not read (همزة الوصل after a
word), `K12:19-21` its لام, assimilated, and `K03:21-27:0 K01:21-27:/` the
doubled لّ. The ajuz's third foot, `1:12-16`, covers beats 12 to 15: the `/`
of دّ, خُو and لِ, so it covers word 4, الدَّخُولِ, whose ال and first `0` are
in the foot before.
