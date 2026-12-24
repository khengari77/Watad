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
watad scan SADR AJUZ [--meter METER] [--circle] [--initial] [--context N]
```

```sh
watad scan '//0/0/0 //0/0/0' '//0/0/0 //0/0/0' --meter الهزج
```

Quote spaces. Without `--meter`, scans all usage profiles. `--circle` selects
unchanged generated forms, including unused rotations. Unused rotations require
that option. For a declared single-line form, pass `''` as AJUZ.

Matches show meter, profile family/revision, branch, class, original feet,
changes and half-open beat spans. Certificates replay before display.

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
| `0` | Successful match/check or informational command; for `scan-text`, certified or ambiguous |
| `1` | No match in the selected profiles (`scan-text`: no reading fits) |
| `2` | Argument, beat-syntax, text, file, profile or output write error |
| `3` | `scan-text` only: too many readings to scan |

A closed stdout reader (`watad meters | head -3`) ends output only: the run
still finishes its computation and keeps the verdict code above. Any other write
error prints `watad: cannot write output: ...` on stderr and exits `2`.

Ordinary Arabic spelling is not accepted as beat syntax by `scan` and `poem`;
`scan-text` takes it. No-match is relative to the selected source convention
and, for `scan-text`, to the rule tables.
