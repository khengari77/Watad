//! The evaluation harness of issue #1, phase 4: text → beats → meter, measured
//! against a gold file.
//!
//! Each verse is read four ways. `gold` takes the gold beats as they are, so
//! its meter figures are what recognition does with right beats. `kitaba`
//! converts each hemistich with [`watad_kitaba::convert`] under the default
//! choices. `enumerated` scans every reading the choice sites allow, with
//! [`watad_taqti::scan`]. `naive` is the baseline of issue #1: a letter with a
//! vowel or tanwin is `/` and every other letter is `0`, with no rules. Each
//! pair of hemistichs then goes through [`watad_matcher::recognize`] over the
//! sixteen usage profiles, with no caller-supplied context, as the end-to-end
//! test of `watad-kitaba` does.
//!
//! [`skeleton`] runs the mode for text with missing marks
//! ([`watad_taqti::skeleton`]) on the verses with marks taken away by each
//! [`Strip`], and counts how often one meter survives and whether it is the
//! label.
//!
//! Nothing here reads the network. The gold format is described in
//! `tools/eval/README.md`.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;
use watad_daira::MeterName;
use watad_kitaba::Fault;
use watad_lugha::catalog;
use watad_lugha::meter::{MeterProfile, Scope};
use watad_types::Beat;

/// The columns of a gold file, in order.
pub const COLUMNS: [&str; 8] = [
    "id",
    "meter",
    "sadr",
    "ajuz",
    "gold_sadr",
    "gold_ajuz",
    "source",
    "check",
];

/// The seed gold file that ships with the harness.
pub const SEED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/gold/seed-v1.tsv");

/// The names of the two hemistichs, in order.
pub const HALVES: [&str; 2] = ["صدر", "عجز"];

/// One row of a gold file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verse {
    pub id: String,
    pub meter: MeterName,
    /// The صدر and the عجز.
    pub text: [String; 2],
    /// The gold beats of each.
    pub gold: [Vec<Beat>; 2],
    pub source: String,
    pub check: String,
}

/// The sixteen usage profiles, in catalog order.
pub fn profiles() -> Vec<MeterProfile> {
    catalog::meters()
        .filter_map(|m| catalog::hashimi(m).ok().flatten())
        .collect()
}

/// Reads a gold file. Blank lines and lines that start with `#` are skipped;
/// the first other line must name [`COLUMNS`], separated by tabs. A meter
/// must be one of `profiles`, and neither hemistich's text or gold beats may
/// be empty.
pub fn parse_gold(text: &str, profiles: &[MeterProfile]) -> Result<Vec<Verse>, String> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'));
    let Some((n, header)) = lines.next() else {
        return Err("no header row".into());
    };
    if !header.split('\t').eq(COLUMNS) {
        return Err(format!(
            "line {}: the header must be {}",
            n + 1,
            COLUMNS.join(" ")
        ));
    }
    let mut verses: Vec<Verse> = Vec::new();
    let mut ids = HashSet::new();
    for (n, line) in lines {
        let at = |what: String| format!("line {}: {what}", n + 1);
        let fields: Vec<&str> = line.split('\t').collect();
        let [id, meter, sadr, ajuz, gold_sadr, gold_ajuz, source, check] = fields[..] else {
            return Err(at(format!("{} fields, not 8", fields.len())));
        };
        if id.is_empty() || !ids.insert(id) {
            return Err(at(format!("the id {id:?} is empty or repeated")));
        }
        let Some(meter) = profiles
            .iter()
            .map(|p| p.definition().meter)
            .find(|m| m.name_ar() == meter)
        else {
            return Err(at(format!("no profile for the meter {meter:?}")));
        };
        let named = [("sadr", sadr), ("ajuz", ajuz)];
        if let Some((name, _)) = named.iter().find(|(_, cell)| cell.trim().is_empty()) {
            return Err(at(format!("the {name} cell is empty")));
        }
        let beats = |name: &str, cell: &str| match watad_matcher::parse(cell) {
            Ok(beats) if beats.is_empty() => Err(at(format!("the {name} cell has no beats"))),
            Ok(beats) => Ok(beats),
            Err(e) => Err(at(format!("{:?} is not a beat", e.character))),
        };
        verses.push(Verse {
            id: id.into(),
            meter,
            text: [sadr.into(), ajuz.into()],
            gold: [
                beats("gold_sadr", gold_sadr)?,
                beats("gold_ajuz", gold_ajuz)?,
            ],
            source: source.into(),
            check: check.into(),
        });
    }
    Ok(verses)
}

/// The naive baseline: one beat for each letter, `/` if a vowel or tanwin
/// follows it and `0` otherwise. Letters are those of the kitaba spec's input
/// alphabet; anything else is skipped.
pub fn naive(text: &str) -> Vec<Beat> {
    let mut out = Vec::new();
    for c in text.chars() {
        if matches!(c, 'ء'..='غ' | 'ف'..='ي' | 'ٱ') {
            out.push(Beat::Sakin);
        } else if matches!(c, '\u{64B}'..='\u{650}')
            && let Some(last) = out.last_mut()
        {
            *last = Beat::Mutaharrik;
        }
    }
    out
}

/// A hemistich as one system reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    pub beats: Vec<Beat>,
    /// The rule id of each beat, where the system keeps a trace.
    pub rules: Option<Vec<&'static str>>,
}

/// Why a hemistich has no beats: the kitaba fault and the text it names.
pub type Failure = (Fault, String);

/// A kitaba reading's beats, with the rule of each.
fn traced(reading: &watad_kitaba::Reading) -> Read {
    Read {
        beats: reading.beats(),
        rules: Some(
            reading
                .steps
                .iter()
                .filter(|s| s.beat.is_some())
                .map(|s| s.rule.id())
                .collect(),
        ),
    }
}

/// The kitaba fault of `e` and the text it names.
fn failure(text: &str, e: watad_kitaba::Error) -> Failure {
    (e.fault, text.get(e.start..e.end).unwrap_or("").into())
}

/// One hemistich through [`watad_kitaba::convert`] under the default choices.
pub fn kitaba(text: &str) -> Result<Read, Failure> {
    watad_kitaba::convert(text, &[])
        .map(|reading| traced(&reading))
        .map_err(|e| failure(text, e))
}

/// Why a hemistich has no readings to enumerate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// Kitaba refused a reading: the fault and the text it names.
    Fault(Failure),
    /// The hemistich alone has more choice sites than [`watad_taqti::CAP`].
    TooMany(usize),
}

impl Unread {
    /// The outcome of a verse with this hemistich.
    pub fn outcome(&self) -> Outcome {
        match self {
            Unread::Fault((f, _)) => Outcome::Error(*f),
            Unread::TooMany(sites) => Outcome::TooMany(*sites),
        }
    }
}

/// Every reading of one hemistich, as [`watad_taqti::Policy::readings`] gives them
/// with the whole cap as budget.
pub fn enumerate(text: &str) -> Result<Vec<Read>, Unread> {
    match watad_taqti::Policy::DEFAULT.readings(text, watad_taqti::CAP) {
        Ok(watad_taqti::Readings::All(all)) => Ok(all.iter().map(traced).collect()),
        Ok(watad_taqti::Readings::TooMany(sites)) => Err(Unread::TooMany(sites)),
        Err(e) => Err(Unread::Fault(failure(text, e))),
    }
}

/// One step of an alignment of read beats against gold beats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// The beats agree.
    Keep,
    /// The beats differ.
    Change,
    /// A read beat the gold does not have.
    Extra,
    /// A gold beat the reading does not have.
    Missing,
}

/// A shortest alignment of `read` against `gold` (Levenshtein). Where several
/// are shortest, the walk back from the ends takes a pairing before an extra
/// beat, and an extra beat before a missing one.
pub fn align(read: &[Beat], gold: &[Beat]) -> Vec<Op> {
    let (n, m) = (read.len(), gold.len());
    // d[i][j]: the edits from read[..i] to gold[..j].
    let mut d: Vec<Vec<usize>> = (0..=n).map(|i| (i..=i + m).collect()).collect();
    for i in 1..=n {
        for j in 1..=m {
            let pair = d[i - 1][j - 1] + usize::from(read[i - 1] != gold[j - 1]);
            d[i][j] = pair.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
        }
    }
    let (mut i, mut j) = (n, m);
    let mut ops = Vec::new();
    // Each step moves back by at least one beat, so n + m steps reach the
    // start; the bound keeps a wrong step from running on.
    for _ in 0..n + m {
        if i == 0 && j == 0 {
            break;
        }
        if i > 0 && j > 0 {
            let differ = read[i - 1] != gold[j - 1];
            if d[i][j] == d[i - 1][j - 1] + usize::from(differ) {
                ops.push(if differ { Op::Change } else { Op::Keep });
                i -= 1;
                j -= 1;
                continue;
            }
        }
        if i > 0 && d[i][j] == d[i - 1][j] + 1 {
            ops.push(Op::Extra);
            i -= 1;
        } else {
            ops.push(Op::Missing);
            j -= 1;
        }
    }
    ops.reverse();
    ops
}

/// The edits in an alignment.
pub fn distance(ops: &[Op]) -> usize {
    ops.iter().filter(|op| **op != Op::Keep).count()
}

/// The rule id of each changed or extra read beat, and `missing` for each
/// missing gold beat. `rules` has one id for each read beat.
pub fn blame(ops: &[Op], rules: &[&'static str]) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut k = 0;
    for op in ops {
        match op {
            Op::Missing => out.push("missing"),
            Op::Keep => k += 1,
            Op::Change | Op::Extra => {
                out.push(rules.get(k).copied().unwrap_or("?"));
                k += 1;
            }
        }
    }
    out
}

/// What recognition says of a verse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Kitaba refused a hemistich; the fault is the صدر's if both were
    /// refused.
    Error(Fault),
    /// No profile fits.
    None,
    /// Exactly one meter fits.
    Certified(MeterName),
    /// Several meters fit, in profile order.
    Ambiguous(Vec<MeterName>),
    /// The verse has this many choice sites, more than
    /// [`watad_taqti::CAP`]; nothing was scanned.
    TooMany(usize),
}

impl Outcome {
    /// One line: `certified الطويل`, `ambiguous الرجز الكامل`, `none`,
    /// `too many 13`, or `error Unsupported`.
    pub fn describe(&self) -> String {
        match self {
            Outcome::Error(fault) => format!("error {fault:?}"),
            Outcome::None => "none".into(),
            Outcome::Certified(m) => format!("certified {}", m.name_ar()),
            Outcome::Ambiguous(ms) => {
                let names: Vec<_> = ms.iter().map(|m| m.name_ar()).collect();
                format!("ambiguous {}", names.join(" "))
            }
            Outcome::TooMany(sites) => format!("too many {sites}"),
        }
    }
}

/// The meters that fit a pair of hemistichs, over `profiles`, with no
/// caller-supplied context.
pub fn recognize(
    profiles: &[MeterProfile],
    sadr: &[Beat],
    ajuz: &[Beat],
) -> Result<Outcome, String> {
    // `initial` is moot while `context` is 0: every initial-only form of the
    // catalog also needs the تصريع context.
    let scope = Scope {
        context: 0,
        initial: false,
    };
    let found = watad_matcher::recognize(profiles, scope, sadr, ajuz).map_err(|e| e.to_string())?;
    let meters: Vec<_> = found
        .iter()
        .map(|m| profiles[m.profile].definition().meter)
        .collect();
    Ok(match meters[..] {
        [] => Outcome::None,
        [m] => Outcome::Certified(m),
        _ => Outcome::Ambiguous(meters),
    })
}

/// What [`watad_taqti::scan`] says of a verse given as text, how many
/// readings it scanned, and how many of those fit a profile.
pub fn scan(
    profiles: &[MeterProfile],
    text: &[String; 2],
) -> Result<(Outcome, usize, usize), String> {
    let scope = Scope {
        context: 0,
        initial: false,
    };
    let result = match watad_taqti::scan(profiles, scope, &text[0], &text[1]) {
        Ok(result) => result,
        Err(watad_taqti::Error::Text { error, .. }) => {
            return Ok((Outcome::Error(error.fault), 0, 0));
        }
        Err(watad_taqti::Error::Profile(e)) => return Err(e.to_string()),
    };
    let outcome = match result.outcome {
        watad_taqti::Outcome::Certified(m) => Outcome::Certified(m),
        watad_taqti::Outcome::Ambiguous(ms) => Outcome::Ambiguous(ms),
        watad_taqti::Outcome::None => Outcome::None,
        watad_taqti::Outcome::TooMany { sites } => Outcome::TooMany(sites),
    };
    let fitting = result
        .candidates
        .iter()
        .filter(|c| !c.matches.is_empty())
        .count();
    Ok((outcome, result.candidates.len(), fitting))
}

/// The ways a verse is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Gold,
    Kitaba,
    Enumerated,
    Naive,
}

impl System {
    /// In the order of the report's columns.
    pub const ALL: [System; 4] = [
        System::Gold,
        System::Kitaba,
        System::Enumerated,
        System::Naive,
    ];

    /// Hemistich `half` of `verse`: one reading, or every reading for
    /// [`System::Enumerated`].
    pub fn read(self, verse: &Verse, half: usize) -> Result<Vec<Read>, Unread> {
        match self {
            System::Gold => Ok(vec![Read {
                beats: verse.gold[half].clone(),
                rules: None,
            }]),
            System::Kitaba => kitaba(&verse.text[half])
                .map(|read| vec![read])
                .map_err(Unread::Fault),
            System::Enumerated => enumerate(&verse.text[half]),
            System::Naive => Ok(vec![Read {
                beats: naive(&verse.text[half]),
                rules: None,
            }]),
        }
    }
}

/// The counts for one system. Rates are left to the reader of the summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Score {
    pub hemistichs: usize,
    /// Hemistichs with beats.
    pub read: usize,
    /// Hemistichs whose beats equal the gold; for `enumerated`, hemistichs
    /// with a reading whose beats equal the gold.
    pub exact: usize,
    /// Edits from the read beats to the gold, over the hemistichs read; for
    /// `enumerated`, from the reading closest to the gold, the first in
    /// enumeration order on a tie.
    pub edits: usize,
    /// Gold beats of the hemistichs read.
    pub gold_beats: usize,
    pub verses: usize,
    pub certified: usize,
    /// Certified verses whose meter is the label.
    pub certified_right: usize,
    pub ambiguous: usize,
    /// Ambiguous verses whose meters include the label.
    pub ambiguous_with_label: usize,
    pub none: usize,
    pub error: usize,
    pub too_many: usize,
    /// Pairs of hemistich readings recognized, over all verses.
    pub readings: usize,
    /// Those of [`Score::readings`] that fit a profile.
    pub fitting: usize,
    /// Hemistichs without beats, by kitaba fault, or `TooMany`.
    pub faults: BTreeMap<String, usize>,
    /// Edits, by the rule id of the read beat, or `missing`.
    pub rules: BTreeMap<String, usize>,
}

/// The most frequent label, first in the file on a tie, and how many verses
/// carry it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Majority {
    pub meter: String,
    pub right: usize,
}

/// One verse's outcome under each system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub gold: String,
    pub kitaba: String,
    pub enumerated: String,
    pub naive: String,
}

/// The machine-readable result of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// The gold file's name.
    pub file: String,
    pub verses: usize,
    pub gold: Score,
    pub kitaba: Score,
    pub enumerated: Score,
    pub naive: Score,
    pub majority: Option<Majority>,
    pub rows: Vec<Row>,
    /// Each kitaba hemistich that differs from the gold.
    pub disagreements: Vec<String>,
    /// The skeleton mode, once for each [`Strip`].
    pub skeleton: Vec<Skeleton>,
}

/// Which marks the skeleton runs take away before they read a verse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strip {
    /// None: the vocalized text, read as text whose marks may be missing.
    Kept,
    /// Every sukun, and every mark of each word's ending: its last letter
    /// that is not ا or ى, and what follows it.
    Endings,
    /// Every mark but the dagger alif, which the mode reads as written.
    All,
}

impl Strip {
    /// In the order of the report's columns.
    pub const ALL: [Strip; 3] = [Strip::Kept, Strip::Endings, Strip::All];

    pub const fn name(self) -> &'static str {
        match self {
            Strip::Kept => "kept",
            Strip::Endings => "endings",
            Strip::All => "all",
        }
    }

    /// `text` with the marks of this setting taken away.
    pub fn apply(self, text: &str) -> String {
        let mark = |c: char| ('\u{64B}'..='\u{652}').contains(&c);
        match self {
            Strip::Kept => text.into(),
            Strip::All => text.chars().filter(|c| !mark(*c)).collect(),
            Strip::Endings => text
                .split(' ')
                .map(|word| {
                    let chars: Vec<char> = word.chars().collect();
                    // The ending: the last letter that is not ا or ى, and
                    // what follows it.
                    let cut = chars
                        .iter()
                        .rposition(|c| !mark(*c) && !matches!(c, 'ا' | 'ى' | '\u{640}' | '\u{670}'))
                        .unwrap_or(chars.len());
                    let (stem, ending) = chars.split_at(cut);
                    stem.iter()
                        .filter(|c| **c != '\u{652}')
                        .chain(ending.iter().filter(|c| !mark(**c)))
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}

/// The skeleton mode under one [`Strip`] setting, over every verse. Rates
/// are left to the reader of the summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Skeleton {
    pub strip: String,
    pub verses: usize,
    /// Letters of the stripped text that can carry a mark, and those that
    /// carry none, over the hemistichs the mode reads.
    pub markable: usize,
    pub unmarked: usize,
    /// Kitaba's readings of the vocalized hemistichs under every choice
    /// vector, and those whose beats are in the stripped text's set.
    pub readings: usize,
    pub held: usize,
    /// Gold hemistichs whose beats are in the set.
    pub hemistichs: usize,
    pub gold_held: usize,
    pub unique: usize,
    /// Unique verses whose meter is the label.
    pub unique_right: usize,
    pub several: usize,
    /// Verses with several meters, the label among them.
    pub several_with_label: usize,
    pub none: usize,
    pub error: usize,
    pub too_many: usize,
    /// Surviving meters, summed over the verses that have an outcome.
    pub meters: usize,
    pub rows: Vec<SkeletonRow>,
}

/// One verse's outcome in the skeleton mode: `unique الطويل`, `several …`,
/// `none`, `too many`, or `error FAULT`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkeletonRow {
    pub id: String,
    pub outcome: String,
}

/// Every reading of `text` under every choice vector, or none if kitaba
/// refuses it or it has more than [`watad_taqti::CAP`] sites.
fn every_reading(text: &str) -> Vec<Vec<Beat>> {
    match watad_taqti::Policy::DEFAULT.readings(text, watad_taqti::CAP) {
        Ok(watad_taqti::Readings::All(all)) => all.iter().map(|r| r.beats()).collect(),
        _ => Vec::new(),
    }
}

/// Runs the skeleton mode on every verse with the marks of `strip` taken
/// away, with no caller-supplied context, under the search cap `cap`
/// ([`watad_taqti::skeleton::WORK`] in [`evaluate`]).
pub fn skeleton(
    strip: Strip,
    verses: &[Verse],
    profiles: &[MeterProfile],
    cap: usize,
) -> Result<Skeleton, String> {
    let scope = Scope {
        context: 0,
        initial: false,
    };
    let mut out = Skeleton {
        strip: strip.name().into(),
        ..Skeleton::default()
    };
    for verse in verses {
        out.verses += 1;
        let text = [strip.apply(&verse.text[0]), strip.apply(&verse.text[1])];
        for ((stripped, vocalized), gold) in text.iter().zip(&verse.text).zip(&verse.gold) {
            let Ok(set) = watad_kitaba::skeleton(stripped) else {
                continue;
            };
            out.markable += set.markable();
            out.unmarked += set.unmarked();
            out.hemistichs += 1;
            out.gold_held += usize::from(set.accepts(gold));
            for beats in every_reading(vocalized) {
                out.readings += 1;
                out.held += usize::from(set.accepts(&beats));
            }
        }
        let outcome =
            match watad_taqti::skeleton::scan_with(profiles, scope, &text[0], &text[1], cap) {
                Ok(result) => {
                    use watad_taqti::skeleton::Outcome as O;
                    match &result.outcome {
                        O::Unique(m) => {
                            out.unique += 1;
                            out.meters += 1;
                            out.unique_right += usize::from(*m == verse.meter);
                            format!("unique {}", m.name_ar())
                        }
                        O::Several(ms) => {
                            out.several += 1;
                            out.meters += ms.len();
                            out.several_with_label += usize::from(ms.contains(&verse.meter));
                            let names: Vec<_> = ms.iter().map(|m| m.name_ar()).collect();
                            format!("several {}", names.join(" "))
                        }
                        O::None => {
                            out.none += 1;
                            "none".into()
                        }
                        O::TooMany { .. } => {
                            out.too_many += 1;
                            "too many".into()
                        }
                    }
                }
                Err(watad_taqti::Error::Text { error, .. }) => {
                    out.error += 1;
                    format!("error {:?}", error.fault)
                }
                Err(watad_taqti::Error::Profile(e)) => return Err(e.to_string()),
            };
        out.rows.push(SkeletonRow {
            id: verse.id.clone(),
            outcome,
        });
    }
    Ok(out)
}

fn beats(beats: &[Beat]) -> String {
    beats.iter().map(|b| b.symbol()).collect()
}

/// The most frequent label, first in `verses` on a tie.
pub fn majority(verses: &[Verse]) -> Option<Majority> {
    // Labels in first-seen order, with their counts.
    let mut counts: Vec<(MeterName, usize)> = Vec::new();
    for v in verses {
        match counts.iter_mut().find(|(m, _)| *m == v.meter) {
            Some((_, n)) => *n += 1,
            None => counts.push((v.meter, 1)),
        }
    }
    let mut best: Option<(MeterName, usize)> = None;
    for (m, count) in counts {
        if best.is_none_or(|(_, n)| count > n) {
            best = Some((m, count));
        }
    }
    best.map(|(m, right)| Majority {
        meter: m.name_ar().into(),
        right,
    })
}

/// Scores one verse under `system`, adds it to `score`, and returns its
/// outcome. Each kitaba hemistich that differs from the gold is added to
/// `notes`.
pub fn score_verse(
    system: System,
    verse: &Verse,
    profiles: &[MeterProfile],
    score: &mut Score,
    notes: &mut Vec<String>,
) -> Result<Outcome, String> {
    score.verses += 1;
    let reads = [system.read(verse, 0), system.read(verse, 1)];
    for (half, read) in reads.iter().enumerate() {
        score.hemistichs += 1;
        let gold = &verse.gold[half];
        let note = |what: String| format!("{} {}: {what}", verse.id, HALVES[half]);
        match read {
            Ok(reads) => {
                score.read += 1;
                // The reading closest to the gold, the first on a tie.
                let mut best: Option<(&Read, Vec<Op>)> = None;
                for read in reads {
                    let ops = align(&read.beats, gold);
                    if best
                        .as_ref()
                        .is_none_or(|(_, b)| distance(&ops) < distance(b))
                    {
                        best = Some((read, ops));
                    }
                }
                let Some((read, ops)) = best else {
                    continue;
                };
                score.edits += distance(&ops);
                score.gold_beats += gold.len();
                if read.beats == *gold {
                    score.exact += 1;
                } else if system == System::Kitaba {
                    notes.push(note(format!(
                        "read {}, gold {}",
                        beats(&read.beats),
                        beats(gold)
                    )));
                }
                if let Some(rules) = &read.rules {
                    for rule in blame(&ops, rules) {
                        *score.rules.entry(rule.into()).or_default() += 1;
                    }
                }
            }
            Err(Unread::Fault((f, at))) => {
                *score.faults.entry(format!("{f:?}")).or_default() += 1;
                if system == System::Kitaba {
                    notes.push(note(format!("{f:?} at «{at}»")));
                }
            }
            Err(Unread::TooMany(_)) => {
                *score.faults.entry("TooMany".into()).or_default() += 1;
            }
        }
    }
    let outcome = if system == System::Enumerated {
        let (outcome, readings, fitting) = scan(profiles, &verse.text)?;
        score.readings += readings;
        score.fitting += fitting;
        outcome
    } else {
        match &reads {
            [Ok(sadr), Ok(ajuz)] => {
                score.readings += 1;
                recognize(profiles, &sadr[0].beats, &ajuz[0].beats)?
            }
            [Err(e), _] | [_, Err(e)] => e.outcome(),
        }
    };
    match &outcome {
        Outcome::Error(_) => score.error += 1,
        Outcome::None => score.none += 1,
        Outcome::TooMany(_) => score.too_many += 1,
        Outcome::Certified(m) => {
            score.fitting += usize::from(system != System::Enumerated);
            score.certified += 1;
            score.certified_right += usize::from(*m == verse.meter);
        }
        Outcome::Ambiguous(ms) => {
            score.fitting += usize::from(system != System::Enumerated);
            score.ambiguous += 1;
            score.ambiguous_with_label += usize::from(ms.contains(&verse.meter));
        }
    }
    Ok(outcome)
}

/// Scores every verse under every [`System`].
pub fn evaluate(
    file: &str,
    verses: &[Verse],
    profiles: &[MeterProfile],
) -> Result<Summary, String> {
    let mut scores: [Score; 4] = Default::default();
    let mut rows = Vec::new();
    let mut disagreements = Vec::new();
    for verse in verses {
        let mut outcomes = Vec::new();
        for (system, score) in System::ALL.into_iter().zip(&mut scores) {
            let outcome = score_verse(system, verse, profiles, score, &mut disagreements)?;
            outcomes.push(outcome.describe());
        }
        let [gold, kitaba, enumerated, naive] =
            <[String; 4]>::try_from(outcomes).expect("four systems");
        rows.push(Row {
            id: verse.id.clone(),
            label: verse.meter.name_ar().into(),
            gold,
            kitaba,
            enumerated,
            naive,
        });
    }
    let [gold, kitaba, enumerated, naive] = scores;
    let skeleton = Strip::ALL
        .iter()
        .map(|strip| self::skeleton(*strip, verses, profiles, watad_taqti::skeleton::WORK))
        .collect::<Result<_, _>>()?;
    Ok(Summary {
        file: file.into(),
        verses: verses.len(),
        gold,
        kitaba,
        enumerated,
        naive,
        majority: majority(verses),
        rows,
        disagreements,
        skeleton,
    })
}

/// `a/b` and its percentage, or `a/0`.
pub fn ratio(a: usize, b: usize) -> String {
    if b == 0 {
        return format!("{a}/0");
    }
    format!("{a}/{b} ({:.1}%)", 100.0 * a as f64 / b as f64)
}

/// A row of the report: its name, and its cell for one system.
type Line = (&'static str, fn(&Score) -> String);

/// The plain report.
pub fn report(s: &Summary) -> String {
    let mut out = String::new();
    let systems = [&s.gold, &s.kitaba, &s.enumerated, &s.naive];
    let _ = writeln!(
        out,
        "watad-eval · {} · {} verses · no split by diacritic density yet\n",
        s.file, s.verses
    );
    let _ = writeln!(
        out,
        "{:<30}{:<20}{:<20}{:<20}naive",
        "", "gold", "kitaba", "enumerated"
    );
    let lines: [Line; 12] = [
        ("hemistichs read", |x| ratio(x.read, x.hemistichs)),
        ("exact hemistich beats", |x| ratio(x.exact, x.hemistichs)),
        ("beat edits / gold beats", |x| ratio(x.edits, x.gold_beats)),
        ("certified", |x| ratio(x.certified, x.verses)),
        ("ambiguous", |x| ratio(x.ambiguous, x.verses)),
        ("none", |x| ratio(x.none, x.verses)),
        ("error", |x| ratio(x.error, x.verses)),
        ("too many readings", |x| ratio(x.too_many, x.verses)),
        ("readings scanned", |x| x.readings.to_string()),
        ("readings that fit a meter", |x| {
            ratio(x.fitting, x.readings)
        }),
        ("meter right when certified", |x| {
            ratio(x.certified_right, x.certified)
        }),
        ("label among ambiguous", |x| {
            ratio(x.ambiguous_with_label, x.ambiguous)
        }),
    ];
    for (name, f) in lines {
        let _ = write!(out, "{name:<30}");
        for (k, x) in systems.iter().enumerate() {
            let cell = f(x);
            if k + 1 < systems.len() {
                let _ = write!(out, "{cell:<20}");
            } else {
                let _ = writeln!(out, "{cell}");
            }
        }
    }
    if let Some(m) = &s.majority {
        let _ = writeln!(
            out,
            "\nmajority meter baseline ({}): {}",
            m.meter,
            ratio(m.right, s.verses)
        );
    }
    let counts = |map: &BTreeMap<String, usize>| {
        let parts: Vec<_> = map.iter().map(|(k, n)| format!("{k} {n}")).collect();
        if parts.is_empty() {
            "none".to_string()
        } else {
            parts.join(", ")
        }
    };
    let _ = writeln!(
        out,
        "kitaba faults by hemistich: {}",
        counts(&s.kitaba.faults)
    );
    let _ = writeln!(out, "kitaba edits by rule: {}", counts(&s.kitaba.rules));
    let _ = writeln!(
        out,
        "enumerated faults by hemistich: {}",
        counts(&s.enumerated.faults)
    );
    let _ = writeln!(
        out,
        "enumerated edits by rule (closest reading): {}",
        counts(&s.enumerated.rules)
    );
    let _ = writeln!(out, "\nkitaba disagreements:");
    if s.disagreements.is_empty() {
        let _ = writeln!(out, "  none");
    }
    for d in &s.disagreements {
        let _ = writeln!(out, "  {d}");
    }
    let _ = writeln!(out, "\nverses (label: gold | kitaba | enumerated | naive):");
    for r in &s.rows {
        let _ = writeln!(
            out,
            "  {} ({}): {} | {} | {} | {}",
            r.id, r.label, r.gold, r.kitaba, r.enumerated, r.naive
        );
    }
    skeleton_report(s, &mut out);
    out
}

/// A row of the skeleton table: its name, and its cell for one setting.
type SkeletonLine = (&'static str, fn(&Skeleton) -> String);

/// The skeleton runs, one column for each [`Strip`].
fn skeleton_report(s: &Summary, out: &mut String) {
    let _ = writeln!(
        out,
        "\nskeleton mode, marks taken away (a unique meter is a claim relative to \
         kitaba-v1's constraints U1-U8, not a reading):\n"
    );
    let _ = write!(out, "{:<30}", "");
    for (k, x) in s.skeleton.iter().enumerate() {
        if k + 1 < s.skeleton.len() {
            let _ = write!(out, "{:<20}", x.strip);
        } else {
            let _ = write!(out, "{}", x.strip);
        }
    }
    let _ = writeln!(out);
    let lines: [SkeletonLine; 11] = [
        ("letters with no mark", |x| ratio(x.unmarked, x.markable)),
        ("readings in the set", |x| ratio(x.held, x.readings)),
        ("gold beats in the set", |x| {
            ratio(x.gold_held, x.hemistichs)
        }),
        ("unique", |x| ratio(x.unique, x.verses)),
        ("meter right when unique", |x| {
            ratio(x.unique_right, x.unique)
        }),
        ("several", |x| ratio(x.several, x.verses)),
        ("label among several", |x| {
            ratio(x.several_with_label, x.several)
        }),
        ("none", |x| ratio(x.none, x.verses)),
        ("error", |x| ratio(x.error, x.verses)),
        ("too many", |x| ratio(x.too_many, x.verses)),
        ("meters per verse", |x| {
            let n = x.unique + x.several + x.none;
            if n == 0 {
                format!("{}/0", x.meters)
            } else {
                format!("{}/{n} ({:.1})", x.meters, x.meters as f64 / n as f64)
            }
        }),
    ];
    for (name, f) in lines {
        let _ = write!(out, "{name:<30}");
        for (k, x) in s.skeleton.iter().enumerate() {
            let cell = f(x);
            if k + 1 < s.skeleton.len() {
                let _ = write!(out, "{cell:<20}");
            } else {
                let _ = write!(out, "{cell}");
            }
        }
        let _ = writeln!(out);
    }
    let names: Vec<_> = s.skeleton.iter().map(|x| x.strip.as_str()).collect();
    let _ = writeln!(out, "\nskeleton verses (label: {}):", names.join(" | "));
    for (i, r) in s.rows.iter().enumerate() {
        let cells: Vec<_> = s
            .skeleton
            .iter()
            .map(|x| x.rows.get(i).map_or("", |r| r.outcome.as_str()))
            .collect();
        let _ = writeln!(out, "  {} ({}): {}", r.id, r.label, cells.join(" | "));
    }
}

/// The summary as pretty JSON, ending with a line break.
pub fn json(s: &Summary) -> String {
    let mut text = serde_json::to_string_pretty(s).expect("a summary serializes");
    text.push('\n');
    text
}

pub const USAGE: &str = "usage: watad-eval [--gold FILE] [--json FILE]";

/// The command line: reads the gold file (the seed by default), writes the
/// report to `out` and, with `--json`, the summary to a file.
pub fn run(
    args: impl IntoIterator<Item = String>,
    out: &mut impl std::io::Write,
) -> Result<(), String> {
    let mut gold = SEED.to_string();
    let mut json_path = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let value = args.next().ok_or(USAGE)?;
        match arg.as_str() {
            "--gold" => gold = value,
            "--json" => json_path = Some(value),
            _ => return Err(USAGE.into()),
        }
    }
    let text = std::fs::read_to_string(&gold).map_err(|e| format!("{gold}: {e}"))?;
    let profiles = profiles();
    let verses = parse_gold(&text, &profiles).map_err(|e| format!("{gold}: {e}"))?;
    let file = Path::new(&gold)
        .file_name()
        .map_or(gold.clone(), |f| f.to_string_lossy().into_owned());
    let summary = evaluate(&file, &verses, &profiles)?;
    out.write_all(report(&summary).as_bytes())
        .map_err(|e| format!("cannot write the report: {e}"))?;
    if let Some(path) = json_path {
        std::fs::write(&path, json(&summary)).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Beat::{Mutaharrik as M, Sakin as S};
    use Op::{Change, Extra, Keep, Missing};

    const HEADER: &str = "id\tmeter\tsadr\tajuz\tgold_sadr\tgold_ajuz\tsource\tcheck";
    const SADR: &str = "قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ";
    const AJUZ: &str = "بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ";
    const GOLD: [&str; 2] = ["//0/0 //0/0/0 //0/0 //0//0", "//0/0 //0/0/0 //0/ //0//0"];

    fn b(text: &str) -> Vec<Beat> {
        watad_matcher::parse(text).unwrap()
    }

    fn row(id: &str, meter: &str, text: [&str; 2], gold: [&str; 2]) -> String {
        [id, meter, text[0], text[1], gold[0], gold[1], "src", "chk"].join("\t")
    }

    fn gold(rows: &[String]) -> Result<Vec<Verse>, String> {
        let text = format!("# note\n\n{HEADER}\n{}\n", rows.join("\n"));
        parse_gold(&text, &profiles())
    }

    fn imru(id: &str, meter: &str, gold: [&str; 2]) -> Verse {
        let rows = [row(id, meter, [SADR, AJUZ], gold)];
        self::gold(&rows).unwrap().remove(0)
    }

    #[test]
    fn the_sixteen_profiles_are_loaded() {
        let names: Vec<_> = profiles()
            .iter()
            .map(|p| p.definition().meter.name_ar())
            .collect();
        assert_eq!(names.len(), 16);
        assert_eq!(names[0], "الطويل");
    }

    #[test]
    fn a_gold_file_is_read_with_its_comments_skipped() {
        let verse = imru("v1", "الطويل", GOLD);
        assert_eq!(
            verse,
            Verse {
                id: "v1".into(),
                meter: MeterName::Tawil,
                text: [SADR.into(), AJUZ.into()],
                gold: [b(GOLD[0]), b(GOLD[1])],
                source: "src".into(),
                check: "chk".into(),
            }
        );
        let two = [
            row("a", "الطويل", ["x", "y"], ["/0", "0"]),
            row("b", "الهزج", ["x", "y"], ["/", "/"]),
        ];
        assert_eq!(gold(&two).unwrap().len(), 2);
        // A line of spaces is blank, not a row.
        let text = format!("{HEADER}\n   \n{}\n", two[0]);
        assert_eq!(parse_gold(&text, &profiles()).unwrap().len(), 1);
    }

    #[test]
    fn a_bad_gold_file_names_its_line() {
        let p = profiles();
        assert_eq!(parse_gold("# only\n\n", &p), Err("no header row".into()));
        let header = parse_gold("id\tmeter\n", &p).unwrap_err();
        assert!(
            header.starts_with("line 1: the header must be id meter sadr"),
            "{header}"
        );
        let short = format!("{HEADER}\na\tالطويل\n");
        assert_eq!(
            parse_gold(&short, &p),
            Err("line 2: 2 fields, not 8".into())
        );
        let ok = row("a", "الطويل", ["x", "y"], ["/", "/"]);
        let cases = [
            (
                row("", "الطويل", ["x", "y"], ["/", "/"]),
                "the id \"\" is empty or repeated",
            ),
            (
                row("b", "المستطيل", ["x", "y"], ["/", "/"]),
                "no profile for the meter \"المستطيل\"",
            ),
            (
                row("b", "الطويل", ["x", "y"], ["/", "/x"]),
                "'x' is not a beat",
            ),
            (ok.clone(), "the id \"a\" is empty or repeated"),
            (
                row("b", "الطويل", ["", "y"], ["/", "/"]),
                "the sadr cell is empty",
            ),
            (
                row("b", "الطويل", ["x", " "], ["/", "/"]),
                "the ajuz cell is empty",
            ),
            (
                row("b", "الطويل", ["x", "y"], ["", "/0"]),
                "the gold_sadr cell has no beats",
            ),
            (
                row("b", "الطويل", ["x", "y"], ["/", "  "]),
                "the gold_ajuz cell has no beats",
            ),
        ];
        for (bad, message) in cases {
            let rows = [ok.clone(), bad];
            assert_eq!(gold(&rows), Err(format!("line 5: {message}")));
        }
    }

    #[test]
    fn the_naive_baseline_moves_only_a_letter_with_a_vowel() {
        // ٱ and the article, the long vowel, sukun, shadda and tanwin: every
        // letter is one beat.
        assert_eq!(naive("ٱلْكِتَابُ"), [S, S, M, M, S, M]);
        assert_eq!(naive("رَبٌّ مِنًى"), [M, M, M, M, S]);
        assert_eq!(naive("بِكُمْ"), b("//0"));
        assert_eq!(naive("ـَ x قَ"), [M]);
        assert_eq!(naive("غف"), [S, S]);
    }

    #[test]
    fn kitaba_keeps_the_rule_of_each_beat_or_names_the_fault() {
        let read = kitaba("بِكُمْ").unwrap();
        assert_eq!(read.beats, b("//0"));
        assert_eq!(read.rules, Some(vec!["K01", "K01", "K02"]));
        let read = kitaba("قَالَ").unwrap();
        assert_eq!(read.rules, Some(vec!["K01", "K05", "K01", "K17"]));
        let read = kitaba("كِتَابًا").unwrap();
        assert_eq!(read.rules, Some(vec!["K01", "K01", "K05", "K01", "K04"]));
        let read = kitaba("هَذَا").unwrap();
        assert_eq!(read.rules, Some(vec!["K01", "L01", "K01", "K05"]));
        assert_eq!(kitaba("لَكُنَّا"), Err((Fault::Unsupported, "لَكُنَّا".into())));
        assert_eq!(kitaba("قَ1"), Err((Fault::Unknown, "1".into())));
    }

    #[test]
    fn an_alignment_is_shortest_and_prefers_pairs() {
        assert_eq!(align(&b("/0/"), &b("/0/")), [Keep, Keep, Keep]);
        assert_eq!(align(&b("/0/"), &b("/00")), [Keep, Keep, Change]);
        assert_eq!(align(&b("/0/0"), &b("/0")), [Extra, Extra, Keep, Keep]);
        assert_eq!(align(&b("/0"), &b("/0/0")), [Missing, Missing, Keep, Keep]);
        assert_eq!(align(&b("//0"), &b("/0")), [Extra, Keep, Keep]);
        assert_eq!(align(&b("0"), &b("/")), [Change]);
        assert_eq!(align(&[], &b("/")), [Missing]);
        assert_eq!(align(&b("0"), &[]), [Extra]);
        assert_eq!(align(&[], &[]), []);
        // From the ends back: a pair before an extra beat, and an extra
        // before a missing one.
        assert_eq!(align(&b("0/"), &b("/0")), [Change, Change]);
        let shifted = [Missing, Keep, Keep, Keep, Keep, Extra];
        assert_eq!(align(&b("/0/0/"), &b("0/0/0")), shifted);
        assert_eq!(align(&b("0/0/0"), &b("/0/0/")), shifted);
        assert_eq!(distance(&[Keep, Change, Extra, Missing, Keep]), 3);
        assert_eq!(distance(&[]), 0);
    }

    #[test]
    fn an_edit_is_blamed_on_the_rule_of_its_read_beat() {
        let rules = ["K01", "K02", "K03", "K04"];
        let ops = [Keep, Change, Missing, Extra, Keep];
        assert_eq!(blame(&ops, &rules), ["K02", "missing", "K03"]);
        assert_eq!(blame(&[Extra, Extra], &["K09"]), ["K09", "?"]);
        assert!(blame(&[Keep, Keep], &rules).is_empty());
    }

    #[test]
    fn an_outcome_describes_itself_in_one_line() {
        assert_eq!(Outcome::Error(Fault::Marks).describe(), "error Marks");
        assert_eq!(Outcome::None.describe(), "none");
        assert_eq!(
            Outcome::Certified(MeterName::Tawil).describe(),
            "certified الطويل"
        );
        let both = Outcome::Ambiguous(vec![MeterName::Kamil, MeterName::Rajaz]);
        assert_eq!(both.describe(), "ambiguous الكامل الرجز");
    }

    #[test]
    fn recognition_is_certified_ambiguous_or_none() {
        let p = profiles();
        let tawil = recognize(&p, &b(GOLD[0]), &b(GOLD[1])).unwrap();
        assert_eq!(tawil, Outcome::Certified(MeterName::Tawil));
        let rajaz = b("/0/0//0 /0/0//0 /0/0//0");
        let both = recognize(&p, &rajaz, &rajaz).unwrap();
        assert_eq!(
            both,
            Outcome::Ambiguous(vec![MeterName::Kamil, MeterName::Rajaz])
        );
        assert_eq!(recognize(&p, &b("/"), &b("/")).unwrap(), Outcome::None);
    }

    #[test]
    fn majority_takes_the_most_frequent_label_and_the_first_on_a_tie() {
        let rows = [
            row("a", "الهزج", ["x", "y"], ["/", "/"]),
            row("b", "الطويل", ["x", "y"], ["/", "/"]),
            row("c", "الطويل", ["x", "y"], ["/", "/"]),
            row("d", "الهزج", ["x", "y"], ["/", "/"]),
            row("e", "الرجز", ["x", "y"], ["/", "/"]),
        ];
        let verses = gold(&rows).unwrap();
        let hazaj = Some(Majority {
            meter: "الهزج".into(),
            right: 2,
        });
        assert_eq!(majority(&verses), hazaj);
        let tawil = Some(Majority {
            meter: "الطويل".into(),
            right: 2,
        });
        assert_eq!(majority(&verses[1..]), tawil);
        assert_eq!(majority(&verses[4..]).unwrap().right, 1);
        assert_eq!(majority(&[]), None);
    }

    #[test]
    fn a_verse_read_right_is_counted_once_in_each_column() {
        let p = profiles();
        let verse = imru("v", "الطويل", GOLD);
        let mut score = Score::default();
        let mut notes = Vec::new();
        let outcome = score_verse(System::Kitaba, &verse, &p, &mut score, &mut notes).unwrap();
        assert_eq!(outcome, Outcome::Certified(MeterName::Tawil));
        assert_eq!(
            score,
            Score {
                hemistichs: 2,
                read: 2,
                exact: 2,
                edits: 0,
                gold_beats: 45,
                verses: 1,
                certified: 1,
                certified_right: 1,
                readings: 1,
                fitting: 1,
                ..Score::default()
            }
        );
        assert!(notes.is_empty());
        // The same beats under another label: certified, not right.
        let wrong = imru("w", "الهزج", GOLD);
        score_verse(System::Gold, &wrong, &p, &mut score, &mut notes).unwrap();
        assert_eq!(
            (score.verses, score.certified, score.certified_right),
            (2, 2, 1)
        );
    }

    #[test]
    fn a_wrong_reading_is_counted_blamed_and_noted_for_kitaba_only() {
        let p = profiles();
        // Gold with a beat of the عجز left out: the reading has one beat
        // more, the مَ of فَحَوْمَلِ, which K01 read.
        let verse = imru("v", "الطويل", [GOLD[0], "//0/0 //0/0/0 //0/ //0/0"]);
        let mut score = Score::default();
        let mut notes = Vec::new();
        let outcome = score_verse(System::Kitaba, &verse, &p, &mut score, &mut notes).unwrap();
        assert_eq!(outcome, Outcome::Certified(MeterName::Tawil));
        assert_eq!((score.read, score.exact, score.edits), (2, 1, 1));
        assert_eq!(score.gold_beats, 44);
        let rules: Vec<_> = score.rules.into_iter().collect();
        assert_eq!(rules, [("K01".to_string(), 1)]);
        assert_eq!(
            notes,
            ["v عجز: read //0/0//0/0/0//0///0//0, gold //0/0//0/0/0//0///0/0"]
        );
        let mut naive_score = Score::default();
        let mut naive_notes = Vec::new();
        score_verse(
            System::Naive,
            &verse,
            &p,
            &mut naive_score,
            &mut naive_notes,
        )
        .unwrap();
        assert!(naive_notes.is_empty());
        assert!(naive_score.rules.is_empty());
        assert_eq!(naive_score.exact, 0);
    }

    #[test]
    fn a_hemistich_without_beats_makes_the_verse_an_error() {
        let p = profiles();
        for (text, half) in [(["لَكُنْ", "قَالَ"], "صدر"), (["قَالَ", "لَكُنْ"], "عجز")]
        {
            let rows = [row("v", "الطويل", text, ["/0/0", "/0/0"])];
            let verse = gold(&rows).unwrap().remove(0);
            let mut score = Score::default();
            let mut notes = Vec::new();
            let outcome = score_verse(System::Kitaba, &verse, &p, &mut score, &mut notes).unwrap();
            assert_eq!(outcome, Outcome::Error(Fault::Unsupported));
            assert_eq!(
                (score.read, score.error, score.none, score.verses),
                (1, 1, 0, 1)
            );
            assert_eq!(score.faults.get("Unsupported"), Some(&1));
            assert_eq!(notes, [format!("v {half}: Unsupported at «لَكُنْ»")]);
        }
    }

    #[test]
    fn an_ambiguous_verse_records_whether_the_label_is_among_its_meters() {
        let p = profiles();
        let line = "/0/0//0 /0/0//0 /0/0//0";
        let rows = [
            row("a", "الرجز", ["x", "y"], [line, line]),
            row("b", "الطويل", ["x", "y"], [line, line]),
            row("c", "الطويل", ["x", "y"], ["/", "/"]),
        ];
        let summary = evaluate("f.tsv", &gold(&rows).unwrap(), &p).unwrap();
        let g = &summary.gold;
        assert_eq!(
            (g.ambiguous, g.ambiguous_with_label, g.none, g.certified),
            (2, 1, 1, 0)
        );
        assert_eq!(summary.file, "f.tsv");
        assert_eq!(summary.verses, 3);
        assert_eq!(summary.rows[0].gold, "ambiguous الكامل الرجز");
        assert_eq!(summary.rows[1].label, "الطويل");
        assert_eq!(summary.rows[2].id, "c");
        assert_eq!(summary.rows[2].kitaba, "error Unknown");
        assert_eq!(summary.rows[2].naive, "none");
    }

    #[test]
    fn the_report_claims_nothing_about_vocalization() {
        // Unmarked text: kitaba refuses it, and the header must not say that
        // the input was fully vocalized.
        let rows = [row("bare", "الهزج", ["قال", "قال"], ["/0/0", "/0/0"])];
        let summary = evaluate("bare.tsv", &gold(&rows).unwrap(), &profiles()).unwrap();
        assert_eq!(summary.kitaba.faults.get("Unmarked"), Some(&2));
        let text = report(&summary);
        let header = text.lines().next().unwrap();
        assert_eq!(
            header,
            "watad-eval · bare.tsv · 1 verses · no split by diacritic density yet"
        );
        assert!(!text.contains("vocalized"), "{text}");
    }

    #[test]
    fn a_ratio_is_given_with_its_percentage() {
        assert_eq!(ratio(1, 4), "1/4 (25.0%)");
        assert_eq!(ratio(2, 3), "2/3 (66.7%)");
        assert_eq!(ratio(3, 0), "3/0");
    }

    #[test]
    fn the_report_and_the_json_say_the_same() {
        let p = profiles();
        let rows = [
            row("imru", "الطويل", [SADR, AJUZ], GOLD),
            row("x", "الهزج", ["لَكُنْ", "قَالَ"], ["/", "/"]),
        ];
        let summary = evaluate("seed.tsv", &gold(&rows).unwrap(), &p).unwrap();
        let expected = "\
watad-eval · seed.tsv · 2 verses · no split by diacritic density yet

                              gold                kitaba              enumerated          naive
hemistichs read               4/4 (100.0%)        3/4 (75.0%)         3/4 (75.0%)         4/4 (100.0%)
exact hemistich beats         4/4 (100.0%)        2/4 (50.0%)         2/4 (50.0%)         0/4 (0.0%)
beat edits / gold beats       0/47 (0.0%)         3/46 (6.5%)         2/46 (4.3%)         9/47 (19.1%)
certified                     1/2 (50.0%)         1/2 (50.0%)         1/2 (50.0%)         0/2 (0.0%)
ambiguous                     0/2 (0.0%)          0/2 (0.0%)          0/2 (0.0%)          0/2 (0.0%)
none                          1/2 (50.0%)         0/2 (0.0%)          0/2 (0.0%)          2/2 (100.0%)
error                         0/2 (0.0%)          1/2 (50.0%)         1/2 (50.0%)         0/2 (0.0%)
too many readings             0/2 (0.0%)          0/2 (0.0%)          0/2 (0.0%)          0/2 (0.0%)
readings scanned              2                   1                   4                   2
readings that fit a meter     1/2 (50.0%)         1/1 (100.0%)        1/4 (25.0%)         0/2 (0.0%)
meter right when certified    1/1 (100.0%)        1/1 (100.0%)        1/1 (100.0%)        0/0
label among ambiguous         0/0                 0/0                 0/0                 0/0

majority meter baseline (الطويل): 1/2 (50.0%)
kitaba faults by hemistich: Unsupported 1
kitaba edits by rule: K01 1, K05 1, K17 1
enumerated faults by hemistich: Unsupported 1
enumerated edits by rule (closest reading): K01 1, K05 1

kitaba disagreements:
  x صدر: Unsupported at «لَكُنْ»
  x عجز: read /0/0, gold /

verses (label: gold | kitaba | enumerated | naive):
  imru (الطويل): certified الطويل | certified الطويل | certified الطويل | none
  x (الهزج): none | error Unsupported | error Unsupported | none

skeleton mode, marks taken away (a unique meter is a claim relative to kitaba-v1's constraints U1-U8, not a reading):

                              kept                endings             all
letters with no mark          4/41 (9.8%)         22/41 (53.7%)       44/44 (100.0%)
readings in the set           6/6 (100.0%)        6/6 (100.0%)        6/6 (100.0%)
gold beats in the set         2/3 (66.7%)         2/3 (66.7%)         2/4 (50.0%)
unique                        1/2 (50.0%)         0/2 (0.0%)          0/2 (0.0%)
meter right when unique       1/1 (100.0%)        0/0                 0/0
several                       0/2 (0.0%)          1/2 (50.0%)         1/2 (50.0%)
label among several           0/0                 1/1 (100.0%)        1/1 (100.0%)
none                          0/2 (0.0%)          0/2 (0.0%)          1/2 (50.0%)
error                         1/2 (50.0%)         1/2 (50.0%)         0/2 (0.0%)
too many                      0/2 (0.0%)          0/2 (0.0%)          0/2 (0.0%)
meters per verse              1/1 (1.0)           4/1 (4.0)           10/2 (5.0)

skeleton verses (label: kept | endings | all):
  imru (الطويل): unique الطويل | several الطويل البسيط الكامل الخفيف | several الطويل المديد البسيط الكامل الرجز الرمل المنسرح الخفيف المتقارب المتدارك
  x (الهزج): error Unsupported | error Unsupported | none
";
        assert_eq!(report(&summary), expected);
        let json = json(&summary);
        assert!(json.ends_with("}\n"));
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["kitaba"]["edits"], 3);
        assert_eq!(value["kitaba"]["faults"]["Unsupported"], 1);
        assert_eq!(value["majority"]["meter"], "الطويل");
        assert_eq!(value["rows"][1]["kitaba"], "error Unsupported");
        assert_eq!(value["enumerated"]["readings"], 4);
        assert_eq!(value["rows"][0]["enumerated"], "certified الطويل");
        assert_eq!(value["disagreements"][1], "x عجز: read /0/0, gold /");
        assert_eq!(value["skeleton"][2]["strip"], "all");
        assert_eq!(value["skeleton"][2]["unmarked"], 44);
        assert_eq!(
            value["skeleton"][1]["rows"][1]["outcome"],
            "error Unsupported"
        );
    }

    #[test]
    fn each_strip_takes_away_its_marks() {
        let text = "بِسِقْطِ اللِّوَى كُلَيْبًا قَـالَ هَٰذَا";
        assert_eq!(Strip::Kept.apply(text), text);
        assert_eq!(Strip::All.apply(text), "بسقط اللوى كليبا قـال هٰذا");
        // The sukun, and the marks from each word's last letter that is not
        // ا or ى.
        assert_eq!(Strip::Endings.apply(text), "بِسِقط اللِّوى كُلَيبا قَـال هَٰذا");
        let names: Vec<_> = Strip::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(names, ["kept", "endings", "all"]);
    }

    #[test]
    fn the_skeleton_run_counts_each_kind_and_the_readings_in_its_sets() {
        let p = profiles();
        let rows = [
            row("imru", "الطويل", [SADR, AJUZ], GOLD),
            row(
                "key",
                "الطويل",
                ["طَوِيلٌ لَهُ دُونَ الْبُحُورِ فَضَائِلُ", "فَعُولُنْ مَفَاعِيلُنْ فَعُولُنْ مَفَاعِلُ"],
                ["//0/0//0/0/0//0/0//0//0", "//0/0//0/0/0//0/0//0//0"],
            ),
            row(
                "wrong",
                "الهزج",
                ["طَوِيلٌ لَهُ دُونَ الْبُحُورِ فَضَائِلُ", "فَعُولُنْ مَفَاعِيلُنْ فَعُولُنْ مَفَاعِلُ"],
                ["/", "/"],
            ),
            row("none", "الهزج", ["قال", "قال"], ["/0/0", "/0/0"]),
            row("bad", "الهزج", ["قَاَ", "قال"], ["/", "/"]),
        ];
        let verses = gold(&rows).unwrap();
        let work = watad_taqti::skeleton::WORK;
        let x = skeleton(Strip::All, &verses, &p, work).unwrap();
        let row = |id: &str| x.rows.iter().find(|r| r.id == id).unwrap().outcome.clone();
        assert_eq!(row("key"), "unique الطويل");
        assert_eq!(row("wrong"), "unique الطويل");
        assert_eq!(row("none"), "none");
        assert!(row("imru").starts_with("several الطويل المديد"));
        // All marks are stripped, so the bad mark goes too.
        assert_eq!(row("bad"), "none");
        assert_eq!(
            (
                x.unique,
                x.unique_right,
                x.several,
                x.several_with_label,
                x.none,
                x.error
            ),
            (2, 1, 1, 1, 2, 0)
        );
        assert_eq!((x.verses, x.too_many, x.meters), (5, 0, 12));
        let kept = skeleton(Strip::Kept, &verses, &p, work).unwrap();
        assert_eq!(kept.rows[4].outcome, "error Marks");
        assert_eq!(kept.error, 1);
        // With no steps to search, every verse that is read is too many.
        let capped = skeleton(Strip::Kept, &verses, &p, 0).unwrap();
        assert_eq!((capped.too_many, capped.error, capped.meters), (4, 1, 0));
        assert_eq!(capped.rows[0].outcome, "too many");
        // The gold of `wrong` is not a reading of its text, nor is the عجز
        // gold of `bad`.
        assert_eq!((x.hemistichs, x.gold_held), (10, 7));
        assert_eq!((x.readings, x.held), (16, 16));
        assert_eq!((x.markable, x.unmarked), (122, 122));
    }

    #[test]
    fn a_report_with_nothing_to_list_says_none() {
        let p = profiles();
        let rows = [row("imru", "الطويل", [SADR, AJUZ], GOLD)];
        let summary = evaluate("s", &gold(&rows).unwrap(), &p).unwrap();
        let text = report(&summary);
        let none = "kitaba faults by hemistich: none\nkitaba edits by rule: none\n\
                    enumerated faults by hemistich: none\n\
                    enumerated edits by rule (closest reading): none\n\n\
                    kitaba disagreements:\n  none\n";
        assert!(text.contains(none), "{text}");
        let empty = evaluate("s", &[], &p).unwrap();
        assert!(!report(&empty).contains("majority"));
    }

    /// A hemistich of `n` choice sites: n - 1 of C3 and the C2 at its end.
    fn sites(n: usize) -> String {
        vec!["لَهُ"; n].join(" ")
    }

    #[test]
    fn enumerate_gives_every_reading_or_says_why_not() {
        let reads = enumerate("قَالَ").unwrap();
        let beats: Vec<_> = reads.iter().map(|r| r.beats.clone()).collect();
        assert_eq!(beats, [b("/0/0"), b("/0/")]);
        assert_eq!(reads[0].rules, Some(vec!["K01", "K05", "K01", "K17"]));
        let over = watad_taqti::CAP + 1;
        assert_eq!(enumerate(&sites(over)), Err(Unread::TooMany(over)));
        let refused = Unread::Fault((Fault::Unsupported, "لَكُنْ".into()));
        assert_eq!(enumerate("لَكُنْ قَالَ"), Err(refused));
    }

    #[test]
    fn an_unread_hemistich_gives_the_verse_its_outcome() {
        let fault = Unread::Fault((Fault::Marks, "x".into()));
        assert_eq!(fault.outcome(), Outcome::Error(Fault::Marks));
        assert_eq!(Unread::TooMany(13).outcome(), Outcome::TooMany(13));
        assert_eq!(Outcome::TooMany(13).describe(), "too many 13");
    }

    #[test]
    fn scan_counts_the_readings_and_those_that_fit() {
        let p = profiles();
        let text = |a: &str, b: &str| [a.to_string(), b.to_string()];
        let tawil = scan(&p, &text(SADR, AJUZ)).unwrap();
        assert_eq!(tawil, (Outcome::Certified(MeterName::Tawil), 4, 1));
        let rajaz = "فِي أَبْحُرِ الْأَرْجَازِ بَحْرٌ يَسْهُلُ";
        let feet = "مُسْتَفْعِلُنْ مُسْتَفْعِلُنْ مُسْتَفْعِلُ";
        let both = Outcome::Ambiguous(vec![MeterName::Kamil, MeterName::Rajaz]);
        assert_eq!(scan(&p, &text(rajaz, feet)).unwrap(), (both, 4, 1));
        assert_eq!(
            scan(&p, &text("قَالَ", "قَالَ")).unwrap(),
            (Outcome::None, 4, 0)
        );
        let refused = Outcome::Error(Fault::Unsupported);
        assert_eq!(scan(&p, &text("قَالَ", "لَكُنْ")).unwrap(), (refused, 0, 0));
        let over = watad_taqti::CAP + 1;
        assert_eq!(
            scan(&p, &text(&sites(over), "قَالَ")).unwrap(),
            (Outcome::TooMany(over + 1), 0, 0)
        );
    }

    #[test]
    fn the_enumerated_column_scores_the_closest_reading() {
        let p = profiles();
        // قَالَ reads /0/0 or /0/. Against /0//, each is one edit away:
        // the first, /0/0, is kept, and its change is blamed on K17.
        let rows = [row("v", "الطويل", ["قَالَ", "قَالَ"], ["/0//", "/0/"])];
        let verse = gold(&rows).unwrap().remove(0);
        let mut score = Score::default();
        let mut notes = Vec::new();
        let outcome = score_verse(System::Enumerated, &verse, &p, &mut score, &mut notes).unwrap();
        assert_eq!(outcome, Outcome::None);
        assert_eq!((score.read, score.exact, score.edits), (2, 1, 1));
        let rules: Vec<_> = score.rules.into_iter().collect();
        assert_eq!(rules, [("K17".to_string(), 1)]);
        assert_eq!((score.readings, score.fitting, score.none), (4, 0, 1));
        assert!(notes.is_empty());
    }

    #[test]
    fn the_enumerated_column_counts_its_faults_and_too_many_without_notes() {
        let p = profiles();
        let over = watad_taqti::CAP + 1;
        let rows = [
            row("t", "الطويل", [&sites(over), "قَالَ"], ["/", "/"]),
            row("e", "الطويل", ["قَالَ", "لَكُنْ"], ["/", "/"]),
        ];
        let verses = gold(&rows).unwrap();
        let mut score = Score::default();
        let mut notes = Vec::new();
        let outcomes: Vec<_> = verses
            .iter()
            .map(|v| score_verse(System::Enumerated, v, &p, &mut score, &mut notes).unwrap())
            .collect();
        assert_eq!(
            outcomes,
            [
                Outcome::TooMany(over + 1),
                Outcome::Error(Fault::Unsupported)
            ]
        );
        assert_eq!((score.too_many, score.error, score.read), (1, 1, 2));
        let faults: Vec<_> = score.faults.into_iter().collect();
        let expected = [("TooMany".to_string(), 1), ("Unsupported".to_string(), 1)];
        assert_eq!(faults, expected);
        assert_eq!((score.readings, score.fitting), (0, 0));
        assert!(notes.is_empty());
        // The other columns count one reading for each verse they read.
        let mut gold_score = Score::default();
        for v in &verses {
            score_verse(System::Gold, v, &p, &mut gold_score, &mut notes).unwrap();
        }
        assert_eq!((gold_score.readings, gold_score.fitting), (2, 0));
    }

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("watad-eval-{}-{name}", std::process::id()))
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_command_line_reads_a_gold_file_and_writes_the_summary() {
        let file = temp("gold.tsv");
        let out = temp("out.json");
        let rows = [row("imru", "الطويل", [SADR, AJUZ], GOLD)];
        std::fs::write(&file, format!("{HEADER}\n{}\n", rows[0])).unwrap();
        let (file_s, out_s) = (file.to_str().unwrap(), out.to_str().unwrap());
        let mut report = Vec::new();
        run(args(&["--gold", file_s, "--json", out_s]), &mut report).unwrap();
        let report = String::from_utf8(report).unwrap();
        let name = file.file_name().unwrap().to_str().unwrap();
        assert!(
            report.starts_with(&format!("watad-eval · {name} · 1 verses")),
            "{report}"
        );
        let summary = evaluate(name, &gold(&rows).unwrap(), &profiles()).unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), json(&summary));
        // Without --json no file is written.
        std::fs::remove_file(&out).unwrap();
        run(args(&["--gold", file_s]), &mut Vec::new()).unwrap();
        assert!(!out.exists());
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn the_command_line_refuses_what_it_cannot_do() {
        let mut out = Vec::new();
        assert_eq!(run(args(&["--gold"]), &mut out), Err(USAGE.into()));
        assert_eq!(run(args(&["--other", "x"]), &mut out), Err(USAGE.into()));
        let missing = temp("missing.tsv");
        let missing = missing.to_str().unwrap();
        let error = run(args(&["--gold", missing]), &mut out).unwrap_err();
        assert!(error.starts_with(&format!("{missing}: ")), "{error}");
        let bad = temp("bad.tsv");
        std::fs::write(&bad, "id\n").unwrap();
        let bad = bad.to_str().unwrap();
        let error = run(args(&["--gold", bad]), &mut out).unwrap_err();
        assert!(
            error.starts_with(&format!("{bad}: line 1: the header")),
            "{error}"
        );
        assert!(out.is_empty());
        std::fs::remove_file(bad).unwrap();
        // The seed by default; the report is written before the summary fails.
        let error = run(args(&["--json", "/nonexistent-dir/x.json"]), &mut out).unwrap_err();
        assert!(error.starts_with("/nonexistent-dir/x.json: "), "{error}");
        let report = String::from_utf8(out).unwrap();
        assert!(
            report.starts_with("watad-eval · seed-v1.tsv · 27 verses"),
            "{report}"
        );
    }
}
