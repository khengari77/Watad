//! Underspecified input (#1, phase 8): the meters that a verse with missing
//! marks may fit.
//!
//! [`scan`] reads each hemistich with [`watad_kitaba::skeleton()`], which holds
//! every beat string a vocalization of it may give, as an automaton, and
//! intersects that set with each profile's language. A profile survives if
//! some string of the صدر's set and some string of the عجز's set fit one of
//! its forms together. The result says which meters survive: one
//! ([`Outcome::Unique`]), several, or none.
//!
//! **What this claims.** The set is sound relative to kitaba (the spec's
//! "Missing marks" section, U1–U8): every vocalization the input contract
//! allows that [`watad_kitaba::convert`] reads gives, under every choice
//! vector, beats in the set. So if only meter M survives, every such reading
//! that fits a profile fits M. That is a claim relative to the constraints
//! and the rule table, not a reading of the verse, and the strings that
//! witness a survivor are not a reading either. Nothing is guessed: no beat
//! is edited to make a meter fit.
//!
//! The search walks each form's language and drops a path as soon as no
//! string of the set starts with its beats. It is bounded by [`WORK`] steps
//! of the automaton over the whole verse; past that the result is
//! [`Outcome::TooMany`] and no profile is reported.

use watad_checker::choice::{self, Rule};
use watad_checker::language::{Slot, Step};
use watad_daira::MeterName;
use watad_kitaba::Skeleton;
use watad_kitaba::skeleton::States;
use watad_lugha::meter::{Certificate, MeterProfile, Scope};
use watad_types::Beat;

use crate::{Error, Half};

/// The most automaton steps [`scan`] takes over a verse. The sixteen usage
/// profiles hold 4,982 hemistich paths in all, so the search over them takes
/// far fewer; the bound is for profiles given through the library.
pub const WORK: usize = 1 << 20;

/// A profile that survives, with the strings that show it: a beat string of
/// each hemistich's set that the profile accepts together, and the
/// profile's certificate for them. The strings are evidence, not a reading.
pub struct Survivor {
    pub profile: usize,
    pub sadr: Vec<Beat>,
    pub ajuz: Vec<Beat>,
    pub certificate: Certificate,
}

/// What the sets of a verse say together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Only this meter survives: every reading the constraints allow that
    /// fits a profile fits this meter.
    Unique(MeterName),
    /// These meters survive, in profile order.
    Several(Vec<MeterName>),
    /// No profile survives: no reading the constraints allow fits.
    None,
    /// The search took more than `cap` steps; nothing is reported.
    TooMany { cap: usize },
}

/// A verse with missing marks, searched against every profile.
pub struct Scan {
    pub outcome: Outcome,
    /// One for each surviving profile, in profile order. Empty for
    /// [`Outcome::TooMany`].
    pub survivors: Vec<Survivor>,
    /// The letters of each hemistich that can carry a mark, and those that
    /// carry none.
    pub markable: [usize; 2],
    pub unmarked: [usize; 2],
}

/// [`scan_with`] under the cap [`WORK`].
pub fn scan(
    profiles: &[MeterProfile],
    scope: Scope,
    sadr: &str,
    ajuz: &str,
) -> Result<Scan, Error> {
    scan_with(profiles, scope, sadr, ajuz, WORK)
}

/// The steps left to the search.
struct Budget(usize);

/// The search ran out of steps.
struct Spent;

impl Budget {
    fn spend(&mut self) -> Result<(), Spent> {
        self.0 = self.0.checked_sub(1).ok_or(Spent)?;
        Ok(())
    }
}

/// Scans a verse with missing marks, through every profile, in at most `cap`
/// automaton steps. Pass `""` as `ajuz` for a declared single-line form.
pub fn scan_with(
    profiles: &[MeterProfile],
    scope: Scope,
    sadr: &str,
    ajuz: &str,
    cap: usize,
) -> Result<Scan, Error> {
    let text = |half| move |error| Error::Text { half, error };
    let sets = [
        watad_kitaba::skeleton(sadr).map_err(text(Half::Sadr))?,
        watad_kitaba::skeleton(ajuz).map_err(text(Half::Ajuz))?,
    ];
    let mut budget = Budget(cap);
    let mut survivors = Vec::new();
    for (i, p) in profiles.iter().enumerate() {
        let found = match survive(p, scope, &sets, &mut budget) {
            Ok(found) => found,
            Err(Spent) => {
                return Ok(Scan {
                    outcome: Outcome::TooMany { cap },
                    survivors: Vec::new(),
                    markable: sets.each_ref().map(Skeleton::markable),
                    unmarked: sets.each_ref().map(Skeleton::unmarked),
                });
            }
        };
        if let Some((sadr, ajuz)) = found {
            let certificate = p
                .recognize(scope, &sadr, &ajuz)
                .map_err(Error::Profile)?
                // The search found a path of a form for these beats, so
                // recognition has one; a profile that says otherwise is
                // not valid.
                .ok_or(Error::Profile(watad_lugha::meter::Error::Profile))?;
            survivors.push(Survivor {
                profile: i,
                sadr,
                ajuz,
                certificate,
            });
        }
    }
    Ok(Scan {
        outcome: classify(profiles, &survivors),
        survivors,
        markable: sets.each_ref().map(Skeleton::markable),
        unmarked: sets.each_ref().map(Skeleton::unmarked),
    })
}

/// A beat string of each hemistich's set.
type Witness = (Vec<Beat>, Vec<Beat>);

/// The first form of `p`, in order, that some string of each set fits, and
/// the first such strings in the order of its alternatives.
fn survive(
    p: &MeterProfile,
    scope: Scope,
    sets: &[Skeleton; 2],
    budget: &mut Budget,
) -> Result<Option<Witness>, Spent> {
    for form in &p.kernel().forms {
        if form.context != scope.context || (form.initial_only && !scope.initial) {
            continue;
        }
        let Some(sadr) = path(&form.sadr, &form.sadr_rules, &sets[0], budget)? else {
            continue;
        };
        if let Some(ajuz) = path(&form.ajuz, &form.ajuz_rules, &sets[1], budget)? {
            return Ok(Some((sadr, ajuz)));
        }
    }
    Ok(None)
}

/// The beats of the first path through `slots`, allowed by `rules`, whose
/// beats are a string of `set`.
fn path(
    slots: &[Slot],
    rules: &[Rule],
    set: &Skeleton,
    budget: &mut Budget,
) -> Result<Option<Vec<Beat>>, Spent> {
    let mut walk = Walk {
        slots,
        rules,
        set,
        budget,
        steps: Vec::new(),
        beats: Vec::new(),
    };
    Ok(walk.from(&set.start())?.then_some(walk.beats))
}

struct Walk<'a> {
    slots: &'a [Slot],
    rules: &'a [Rule],
    set: &'a Skeleton,
    budget: &'a mut Budget,
    /// The alternative taken at each slot so far.
    steps: Vec<Step>,
    beats: Vec<Beat>,
}

impl Walk<'_> {
    /// True if a path goes on from the slots taken so far; it is left in
    /// `steps` and `beats`.
    fn from(&mut self, states: &States) -> Result<bool, Spent> {
        let i = self.steps.len();
        let Some(slot) = self.slots.get(i) else {
            return Ok(self.set.accepting(states) && choice::check_rules(self.rules, &self.steps));
        };
        let at = self.beats.len();
        for (c, word) in slot.words.iter().enumerate() {
            let mut next = states.clone();
            for code in word {
                self.budget.spend()?;
                let beat = if *code == 1 {
                    Beat::Mutaharrik
                } else {
                    Beat::Sakin
                };
                next = self.set.step(&next, beat);
                self.beats.push(beat);
                if next.is_empty() {
                    break;
                }
            }
            if !next.is_empty() {
                // `check_rules` reads only the choices.
                self.steps.push(Step {
                    choice: c,
                    start: at,
                    end: self.beats.len(),
                });
                if self.from(&next)? {
                    return Ok(true);
                }
                self.steps.pop();
            }
            self.beats.truncate(at);
        }
        Ok(false)
    }
}

/// The outcome the survivors give: their meters in profile order, each once.
pub fn classify(profiles: &[MeterProfile], survivors: &[Survivor]) -> Outcome {
    let mut meters = Vec::new();
    for s in survivors {
        let meter = profiles[s.profile].definition().meter;
        if !meters.contains(&meter) {
            meters.push(meter);
        }
    }
    match meters[..] {
        [] => Outcome::None,
        [meter] => Outcome::Unique(meter),
        _ => Outcome::Several(meters),
    }
}

/// True if `result` replays for this verse: each survivor names a profile,
/// in increasing order, its strings are in the sets of the text, and its
/// certificate checks against its profile and those strings; the outcome is
/// the one the survivors give; and the counts are the text's. A
/// [`Outcome::TooMany`] replays if the search runs out of steps again under
/// the same cap. That no other profile survives is the search's own claim,
/// not replayed here.
pub fn check(
    profiles: &[MeterProfile],
    scope: Scope,
    sadr: &str,
    ajuz: &str,
    result: &Scan,
) -> bool {
    let (Ok(s), Ok(a)) = (watad_kitaba::skeleton(sadr), watad_kitaba::skeleton(ajuz)) else {
        return false;
    };
    let counts = result.markable == [s.markable(), a.markable()]
        && result.unmarked == [s.unmarked(), a.unmarked()];
    if let Outcome::TooMany { cap } = result.outcome {
        let again = scan_with(profiles, scope, sadr, ajuz, cap);
        return counts
            && result.survivors.is_empty()
            && again.is_ok_and(|r| r.outcome == Outcome::TooMany { cap });
    }
    let ordered = result
        .survivors
        .windows(2)
        .all(|w| w[0].profile < w[1].profile);
    let replays = result.survivors.iter().all(|v| {
        s.accepts(&v.sadr)
            && a.accepts(&v.ajuz)
            && profiles
                .get(v.profile)
                .is_some_and(|p| p.check(scope, &v.sadr, &v.ajuz, &v.certificate))
    });
    counts && ordered && replays && result.outcome == classify(profiles, &result.survivors)
}
