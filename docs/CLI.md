# Command-line reference

Use `cargo run -p watad-cli -- COMMAND` from the repository. The binary is named
`watad`. Meter selectors accept an Arabic name or an ID from `watad meters`
(0–21, in circle order). `/` and `1` mean متحرك; `0` means ساكن.

## Meters and examples

```sh
watad meters
watad example الهزج
watad example الهزج 1
watad example المستطيل --circle
```

`meters` prints ID, name, status and usage-branch count. This counts compact
source forms, including contexts and binding classes, rather than every
possible rhythm. Foot alternatives and correlation rules remain within forms.
The optional example
form index defaults to zero. An example prints `SADR | AJUZ` using the selected
form's first alternatives; required context is reported separately. Generated
examples illustrate declared profiles and are not quotations from poetry.

## Verse recognition

```text
watad scan SADR AJUZ [--meter METER] [--circle] [--initial] [--context N] [--emit-cert FILE]
```

```sh
watad scan '//0/0/0 //0/0/0' '//0/0/0 //0/0/0' --meter الهزج
```

Quote spaces. Without `--meter`, scans all usage profiles. `--circle` selects
unchanged generated forms, including unused rotations. Unused rotations require
that option. For a declared single-line form, pass `''` as AJUZ.

Matches show meter, profile family/revision, branch, class, original feet,
changes and half-open beat spans. Certificates replay before display.

`--emit-cert FILE` also writes each match's certificate, with the scope and the
beats it covers, to FILE in the text of
[certificate-v1](../spec/certificate-v1.md), and prints `wrote N
certificate(s) to FILE`. Each record names its profile's id and content hash.
With no match, no file is written and an existing FILE is left as it was.
`scan-text` takes the option too and writes composed records (below).

## Certificate replay

```text
watad verify FILE
```

```sh
watad scan '//0/0 //0/0/0 //0/0 //0//0' '//0/0 //0/0/0 //0/ //0//0' --emit-cert tawil.cert
watad verify tawil.cert
```

```text
pass 1 · الطويل · profile 2000:1 · fnv1a64:deacac17fc595e1d · branch 1
```

Each record is checked against this build's profile of the family it names
(`1000 + ID` circle, `2000 + ID` usage): the id must be equal, the content
hash must be equal, and the certificate must replay on the record's beats
under its context and initial flag, by the same `MeterProfile::check` that
`scan` uses. One line per record, `pass N · …` or `fail N · REASON`. verify
takes no options; the scope is the record's.

A pass means the record's beats derive from that branch of that profile. It
does not mean that no other meter fits them, that the beats are those of a
text, or that the record's context is true: see certificate-v1 §3.

A file may also hold composed records, which `scan-text --emit-cert` writes,
in any order with the others. A composed record passes only if kitaba, run
again on its text with its choices, gives exactly its trace, the trace's beats
are its verse certificate's, and that certificate passes as above
(certificate-v1 §5). Its line ends with the kitaba revision:

```text
pass 1 · الطويل · profile 2000:1 · fnv1a64:deacac17fc595e1d · branch 1 · text kitaba 2
```

A failing record names the first failure in certificate-v1 §5's order: the
revision, both traces (the صدر's first), both halves' beats (the صدر's first),
then the verse certificate. For example `fail 1 · the عجز's trace is not what
kitaba gives for its text under its choices`. A pass adds that the text gives
these beats under kitaba's tables of that revision and these choices. It does
not mean that the verse is certified: the record is one reading and one match,
and names no result kind. Run `scan-text` for that.

## Verse recognition from text

```text
watad scan-text SADR AJUZ [--meter METER] [--circle] [--initial] [--context N] [--emit-cert FILE]
```

```sh
watad scan-text 'قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ' 'بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ'
```

Each hemistich is fully vocalized Arabic, read by the rules of
[kitaba-v1](../spec/orthography/kitaba-v1.md) and
[lexicon-v1](../spec/orthography/lexicon-v1.md). Where the marks allow two
readings (choices C1, C2 and C3 of kitaba-v1), every combination is tried:
each reading goes through the selected profiles as `scan` would take its
beats. The options select profiles and context as for `scan`; pass `''` as
AJUZ for a declared single-line form.

The first line is the result:

- `certified METER`: every reading that fits a profile fits this meter and
  no other;
- `ambiguous METER METER …`: the readings fit several meters, in profile
  order;
- `none`: no reading fits;
- `too many readings: N choice sites, more than 12`: the verse has more choice
  sites than the cap of `watad_taqti::CAP`. Nothing is scanned or listed.

Then each reading, in the order of its choices: the meters it fits (or `no
meter`), and for each hemistich its beats and the option taken at each site,
as `C2 «لِ» 0` (the choice, the letter, the option; `no choice` if the
hemistich has no site). Option 0 is kitaba's default. Each match of the
reading follows, as `scan` shows it, and each foot with the words it covers
and its letters. Before anything is printed the scan replays: every reading
against kitaba, every certificate against its profile, and a too-many count
against the verse's own sites. The replay establishes the readings and the
matches found; that no other profile fits a reading is recognition's claim,
not replayed.

```text
certified الطويل
reading 1 of 4 · الطويل
  صدر //0/0//0/0/0//0/0//0//0 · C2 «لِ» 0
  عجز //0/0//0/0/0//0///0//0 · C2 «لِ» 0
  الطويل · profile 2000:1 · branch 1 · class 1
    صدر: فعولن · سالم · 0..5 · words 1-2 · «قِفَا نَبْ»
    صدر: مفاعيلن · سالم · 5..12 · words 2-4 · «كِ مِنْ ذِكْرَى»
    …
    عجز: مفاعيلن · سالم · 5..12 · words 2-4 · «لِّوَى بَيْنَ الدَّ»
    عجز: فعولن · القَبْض · 12..16 · word 4 · «دَّخُولِ»
    …
reading 2 of 4 · no meter
  صدر //0/0//0/0/0//0/0//0//0 · C2 «لِ» 0
  عجز //0/0//0/0/0//0///0// · C2 «لِ» 1
…
```

A foot covers the letters its beats come from, and a word, numbered from 1
between spaces (a run of tatweels alone is no word), when it covers one of the
word's letters. So a word that a
foot boundary splits is covered by both feet (نَبْكِ above: `نَبْ` in the
first, `كِ` in the second), and a letter whose beats fall in two feet, for
example a doubled letter (the دّ of الدَّخُولِ), is shown in both. The
letters shown run from the first letter of the foot to its last, so a letter
that gives no beat, such as the dropped ال, is shown only between two of the
foot's letters. certificate-v1 §5 defines this.

`--emit-cert FILE` writes one composed record ([certificate-v1](../spec/certificate-v1.md)
§5) for each match of each reading, as `scan --emit-cert` writes one per
match, and prints `wrote N certificate(s) to FILE`. A record holds both
hemistichs' text, kitaba's revision, the trace and choices of the reading, and
the verse certificate of its beats. When no reading fits, or there are too
many readings, nothing is written and an existing FILE is left as it was. The
result kind (certified, ambiguous) is not written: it is a claim about every
reading and the selected profiles, not about one record, and `verify` does
not establish it.

Text kitaba refuses is an error, printed on stderr with the hemistich, the
fault and its bytes: `عجز: Unsupported at bytes 0..12 «لَكُنْ»`.

## Text with missing marks

```text
watad scan-text SADR AJUZ --skeleton [--meter METER] [--circle] [--initial] [--context N]
```

```sh
watad scan-text --skeleton 'طويل له دون البحور فضائل' 'فعولن مفاعيلن فعولن مفاعل'
```

Each hemistich may lack any of its marks. The written marks are taken as
right; a missing one may be any mark kitaba reads but the dagger alif. Each
hemistich is read as the set of beat strings its vocalizations may give,
under the constraints U1–U8 of
[kitaba-v1, Missing marks](../spec/orthography/kitaba-v1.md#missing-marks),
and the sets are intersected with the selected profiles. A profile survives if
a string of the صدر's set and one of the عجز's fit one of its branches
together. No beat is edited to make a meter fit, and no beats are printed:
the sets hold many strings that are no reading.

The first line is the result:

- `unique METER`: only this meter's profiles survive. Every reading the
  constraints allow that fits a selected profile fits this meter. This is a
  claim relative to the constraints and the rule tables, not a reading of the
  verse;
- `several METER METER …`: these meters survive, in profile order;
- `none`: no profile survives, so no reading the constraints allow fits;
- `too many: the search took more than N steps`: the search through the
  profiles ran past its bound (`watad_taqti::skeleton::WORK`, 2^20 steps of
  the automaton). Nothing is listed. The built-in catalogs are far below the
  bound, so this does not happen with them.

Then, for each hemistich, how many of its letters that can take a mark (all
but ا, ٱ, ى and آ) carry none; each surviving profile; and a line that says what the
result is relative to. The survivors replay before anything is printed: each
has a string of each set that its certificate checks against. That no other
profile survives is the search's claim, not replayed.

```text
unique الطويل
  صدر: no mark on 18 of 18 letters that take one
  عجز: no mark on 20 of 20 letters that take one
  الطويل · profile 2000:1
relative to the constraints U1-U8 of kitaba-v1; not a reading
```

`--emit-cert` does not apply: the mode finds no reading to certify, so it is
an argument error. Text the mode refuses (a character outside the alphabet, a
written mark kitaba never reads on its letter, or a word refused by its
letters that fits no entry of lexicon-v1) is an error on stderr, as above.

## Poem recognition

```text
watad poem FILE [--meter METER] [--circle] [--context N]
```

Each nonblank file line is `[CONTEXT:] SADR | AJUZ`:

```text
//0/0/0 //0/0/0 | //0/0/0 //0/0/0
0: //0/0/0 //0/0/0 | //0/0/0 //0/0/0
```

A context prefix overrides `--context` (default zero). Blank lines are ignored.
Initial position comes from the first nonblank verse; `--initial` does not
position verses in a poem. A match satisfies shared-class and existence
requirements across the complete assignment. Every certificate replays before
the verses are displayed.

## Contexts

Built-in usage profiles define `0` ordinary, `1` initial تصريع, `2` supplied
ردف evidence for Basit's conditional cut darb, and `3` both. The caller supplies
these facts. Beat input does not establish rhyme letters or تصريع.

## Exit status

| Code | Meaning |
| --- | --- |
| `0` | Successful match/check or informational command; for `scan-text`, certified or ambiguous (`--skeleton`: unique or several); for `verify`, every record of either kind passes |
| `1` | No match in the selected profiles (`scan-text`: no reading fits, or with `--skeleton` no profile survives; `verify`: a record fails) |
| `2` | Argument, beat-syntax, text, file, profile or output write error; for `verify`, a file that is not format 1 (of either record kind) |
| `3` | `scan-text` only: too many readings to scan, or with `--skeleton` a search past its bound |

A closed stdout reader (`watad meters | head -3`) ends output only: the run
still finishes its computation and keeps the verdict code above. Any other write
error prints `watad: cannot write output: ...` on stderr and exits `2`.

Ordinary Arabic spelling is not accepted as beat syntax by `scan` and `poem`;
`scan-text` takes it. No-match is relative to the selected source convention
and, for `scan-text`, to the rule tables.
