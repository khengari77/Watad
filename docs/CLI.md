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

## Verse recognition from text

```text
watad scan-text SADR AJUZ [--meter METER] [--circle] [--initial] [--context N]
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
hemistich has no site). Option 0 is kitaba's default. Before anything is
printed the scan replays: every reading against kitaba, every certificate
against its profile, and a too-many count against the verse's own sites. The
replay establishes the readings and the matches found; that no other profile
fits a reading is recognition's claim, not replayed.

```text
certified الطويل
reading 1 of 4 · الطويل
  صدر //0/0//0/0/0//0/0//0//0 · C2 «لِ» 0
  عجز //0/0//0/0/0//0///0//0 · C2 «لِ» 0
reading 2 of 4 · no meter
  صدر //0/0//0/0/0//0/0//0//0 · C2 «لِ» 0
  عجز //0/0//0/0/0//0///0// · C2 «لِ» 1
…
```

Text kitaba refuses is an error, printed on stderr with the hemistich, the
fault and its bytes: `عجز: Unsupported at bytes 0..12 «لَكُنْ»`.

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
| `0` | Successful match/check or informational command; for `scan-text`, certified or ambiguous; for `verify`, every record passes |
| `1` | No match in the selected profiles (`scan-text`: no reading fits; `verify`: a record fails) |
| `2` | Argument, beat-syntax, text, file, profile or output write error; for `verify`, a file that is not format 1 |
| `3` | `scan-text` only: too many readings to scan |

A closed stdout reader (`watad meters | head -3`) ends output only: the run
still finishes its computation and keeps the verdict code above. Any other write
error prints `watad: cannot write output: ...` on stderr and exits `2`.

Ordinary Arabic spelling is not accepted as beat syntax by `scan` and `poem`;
`scan-text` takes it. No-match is relative to the selected source convention
and, for `scan-text`, to the rule tables.
