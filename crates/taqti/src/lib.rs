//! تقطيع: from a vocalized verse to the meters it fits, over every reading
//! the choice sites of `watad-kitaba` allow.
//!
//! [`scan`] converts each hemistich with [`watad_kitaba::convert`] under
//! every choice vector its [`Site`]s allow, runs each pair of readings
//! through [`watad_matcher::recognize`] over the caller's profiles, and
//! sorts the result into an [`Outcome`]: one meter, several, none, or too
//! many readings to try. Nothing is truncated: past [`CAP`] choice sites the
//! verse is [`Outcome::TooMany`] and no reading is scanned. An error of
//! kitaba is an [`Error`], not an outcome. [`check`] replays a [`Scan`].
//!
//! [`Policy::DEFAULT`] says which choices are enumerated and where the cap
//! is; [`Policy::scan`] takes another.
//!
//! [`composed`] writes one reading and one of its matches as a record that
//! another build can replay, and [`cover`] maps the beats of a foot back to
//! the words they come from.
#![forbid(unsafe_code)]

pub mod composed;

use core::ops::Range;

use watad_daira::MeterName;
use watad_kitaba::{Choice, Reading, Site};
use watad_lugha::meter::{MeterProfile, Scope};
use watad_matcher::Match;

/// Which choices are enumerated, and the cap on their sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// The choices whose options are all tried. A site of any other choice
    /// takes option 0, as [`watad_kitaba::convert`] does when the caller
    /// names none.
    pub enumerated: &'static [Choice],
    /// The most sites of enumerated choices a verse may have, over both
    /// hemistichs.
    pub cap: usize,
}

/// The cap of [`Policy::DEFAULT`]. Each site of a choice with two options
/// doubles the readings, so a verse at the cap has 4096 of them.
pub const CAP: usize = 12;

impl Policy {
    /// Every choice of kitaba is enumerated, up to [`CAP`] sites.
    ///
    /// A صلة written as a letter (لَهُو) is read as written and makes no
    /// site. Where it is not written, C3 tries both readings: grammatical
    /// تشكيل does not record whether the ه is lengthened. C2 tries both at
    /// the end of each hemistich, and C1 both before a doubled letter.
    pub const DEFAULT: Policy = Policy {
        enumerated: &Choice::ALL,
        cap: CAP,
    };

    /// The sites of `reading` whose choice is enumerated.
    pub fn open(&self, reading: &Reading) -> usize {
        reading
            .sites
            .iter()
            .filter(|s| self.enumerated.contains(&s.choice))
            .count()
    }

    /// How many options a site has here: all of its choice's if the choice
    /// is enumerated, only option 0 otherwise.
    pub fn options(&self, site: &Site) -> u8 {
        if self.enumerated.contains(&site.choice) {
            site.choice.options()
        } else {
            1
        }
    }

    /// Every choice vector `sites` allow, in lexicographic order: the
    /// product of [`Policy::options`] over the sites.
    pub fn vectors(&self, sites: &[Site]) -> Vec<Vec<u8>> {
        let mut out = vec![Vec::new()];
        for site in sites {
            out = out
                .into_iter()
                .flat_map(|v| {
                    (0..self.options(site)).map(move |option| {
                        let mut next = v.clone();
                        next.push(option);
                        next
                    })
                })
                .collect();
        }
        out
    }

    /// Every reading of one hemistich: one for each choice vector its sites
    /// allow, in lexicographic order, so the default reading comes first.
    /// The sites are those each reading meets, so a choice that changed the
    /// sites after it would still be enumerated exactly. If a reading meets
    /// more than `budget` sites of enumerated choices, the result is
    /// [`Readings::TooMany`] and nothing more is converted. The first
    /// reading kitaba refuses is the error.
    pub fn readings(&self, text: &str, budget: usize) -> Result<Readings, watad_kitaba::Error> {
        let mut out = Vec::new();
        // Choice vectors still to convert; the last is converted next.
        let mut todo: Vec<Vec<u8>> = vec![Vec::new()];
        while let Some(prefix) = todo.pop() {
            let reading = watad_kitaba::convert(text, &prefix)?;
            let sites = self.open(&reading);
            if sites > budget {
                return Ok(Readings::TooMany(sites));
            }
            // Branch at the first site the prefix does not fix, option 0
            // last so that it is converted next.
            match reading.sites.get(prefix.len()) {
                None => out.push(reading),
                Some(site) => {
                    for option in (0..self.options(site)).rev() {
                        let mut next = prefix.clone();
                        next.push(option);
                        todo.push(next);
                    }
                }
            }
        }
        Ok(Readings::All(out))
    }

    /// Scans a verse given as text: every reading, through every profile.
    /// Pass `""` as `ajuz` for a declared single-line form.
    pub fn scan(
        &self,
        profiles: &[MeterProfile],
        scope: Scope,
        sadr: &str,
        ajuz: &str,
    ) -> Result<Scan, Error> {
        let text = |half| move |error| Error::Text { half, error };
        // Errors first: the عجز's default reading is refused before the
        // صدر's sites are counted.
        watad_kitaba::convert(sadr, &[]).map_err(text(Half::Sadr))?;
        let rest = watad_kitaba::convert(ajuz, &[]).map_err(text(Half::Ajuz))?;
        let too_many = |sites| Scan {
            outcome: Outcome::TooMany { sites },
            candidates: Vec::new(),
        };
        let sadrs = match self.readings(sadr, self.cap).map_err(text(Half::Sadr))? {
            Readings::All(all) => all,
            Readings::TooMany(sites) => return Ok(too_many(sites + self.open(&rest))),
        };
        // `readings` gives at least the default reading.
        let used = sadrs.first().map_or(0, |r| self.open(r));
        let ajuzs = match self
            .readings(ajuz, self.cap - used)
            .map_err(text(Half::Ajuz))?
        {
            Readings::All(all) => all,
            Readings::TooMany(sites) => return Ok(too_many(used + sites)),
        };
        let mut candidates = Vec::new();
        for s in &sadrs {
            for a in &ajuzs {
                let matches = watad_matcher::recognize(profiles, scope, &s.beats(), &a.beats())
                    .map_err(Error::Profile)?;
                candidates.push(Candidate {
                    sadr: s.clone(),
                    ajuz: a.clone(),
                    matches,
                });
            }
        }
        Ok(Scan {
            outcome: classify(profiles, &candidates),
            candidates,
        })
    }

    /// True if `result` replays for this verse. The sites are counted again
    /// on each hemistich's default reading, as [`Policy::scan`] counts them,
    /// and text kitaba refuses replays nothing. Past the cap, the scan must
    /// be [`Outcome::TooMany`] with that count and no readings. Otherwise
    /// each reading is what kitaba gives for its text under its own choices,
    /// the choice vectors are exactly [`Policy::vectors`] of the default
    /// readings' sites, in order, each certificate checks against its
    /// profile and its reading's beats, and the outcome is the one the
    /// matches give. That no profile was left out of a reading's matches is
    /// recognition's own claim, not replayed here.
    pub fn check(
        &self,
        profiles: &[MeterProfile],
        scope: Scope,
        sadr: &str,
        ajuz: &str,
        result: &Scan,
    ) -> bool {
        let (Ok(s0), Ok(a0)) = (
            watad_kitaba::convert(sadr, &[]),
            watad_kitaba::convert(ajuz, &[]),
        ) else {
            return false;
        };
        let sites = self.open(&s0) + self.open(&a0);
        if sites > self.cap {
            return result.outcome == Outcome::TooMany { sites } && result.candidates.is_empty();
        }
        let (sadrs, ajuzs) = (self.vectors(&s0.sites), self.vectors(&a0.sites));
        let expected = sadrs
            .iter()
            .flat_map(|s| ajuzs.iter().map(move |a| (s.clone(), a.clone())));
        let chosen = result
            .candidates
            .iter()
            .map(|c| (c.sadr.choices(), c.ajuz.choices()));
        if !expected.eq(chosen) {
            return false;
        }
        let replays = result.candidates.iter().all(|c| {
            let (s, a) = (c.sadr.beats(), c.ajuz.beats());
            watad_kitaba::check(sadr, &c.sadr)
                && watad_kitaba::check(ajuz, &c.ajuz)
                && c.matches.iter().all(|m| {
                    profiles
                        .get(m.profile)
                        .is_some_and(|p| p.check(scope, &s, &a, &m.certificate))
                })
        });
        replays && result.outcome == classify(profiles, &result.candidates)
    }
}

/// [`Policy::scan`] under [`Policy::DEFAULT`].
pub fn scan(
    profiles: &[MeterProfile],
    scope: Scope,
    sadr: &str,
    ajuz: &str,
) -> Result<Scan, Error> {
    Policy::DEFAULT.scan(profiles, scope, sadr, ajuz)
}

/// [`Policy::check`] under [`Policy::DEFAULT`].
pub fn check(
    profiles: &[MeterProfile],
    scope: Scope,
    sadr: &str,
    ajuz: &str,
    result: &Scan,
) -> bool {
    Policy::DEFAULT.check(profiles, scope, sadr, ajuz, result)
}

/// A hemistich.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    Sadr,
    Ajuz,
}

impl Half {
    pub const fn name_ar(self) -> &'static str {
        match self {
            Half::Sadr => "صدر",
            Half::Ajuz => "عجز",
        }
    }
}

/// Why a verse has no [`Scan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Kitaba refused a hemistich: the صدر's default reading, then the
    /// عجز's, then the first other reading in the order of
    /// [`Policy::readings`].
    Text {
        half: Half,
        error: watad_kitaba::Error,
    },
    /// A profile failed in recognition.
    Profile(watad_lugha::meter::Error),
}

/// The readings of one hemistich, or how many sites stopped them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readings {
    /// Every reading, in lexicographic order of its choice vector. Never
    /// empty.
    All(Vec<Reading>),
    /// A reading met this many sites of enumerated choices, more than the
    /// budget.
    TooMany(usize),
}

/// One reading of the verse and the profiles it fits.
pub struct Candidate {
    pub sadr: Reading,
    pub ajuz: Reading,
    /// In profile order, each with its certificate.
    pub matches: Vec<Match>,
}

impl Candidate {
    /// The meters of [`Candidate::matches`], in profile order, each once.
    /// Panics if a match names no profile of `profiles`; a scan that
    /// [`check`] passed names none.
    pub fn meters(&self, profiles: &[MeterProfile]) -> Vec<MeterName> {
        let mut out = Vec::new();
        for m in &self.matches {
            let meter = profiles[m.profile].definition().meter;
            if !out.contains(&meter) {
                out.push(meter);
            }
        }
        out
    }
}

/// What the readings of a verse say together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Every reading that fits a profile fits this meter and no other.
    Certified(MeterName),
    /// The readings fit these meters, in profile order.
    Ambiguous(Vec<MeterName>),
    /// No reading fits any profile.
    None,
    /// The verse has this many sites of enumerated choices, more than the
    /// cap; no reading was scanned.
    TooMany { sites: usize },
}

/// A verse scanned under every reading.
pub struct Scan {
    pub outcome: Outcome,
    /// Every reading, by the صدر's choice vector and then the عجز's, each in
    /// lexicographic order. Empty for [`Outcome::TooMany`].
    pub candidates: Vec<Candidate>,
}

/// The outcome the matches of `candidates` give: their meters in profile
/// order, each once.
pub fn classify(profiles: &[MeterProfile], candidates: &[Candidate]) -> Outcome {
    let mut meters = Vec::new();
    for (i, p) in profiles.iter().enumerate() {
        let meter = p.definition().meter;
        let fits = candidates
            .iter()
            .any(|c| c.matches.iter().any(|m| m.profile == i));
        if fits && !meters.contains(&meter) {
            meters.push(meter);
        }
    }
    match meters[..] {
        [] => Outcome::None,
        [meter] => Outcome::Certified(meter),
        _ => Outcome::Ambiguous(meters),
    }
}

/// The part of a hemistich's text that some of its beats come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cover {
    /// The bytes of the text from the first letter that gives one of the
    /// beats to the last one, half-open.
    pub start: usize,
    pub end: usize,
    /// The words of those two letters, counted from 1. Words are the runs of
    /// the text between spaces that hold a letter (a run of tatweels alone,
    /// which kitaba skips, is none), so every word from `first` to `last` has
    /// a letter in `start..end`.
    pub first: usize,
    pub last: usize,
}

/// The part of `text` that the beats `beats` of `reading` come from, or
/// `None` if the range is empty or past the reading's beats.
///
/// Each beat comes from one step of the trace, and each step from one
/// letter. The beats cover the letters their steps come from, and a word
/// when they cover one of its letters. So where a foot ends inside a word,
/// the word is covered by both feet, each with its own letters. A foot opens
/// with a متحرك, so it ends inside a letter only between a `0` and a `/` of
/// that letter: in kitaba-v1 only a doubled letter gives those (`K03` `0`,
/// then its own `/`), and it is in both feet when a foot ends after that
/// `0`, whatever else it gives (a doubled letter with tanwin gives `0` `/`
/// `0`). A letter that is not doubled and gives `/` then `0` (tanwin, آ, the
/// dagger alif, a lengthened last vowel, a صلة, a ساكن the lexical table
/// adds) is always in one foot. A letter that gives no beat (همزة الوصل
/// dropped, the assimilated لام) is in the span only when it lies between
/// two letters that do.
pub fn cover(text: &str, reading: &Reading, beats: Range<usize>) -> Option<Cover> {
    let mut letters = reading
        .steps
        .iter()
        .filter(|s| s.beat.is_some())
        .skip(beats.start)
        .take(beats.len());
    let first = letters.next()?;
    let last = letters.last().unwrap_or(first);
    if reading.beats().len() < beats.end {
        return None;
    }
    // A word's number is the count of words up to the end of its letter. A
    // run of tatweels alone holds no letter and is no word; kitaba refuses
    // every other run that holds no letter.
    let word = |end: usize| {
        text.get(..end).map(|t| {
            t.split(' ')
                .filter(|w| w.chars().any(|c| c != '\u{640}'))
                .count()
        })
    };
    Some(Cover {
        start: first.start,
        end: last.end,
        first: word(first.end)?,
        last: word(last.end)?,
    })
}
