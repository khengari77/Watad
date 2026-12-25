# Evaluation harness

`watad-eval` measures text → beats → meter against a gold file, with the
baselines of issue #1. It reads no network and is not part of the library
crates. Run it from the repository root:

```sh
cargo run -p watad-eval                       # the seed gold file
cargo run -p watad-eval -- --gold FILE        # another gold file
cargo run -p watad-eval -- --json FILE        # also write the summary
```

## What it runs

Each verse is read four ways:

- **gold**: the gold beats as they are. Its meter figures show what
  recognition does when the beats are right.
- **kitaba**: each hemistich through `watad_kitaba::convert` with the default
  choice at every site.
- **enumerated**: the verse through `watad_taqti::scan`, which reads it under
  every option at every choice site (up to `watad_taqti::CAP` sites) and
  recognizes each reading.
- **naive**: the baseline of issue #1. Each letter is one beat, `/` if a
  vowel or tanwin follows it and `0` otherwise; no rules.

Each pair of hemistichs then goes through `watad_matcher::recognize` over the
sixteen usage profiles, with no caller-supplied context, as the end-to-end
test of `watad-kitaba` does.

## What it reports

For each of the four:

- hemistichs read (kitaba refuses some), and exact hemistich beat matches;
  for enumerated, a hemistich is exact if one of its readings is;
- beat edits per gold beat: the Levenshtein distance to the gold, summed over
  the hemistichs read; for enumerated, from the reading closest to the gold
  (the first on a tie);
- per verse: certified (one meter), ambiguous (several), none, error
  (kitaba refused a hemistich), or too many readings (more choice sites than
  the cap; only enumerated has these);
- readings scanned, and how many of them fit a meter (one per verse read for
  the other three);
- meter accuracy on the certified verses. Ambiguous, none and error are
  abstentions; for ambiguous verses it also counts how often the label is
  among the meters.

Also: the majority-meter baseline (the most frequent label, first in the file
on a tie), kitaba faults by hemistich, and kitaba edits by the rule id of the
read beat; the same two for enumerated, where a hemistich with more sites than
the cap counts as the fault `TooMany`. An edit where the gold has a beat that the reading lacks has no
read beat and is counted as `missing`. The report lists every kitaba
hemistich that differs from the gold, and every verse's outcome.

Then the skeleton mode (`watad_taqti::skeleton`, kitaba-v1 "Missing
marks"), three times, each with marks taken away from the seed text by
`Strip`:

- **kept**: none; the vocalized text read as text whose marks may be
  missing (so a letter with a vowel may still lack a shadda, and an
  unmarked long vowel may be any letter);
- **endings**: every sukun, and every mark of each word's ending (its last
  letter that is not ا or ى, and what follows it), as much printed text
  leaves them out;
- **all**: every mark but the dagger alif (the seed has none).

For each: how many of the letters that can carry a mark (all but ا, ٱ, ى
and آ) carry none; how many of
kitaba's readings of the vocalized hemistichs (every choice vector) and of
the gold hemistichs are in the stripped text's set, which soundness requires
to be all of them; and per verse unique (one meter), several, none, error or
too many, with how often the unique meter is the label and how often the label
is among several, and the mean number of surviving meters. A unique meter is a
claim relative to the constraints U1–U8, not a reading, so the mode has no
beats to compare with the gold.

`--json` writes the same counts, with no rates, for diffing.
[`results/seed-v1.json`](results/seed-v1.json) is the summary of the seed, and
a test fails when it no longer matches. A change that moves a number
regenerates it with
`cargo run -p watad-eval -- --json tools/eval/results/seed-v1.json` and
reports the diff.

## Gold files

Tab-separated, UTF-8. Blank lines and lines that start with `#` are skipped.
The first other line names the columns. No text or beat cell may be empty:

| Column | Content |
| --- | --- |
| `id` | unique within the file |
| `meter` | the Arabic name of one of the sixteen meters, as `watad meters` prints it |
| `sadr`, `ajuz` | the text of each hemistich |
| `gold_sadr`, `gold_ajuz` | beats: `/` or `1` for متحرك, `0` for ساكن; spaces are ignored |
| `source` | where the text and the label come from |
| `check` | how the beats were checked |

[`gold/seed-v1.tsv`](gold/seed-v1.tsv) has 27 verses, at least one for each
meter: the meter keys commonly attributed to صفي الدين الحلي, and lines of
classical poems. Its header says how they were made.

## What it does not measure

- **Whether the rule table matches recitation.** The seed's beats were
  written out by an AI model applying the same table, then checked only by
  recognition. They are not human-adjudicated, so kitaba agreeing with them
  shows that the converter reproduces the table on these lines, not that the
  table reads poetry correctly. That needs a gold set read by people.
- **Diacritic density in real text.** Every seed verse is fully vocalized.
  The skeleton runs take marks away by fixed rules, which is not how printed
  text leaves them out, so their split by density is synthetic.
- **Accuracy against coverage.** There is no score to rank abstentions by.
- **Whether the other readings are right.** The gold has one reading per
  verse, the default one. Enumeration can only add meters; a reading that
  fits where the default does not is not checked against a recitation.
- **External corpora.** Ashaar, MetRec and APCD are not fetched: their
  licences are unstated, and their hosts could not be reached when this was
  written. A corpus converted to the format above can be passed with `--gold`.
- **Caller-supplied context.** Recognition runs with no context, so a verse
  whose form needs تصريع or ردف evidence is counted as none.
