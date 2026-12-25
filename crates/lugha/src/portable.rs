//! A verse certificate with the beats it covers, as text that another build can
//! replay (`spec/certificate-v1.md` §2).
//!
//! [`decode`] reads only the canonical form, so every accepted file is the
//! [`encode`] of what it decodes to, and equal records have equal bytes. It is
//! total: malformed input is a [`DecodeError`], never a panic. A decoded
//! record is a claim; [`Portable::verify`] accepts it only after the profile
//! id, the content hash and a replay through [`MeterProfile::check`] agree.

use crate::catalog;
use crate::identity::ContentHash;
use crate::meter::{self, Certificate, MeterProfile, ProfileId, Scope};
use core::fmt::Write as _;
use watad_checker::language::Step;
use watad_types::Beat;

/// The format version this build writes and reads.
pub const FORMAT: u32 = 1;

/// The first line of every record, with [`FORMAT`].
pub const HEADER: &str = "watad-certificate 1";

/// One verse certificate, the profile it names and the input it covers.
///
/// The fields are public, so a `Portable` is a claim however it was made:
/// [`Portable::new`] checks once, but only [`Portable::verify`] says it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portable {
    pub profile: ProfileId,
    pub hash: ContentHash,
    pub scope: Scope,
    pub form: usize,
    pub sadr: Vec<Beat>,
    pub ajuz: Vec<Beat>,
    pub sadr_steps: Vec<Step>,
    pub ajuz_steps: Vec<Step>,
}

/// Why a well-formed record does not verify against a profile.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Rejection {
    #[error("the record names profile {}:{}, not {}:{}", found.family, found.revision, expected.family, expected.revision)]
    Profile {
        expected: ProfileId,
        found: ProfileId,
    },
    #[error(
        "the record's profile hash {found} is not {expected}, the hash of this build's profile"
    )]
    Hash {
        expected: ContentHash,
        found: ContentHash,
    },
    #[error("this build has no profile of family {family}")]
    Unknown { family: u16 },
    #[error("the certificate does not replay on these beats")]
    Replay,
    #[error("this build's profile does not build: {0}")]
    Catalog(#[from] meter::Error),
}

/// Why bytes are not a certificate file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("the file is empty")]
    Empty,
    #[error("the last line has no newline")]
    Unterminated,
    #[error("line {line}: format version {version} is not {FORMAT}, the version this build reads")]
    Version { line: usize, version: String },
    #[error("line {line}: expected {expected}")]
    Malformed { line: usize, expected: &'static str },
}

impl Portable {
    /// The record of a certificate that replays; `None` if it does not.
    pub fn new(
        p: &MeterProfile,
        scope: Scope,
        sadr: &[Beat],
        ajuz: &[Beat],
        c: &Certificate,
    ) -> Option<Self> {
        p.check(scope, sadr, ajuz, c).then(|| Self {
            profile: p.definition().id,
            hash: p.content_hash(),
            scope,
            form: c.form,
            sadr: sadr.to_vec(),
            ajuz: ajuz.to_vec(),
            sadr_steps: c.sadr.clone(),
            ajuz_steps: c.ajuz.clone(),
        })
    }

    /// The certificate this record claims.
    pub fn certificate(&self) -> Certificate {
        Certificate {
            profile: self.profile,
            context: self.scope.context,
            form: self.form,
            sadr: self.sadr_steps.clone(),
            ajuz: self.ajuz_steps.clone(),
        }
    }

    /// Accept the record against `p` only if it names `p`'s id and content
    /// hash and its certificate replays on its beats under its scope.
    pub fn verify(&self, p: &MeterProfile) -> Result<(), Rejection> {
        let id = p.definition().id;
        // `check` refuses another id too; this test comes first only so that
        // the rejection names the id rather than saying the replay failed.
        if self.profile != id {
            return Err(Rejection::Profile {
                expected: id,
                found: self.profile,
            });
        }
        let hash = p.content_hash();
        if self.hash != hash {
            return Err(Rejection::Hash {
                expected: hash,
                found: self.hash,
            });
        }
        if !p.check(self.scope, &self.sadr, &self.ajuz, &self.certificate()) {
            return Err(Rejection::Replay);
        }
        Ok(())
    }

    /// [`Portable::verify`] against this build's built-in profile of the
    /// record's family (circle or usage, [`catalog::by_family`]), which is
    /// returned when the record verifies.
    pub fn verify_builtin(&self) -> Result<MeterProfile, Rejection> {
        let family = self.profile.family;
        let p = catalog::by_family(family)?.ok_or(Rejection::Unknown { family })?;
        self.verify(&p)?;
        Ok(p)
    }

    /// The record's canonical text: ten lines, each ending in `\n`.
    pub fn encode(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(s, "{HEADER}");
        let _ = writeln!(
            s,
            "profile {}:{}",
            self.profile.family, self.profile.revision
        );
        let _ = writeln!(s, "hash {}", self.hash);
        let _ = writeln!(s, "context {}", self.scope.context);
        let _ = writeln!(s, "initial {}", u8::from(self.scope.initial));
        let _ = writeln!(s, "form {}", self.form);
        line(&mut s, "sadr", &symbols(&self.sadr));
        line(&mut s, "ajuz", &symbols(&self.ajuz));
        line(&mut s, "sadr-steps", &steps(&self.sadr_steps));
        line(&mut s, "ajuz-steps", &steps(&self.ajuz_steps));
        s
    }
}

/// A file of records, one after another.
pub fn encode(records: &[Portable]) -> String {
    records.iter().map(Portable::encode).collect()
}

/// The records of a certificate file. Only the canonical form is accepted:
/// `encode(&decode(b)?) == b` for every `b` this returns `Ok` on.
pub fn decode(bytes: &[u8]) -> Result<Vec<Portable>, DecodeError> {
    let mut lines = lines(bytes)?;
    let mut records = Vec::new();
    while let Some(header) = lines.next() {
        records.push(record(header, &mut lines)?);
    }
    Ok(records)
}

/// A line of a file without its `\n`, and its number, counted from 1.
pub type Line<'a> = (&'a [u8], usize);

/// The lines of a certificate file, numbered from 1, once the file is known
/// to be nonempty and to end in `\n`.
pub fn lines(bytes: &[u8]) -> Result<impl Iterator<Item = Line<'_>>, DecodeError> {
    let Some((b'\n', body)) = bytes.split_last() else {
        return Err(if bytes.is_empty() {
            DecodeError::Empty
        } else {
            DecodeError::Unterminated
        });
    };
    Ok(body.split(|b| *b == b'\n').zip(1..))
}

/// The lines of one record after its header. Another record kind that
/// embeds a verse certificate (`spec/certificate-v1.md` §5) reads its own
/// lines with this, so that both kinds keep one canonical form.
pub struct Reader<'a, 'l, I: Iterator<Item = Line<'a>>> {
    lines: &'l mut I,
    /// The number of the last line read.
    last: usize,
}

impl<'a, 'l, I: Iterator<Item = Line<'a>>> Reader<'a, 'l, I> {
    /// A reader of the lines after line `last`.
    pub fn new(lines: &'l mut I, last: usize) -> Self {
        Self { lines, last }
    }

    /// The next line; `expected` names it in the error when it is missing.
    pub fn next(&mut self, expected: &'static str) -> Result<Line<'a>, DecodeError> {
        let line = self
            .lines
            .next()
            .ok_or(malformed(self.last + 1, expected))?;
        self.last = line.1;
        Ok(line)
    }

    /// The next line's value under `key`, parsed; `expected` names the line
    /// in the error when it is missing, has another key or does not parse.
    pub fn take<T>(
        &mut self,
        key: &str,
        expected: &'static str,
        parse: impl FnOnce(&[u8]) -> Option<T>,
    ) -> Result<T, DecodeError> {
        let (text, at) = self.next(expected)?;
        field(text, key)
            .and_then(parse)
            .ok_or(malformed(at, expected))
    }
}

/// Checks that `(text, at)` is the header `KEY 1` of a record kind: `key`,
/// one space and [`FORMAT`]. Another version in canonical digits is a
/// [`DecodeError::Version`]; anything else is malformed, with `expected`.
pub fn header((text, at): Line<'_>, key: &str, expected: &'static str) -> Result<(), DecodeError> {
    let version = field(text, key).ok_or(malformed(at, expected))?;
    if number::<u32>(version) == Some(FORMAT) {
        return Ok(());
    }
    Err(
        if !version.is_empty() && version.iter().all(u8::is_ascii_digit) {
            DecodeError::Version {
                line: at,
                version: String::from_utf8_lossy(version).into_owned(),
            }
        } else {
            malformed(at, expected)
        },
    )
}

/// One verse certificate: `header` is its first line, and the other nine
/// are read from `lines`.
pub fn record<'a>(
    header: Line<'a>,
    lines: &mut impl Iterator<Item = Line<'a>>,
) -> Result<Portable, DecodeError> {
    self::header(header, "watad-certificate", "`watad-certificate 1`")?;
    let mut r = Reader::new(lines, header.1);
    let profile = r.take("profile", "`profile FAMILY:REVISION`", |v| {
        let (family, revision) = split(v, b':')?;
        Some(ProfileId {
            family: number(family)?,
            revision: number(revision)?,
        })
    })?;
    let hash = r.take("hash", "`hash fnv1a64:` and 16 lowercase hex digits", hash)?;
    let context = r.take("context", "`context N`", number)?;
    let initial = r.take("initial", "`initial 0` or `initial 1`", |v| match v {
        b"0" => Some(false),
        b"1" => Some(true),
        _ => None,
    })?;
    let form = r.take("form", "`form N`", number)?;
    let sadr = r.take("sadr", "`sadr` and beats `/` or `0`", beats)?;
    let ajuz = r.take("ajuz", "`ajuz` and beats `/` or `0`", beats)?;
    let sadr_steps = r.take(
        "sadr-steps",
        "`sadr-steps` and steps `CHOICE:START-END`",
        parse_steps,
    )?;
    let ajuz_steps = r.take(
        "ajuz-steps",
        "`ajuz-steps` and steps `CHOICE:START-END`",
        parse_steps,
    )?;
    Ok(Portable {
        profile,
        hash,
        scope: Scope { context, initial },
        form,
        sadr,
        ajuz,
        sadr_steps,
        ajuz_steps,
    })
}

/// A [`DecodeError::Malformed`] at `line`.
pub fn malformed(line: usize, expected: &'static str) -> DecodeError {
    DecodeError::Malformed { line, expected }
}

/// Writes a line: `key` alone, or `key`, one space and a nonempty value.
pub fn line(s: &mut String, key: &str, value: &str) {
    s.push_str(key);
    if !value.is_empty() {
        s.push(' ');
        s.push_str(value);
    }
    s.push('\n');
}

/// The value of a line written by [`fn@line`]: empty for `key` alone.
pub fn field<'a>(text: &'a [u8], key: &str) -> Option<&'a [u8]> {
    let rest = text.strip_prefix(key.as_bytes())?;
    match rest.split_first() {
        None => Some(rest),
        Some((b' ', value)) if !value.is_empty() => Some(value),
        Some(_) => None,
    }
}

/// The parts of `text` before and after its first `at`.
pub fn split(text: &[u8], at: u8) -> Option<(&[u8], &[u8])> {
    let i = text.iter().position(|b| *b == at)?;
    Some((&text[..i], &text[i + 1..]))
}

/// A decimal number with no sign and no leading zero, in range for `T`.
pub fn number<T: TryFrom<u64>>(text: &[u8]) -> Option<T> {
    let canonical = match text {
        [] => false,
        [b'0'] => true,
        [b'0', ..] => false,
        _ => text.iter().all(u8::is_ascii_digit),
    };
    if !canonical {
        return None;
    }
    let mut n = 0u64;
    for d in text {
        n = n.checked_mul(10)?.checked_add(u64::from(d - b'0'))?;
    }
    T::try_from(n).ok()
}

fn hash(text: &[u8]) -> Option<ContentHash> {
    let hex = text.strip_prefix(b"fnv1a64:")?;
    if hex.len() != 16 || !hex.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    // Every byte is a lowercase hex digit, so this is ASCII and has no sign.
    let hex = core::str::from_utf8(hex).ok()?;
    u64::from_str_radix(hex, 16).ok().map(ContentHash)
}

fn symbols(beats: &[Beat]) -> String {
    beats.iter().map(|b| b.symbol()).collect()
}

fn beats(text: &[u8]) -> Option<Vec<Beat>> {
    text.iter()
        .map(|b| match b {
            b'/' => Some(Beat::Mutaharrik),
            b'0' => Some(Beat::Sakin),
            _ => None,
        })
        .collect()
}

fn steps(steps: &[Step]) -> String {
    let mut s = String::new();
    for (i, step) in steps.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        let _ = write!(s, "{}:{}-{}", step.choice, step.start, step.end);
    }
    s
}

fn parse_steps(text: &[u8]) -> Option<Vec<Step>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    text.split(|b| *b == b' ')
        .map(|step| {
            let (choice, span) = split(step, b':')?;
            let (start, end) = split(span, b'-')?;
            Some(Step {
                choice: number(choice)?,
                start: number(start)?,
                end: number(end)?,
            })
        })
        .collect()
}
