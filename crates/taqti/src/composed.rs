//! A composed certificate: a verse as text, the trace kitaba gives each
//! hemistich under stated choices, and the verse certificate of the beats
//! those traces give, in one record (`spec/certificate-v1.md` §5).
//!
//! [`decode`] reads a file of records of either kind, verse certificates
//! ([`Portable`]) and composed ones ([`Composed`]), in the one canonical
//! form: every file it accepts is the [`encode`] of what it decodes to. A
//! decoded record is a claim. [`Composed::verify`] trusts none of its
//! fields: it replays each trace with [`watad_kitaba::check`], requires the
//! verse certificate's beats to be the traces' beats, and then replays the
//! verse certificate as [`Portable::verify`] does.
//!
//! A record says nothing of the other readings of the verse, or of the
//! profiles that were not tried, so it never claims that a verse is
//! [`crate::Outcome::Certified`]: that is [`crate::check`]'s claim over a
//! whole scan, and a scan is not written to a file.

use crate::Half;
use watad_kitaba::{Choice, LEXICON, REVISION, Reading, Rule, Site, Step};
use watad_lugha::meter::{Certificate, MeterProfile, Scope};
use watad_lugha::portable::{self, DecodeError, Line, Portable, Reader};
use watad_types::Beat;

/// The first line of every composed record. The version is the format's,
/// [`portable::FORMAT`], as for a verse certificate.
pub const HEADER: &str = "watad-text-certificate 1";

/// One hemistich of a composed record: its text, and the trace kitaba gave
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hemistich {
    pub text: String,
    /// The steps of the trace, as [`Reading::steps`].
    pub steps: Vec<Step>,
    /// The choice sites the trace met, each with the option taken, as
    /// [`Reading::sites`]. Their options are the choice vector.
    pub sites: Vec<Site>,
}

impl Hemistich {
    /// The reading this hemistich claims, under `revision`.
    pub fn reading(&self, revision: u16) -> Reading {
        Reading {
            revision,
            steps: self.steps.clone(),
            sites: self.sites.clone(),
        }
    }
}

/// A verse as text, its two traces and the verse certificate of their
/// beats.
///
/// The fields are public, so a `Composed` is a claim however it was made:
/// [`Composed::new`] checks once, but only [`Composed::verify`] says it
/// holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composed {
    /// The kitaba [`REVISION`] of both traces: the rule table and the
    /// lexical table together.
    pub revision: u16,
    pub sadr: Hemistich,
    pub ajuz: Hemistich,
    /// The verse certificate, with its own copy of the beats.
    pub meter: Portable,
}

/// Why a well-formed record does not verify.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Rejection {
    #[error("the record reads its text by kitaba revision {found}, not {REVISION}, this build's")]
    Revision { found: u16 },
    #[error(
        "the {}'s trace is not what kitaba gives for its text under its choices",
        .0.name_ar()
    )]
    Trace(Half),
    #[error(
        "the {} beats of the verse certificate are not the beats of its trace",
        .0.name_ar()
    )]
    Beats(Half),
    #[error(transparent)]
    Meter(#[from] portable::Rejection),
}

impl Composed {
    /// The record of a reading of each hemistich and a certificate of their
    /// beats; `None` unless both readings are what kitaba gives for their
    /// text, in this [`REVISION`], and the certificate replays on their
    /// beats under `scope`.
    pub fn new(
        p: &MeterProfile,
        scope: Scope,
        sadr: (&str, &Reading),
        ajuz: (&str, &Reading),
        c: &Certificate,
    ) -> Option<Self> {
        let half = |(text, reading): (&str, &Reading)| {
            watad_kitaba::check(text, reading).then(|| Hemistich {
                text: text.into(),
                steps: reading.steps.clone(),
                sites: reading.sites.clone(),
            })
        };
        let meter = Portable::new(p, scope, &sadr.1.beats(), &ajuz.1.beats(), c)?;
        Some(Self {
            revision: REVISION,
            sadr: half(sadr)?,
            ajuz: half(ajuz)?,
            meter,
        })
    }

    /// The text half of verification, in the order of certificate-v1 §5:
    /// the revision is this build's, then both traces replay, then the verse
    /// certificate's beats are the traces'. Within each of the last two the
    /// صدر comes first; the rejection is the first failure in that order.
    fn replay(&self) -> Result<(), Rejection> {
        if self.revision != REVISION {
            return Err(Rejection::Revision {
                found: self.revision,
            });
        }
        let halves = [
            (Half::Sadr, &self.sadr, &self.meter.sadr),
            (Half::Ajuz, &self.ajuz, &self.meter.ajuz),
        ]
        .map(|(half, h, beats)| (half, h.reading(self.revision), &h.text, beats));
        for (half, reading, text, _) in &halves {
            if !watad_kitaba::check(text, reading) {
                return Err(Rejection::Trace(*half));
            }
        }
        for (half, reading, _, beats) in &halves {
            if reading.beats() != **beats {
                return Err(Rejection::Beats(*half));
            }
        }
        Ok(())
    }

    /// Accept the record against `p` only if both traces replay, their
    /// beats are the verse certificate's, and that certificate verifies
    /// against `p` ([`Portable::verify`]).
    pub fn verify(&self, p: &MeterProfile) -> Result<(), Rejection> {
        self.replay()?;
        Ok(self.meter.verify(p)?)
    }

    /// [`Composed::verify`] against this build's built-in profile of the
    /// family the verse certificate names, which is returned when the record
    /// verifies.
    pub fn verify_builtin(&self) -> Result<MeterProfile, Rejection> {
        self.replay()?;
        Ok(self.meter.verify_builtin()?)
    }

    /// The record's canonical text: eight lines, then the verse
    /// certificate's ten.
    pub fn encode(&self) -> String {
        let mut s = format!("{HEADER}\nkitaba {}\n", self.revision);
        for (half, h) in [("sadr", &self.sadr), ("ajuz", &self.ajuz)] {
            portable::line(&mut s, &format!("{half}-text"), &h.text);
            portable::line(&mut s, &format!("{half}-trace"), &trace(&h.steps));
            portable::line(&mut s, &format!("{half}-sites"), &sites(&h.sites));
        }
        s + &self.meter.encode()
    }
}

/// A record of a certificate file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    /// A verse certificate alone (§2).
    Meter(Portable),
    /// A composed certificate (§5).
    Composed(Composed),
}

impl Record {
    /// The verse certificate: the record, or the one it embeds.
    pub fn meter(&self) -> &Portable {
        match self {
            Record::Meter(p) => p,
            Record::Composed(c) => &c.meter,
        }
    }

    pub fn encode(&self) -> String {
        match self {
            Record::Meter(p) => p.encode(),
            Record::Composed(c) => c.encode(),
        }
    }

    /// The record verified against this build's built-in profile, which is
    /// returned.
    pub fn verify_builtin(&self) -> Result<MeterProfile, Rejection> {
        match self {
            Record::Meter(p) => Ok(p.verify_builtin()?),
            Record::Composed(c) => c.verify_builtin(),
        }
    }
}

/// A file of records, one after another.
pub fn encode(records: &[Record]) -> String {
    records.iter().map(Record::encode).collect()
}

/// The records of a certificate file, of either kind, in any order. Only
/// the canonical form is accepted: `encode(&decode(b)?) == b` for every `b`
/// this returns `Ok` on. Total: any bytes give records or an error.
pub fn decode(bytes: &[u8]) -> Result<Vec<Record>, DecodeError> {
    let mut lines = portable::lines(bytes)?;
    let mut records = Vec::new();
    while let Some(header) = lines.next() {
        records.push(if header.0.starts_with(b"watad-text-certificate") {
            Record::Composed(composed(header, &mut lines)?)
        } else if header.0.starts_with(b"watad-certificate") {
            Record::Meter(portable::record(header, &mut lines)?)
        } else {
            return Err(portable::malformed(
                header.1,
                "`watad-certificate 1` or `watad-text-certificate 1`",
            ));
        });
    }
    Ok(records)
}

fn composed<'a>(
    header: Line<'a>,
    lines: &mut impl Iterator<Item = Line<'a>>,
) -> Result<Composed, DecodeError> {
    portable::header(
        header,
        "watad-text-certificate",
        "`watad-text-certificate 1`",
    )?;
    let mut r = Reader::new(lines, header.1);
    let revision = r.take("kitaba", "`kitaba N`", portable::number)?;
    let mut half = |key: &'static [&'static str; 3]| -> Result<Hemistich, DecodeError> {
        Ok(Hemistich {
            text: r.take(
                key[0],
                "the hemistich's text, with no control character",
                text,
            )?,
            steps: r.take(
                key[1],
                "steps `RULE:START-END` or `RULE:START-END:BEAT`",
                steps,
            )?,
            sites: r.take(key[2], "sites `CHOICE:START-END:OPTION`", parse_sites)?,
        })
    };
    let sadr = half(&["sadr-text", "sadr-trace", "sadr-sites"])?;
    let ajuz = half(&["ajuz-text", "ajuz-trace", "ajuz-sites"])?;
    let meter = r.next("`watad-certificate 1`")?;
    Ok(Composed {
        revision,
        sadr,
        ajuz,
        meter: portable::record(meter, lines)?,
    })
}

/// UTF-8 with no control character, so no `\r` or tab.
fn text(value: &[u8]) -> Option<String> {
    let s = core::str::from_utf8(value).ok()?;
    (!s.chars().any(char::is_control)).then(|| s.into())
}

/// `START-END`.
fn span(text: &[u8]) -> Option<(usize, usize)> {
    let (start, end) = portable::split(text, b'-')?;
    Some((portable::number(start)?, portable::number(end)?))
}

/// Space-separated items, none for an empty value.
fn items<T>(text: &[u8], item: impl Fn(&[u8]) -> Option<T>) -> Option<Vec<T>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    text.split(|b| *b == b' ').map(item).collect()
}

fn rule(id: &[u8]) -> Option<Rule> {
    Rule::ALL
        .into_iter()
        .chain(LEXICON.iter().map(Rule::Lexical))
        .find(|r| r.id().as_bytes() == id)
}

fn trace(steps: &[Step]) -> String {
    let words: Vec<_> = steps
        .iter()
        .map(|s| {
            let beat = s.beat.map_or(String::new(), |b| format!(":{}", b.symbol()));
            format!("{}:{}-{}{beat}", s.rule.id(), s.start, s.end)
        })
        .collect();
    words.join(" ")
}

fn steps(text: &[u8]) -> Option<Vec<Step>> {
    items(text, |item| {
        let (id, rest) = portable::split(item, b':')?;
        let (span, beat) = match portable::split(rest, b':') {
            None => (span(rest)?, None),
            Some((at, b"/")) => (span(at)?, Some(Beat::Mutaharrik)),
            Some((at, b"0")) => (span(at)?, Some(Beat::Sakin)),
            Some(_) => return None,
        };
        Some(Step {
            rule: rule(id)?,
            start: span.0,
            end: span.1,
            beat,
        })
    })
}

fn sites(sites: &[Site]) -> String {
    let words: Vec<_> = sites
        .iter()
        .map(|s| format!("{}:{}-{}:{}", s.choice.id(), s.start, s.end, s.taken))
        .collect();
    words.join(" ")
}

fn parse_sites(text: &[u8]) -> Option<Vec<Site>> {
    items(text, |item| {
        let (id, rest) = portable::split(item, b':')?;
        let (at, taken) = portable::split(rest, b':')?;
        let (start, end) = span(at)?;
        Some(Site {
            choice: Choice::ALL.into_iter().find(|c| c.id().as_bytes() == id)?,
            start,
            end,
            taken: portable::number(taken)?,
        })
    })
}
