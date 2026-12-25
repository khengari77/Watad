#![forbid(unsafe_code)]
use std::fmt;
use std::io::{self, Write};
use std::process::ExitCode;
use watad_lugha::{
    catalog,
    meter::{MeterProfile, Scope},
    portable::{self, Portable},
};
use watad_taqti::composed::{self, Composed, Record};

const HELP: &str = "Watad — explicit beat-level recognition\n\
  watad meters\n\
  watad example METER [FORM] [--circle]\n\
  watad scan SADR AJUZ [--meter METER] [--circle] [--initial] [--context N] [--emit-cert FILE]\n\
  watad verify FILE\n\
  watad scan-text SADR AJUZ [--meter METER] [--circle] [--initial] [--context N] [--emit-cert FILE]\n\
  watad scan-text SADR AJUZ --skeleton [--meter METER] [--circle] [--initial] [--context N]\n\
  watad poem FILE [--meter METER] [--circle]\n\
METER is a 0–21 circle-order ID or an Arabic meter name. Beats: / or 1 = moving,\n\
0 = still. Quote arguments containing spaces. A poem has one `[CONTEXT:] SADR |\n\
AJUZ` per line; an empty AJUZ represents a declared single-line form. Context 0\n\
is ordinary, 1 tasri (first verse only), 2 supplied ridf evidence for Basit, 3 both.\n\
--circle selects unchanged generated forms, including unused rotations.\n\
The usage catalog is a documented source subset, not a complete classical oracle.\n\
scan-text reads fully vocalized Arabic by spec/orthography/kitaba-v1.md and\n\
scans every reading its choice sites allow; scan and poem take beats.\n\
scan-text --skeleton takes text with missing marks and lists the meters that\n\
some beat string its letters allow fits (kitaba-v1, Missing marks): a claim\n\
relative to those constraints, not a reading.\n\
--emit-cert writes each match's certificate with its beats to FILE\n\
(spec/certificate-v1.md), and for scan-text with the text and its trace;\n\
verify replays such a file against this build.";

/// State of stdout for one run.
enum Sink {
    Open,
    ReaderGone,
    Failed(io::Error),
}

struct Out {
    sink: Sink,
}

impl Out {
    fn new() -> Self {
        Self { sink: Sink::Open }
    }

    /// Write one line. A closed reader (`watad meters | head -3`) ends output only:
    /// the run still finishes its computation so certificate replays keep their verdict.
    fn out(&mut self, line: fmt::Arguments<'_>) {
        if !matches!(self.sink, Sink::Open) {
            return;
        }
        match write_line(&mut io::stdout().lock(), line) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => self.sink = Sink::ReaderGone,
            Err(e) => self.sink = Sink::Failed(e),
        }
    }

    fn finish(self) -> io::Result<()> {
        match self.sink {
            Sink::Failed(e) => Err(e),
            Sink::Open | Sink::ReaderGone => Ok(()),
        }
    }
}

fn write_line(w: &mut impl Write, line: fmt::Arguments<'_>) -> io::Result<()> {
    writeln!(w, "{line}")
}

fn load(circle: bool, selected: Option<&str>) -> Result<Vec<MeterProfile>, String> {
    let meters: Vec<_> = catalog::meters()
        .filter(|m| {
            selected.is_none_or(|s| s == m.name_ar() || s.parse::<usize>().ok() == Some(m.id()))
        })
        .collect();
    if meters.is_empty() {
        return Err("unknown meter".into());
    }
    let mut profiles = Vec::new();
    for meter in meters {
        if circle {
            profiles.push(catalog::circle(meter).map_err(|e| e.to_string())?);
        } else if let Some(p) = catalog::hashimi(meter).map_err(|e| e.to_string())? {
            profiles.push(p);
        }
    }
    if profiles.is_empty() {
        return Err("no usage profile for this unused rotation; select --circle".into());
    }
    Ok(profiles)
}

fn parse(s: &str) -> Result<Vec<watad_types::Beat>, String> {
    watad_matcher::parse(s)
        .map_err(|e| format!("invalid beat {:?} at byte {}", e.character, e.byte))
}

fn show(p: &MeterProfile, c: &watad_lugha::meter::Certificate, indent: &str, out: &mut Out) {
    let id = p.definition().id;
    out.out(format_args!(
        "{indent}{} · profile {}:{} · branch {} · class {}",
        p.definition().meter.name_ar(),
        id.family,
        id.revision,
        c.form,
        p.kernel().forms[c.form].class.0
    ));
}

/// The feet of the match `c` on `beats`, each with its changes and beat
/// span, and with `text` the words its beats come from (`watad_taqti::cover`).
fn feet(
    p: &MeterProfile,
    scope: Scope,
    beats: [&[watad_types::Beat]; 2],
    c: &watad_lugha::meter::Certificate,
    text: Option<[(&str, &watad_kitaba::Reading); 2]>,
    indent: &str,
    out: &mut Out,
) -> Result<(), String> {
    let reading = watad_matcher::explain(p, scope, beats[0], beats[1], c)
        .ok_or("certificate replay failed")?;
    for (k, (end, feet)) in [("صدر", reading.sadr), ("عجز", reading.ajuz)]
        .into_iter()
        .enumerate()
    {
        for foot in feet {
            let changes = if foot.changes.is_empty() {
                "سالم".into()
            } else {
                foot.changes
                    .iter()
                    .map(|c| c.name_ar())
                    .collect::<Vec<_>>()
                    .join(" + ")
            };
            let words = match text {
                None => String::new(),
                Some(text) => {
                    let (text, reading) = text[k];
                    let cover = watad_taqti::cover(text, reading, foot.span.clone())
                        .ok_or("a foot covers no beat of its reading")?;
                    let words = if cover.first == cover.last {
                        format!("word {}", cover.first)
                    } else {
                        format!("words {}-{}", cover.first, cover.last)
                    };
                    format!(" · {words} · «{}»", &text[cover.start..cover.end])
                }
            };
            out.out(format_args!(
                "{indent}{end}: {} · {changes} · {}..{}{words}",
                foot.base.name_ar(),
                foot.span.start,
                foot.span.end
            ));
        }
    }
    Ok(())
}

/// Writes `n` records to `file` and says so; with none, writes nothing.
fn write(file: &str, text: &str, n: usize, out: &mut Out) -> Result<(), String> {
    if n == 0 {
        return Ok(());
    }
    std::fs::write(file, text).map_err(|e| format!("{file}: {e}"))?;
    out.out(format_args!(
        "wrote {n} certificate{} to {file}",
        if n == 1 { "" } else { "s" }
    ));
    Ok(())
}

/// What a command found.
enum Verdict {
    /// A match, a checked poem, or an informational command.
    Found,
    /// No match in the selected profiles.
    Nothing,
    /// Too many readings to scan.
    TooMany,
    /// A certificate file with a record that does not verify.
    Rejected,
}

impl Verdict {
    /// [`Verdict::Found`] if anything matched, else [`Verdict::Nothing`].
    fn of(found: bool) -> Self {
        if found {
            Verdict::Found
        } else {
            Verdict::Nothing
        }
    }
}

/// The beats as `/` and `0`.
fn beats(beats: &[watad_types::Beat]) -> String {
    beats.iter().map(|b| b.symbol()).collect()
}

/// The choices a hemistich's reading took: `C2 «لِ» 0`, one per site.
fn sites(text: &str, reading: &watad_kitaba::Reading) -> String {
    if reading.sites.is_empty() {
        return "no choice".into();
    }
    reading
        .sites
        .iter()
        .map(|s| {
            let letter = text.get(s.start..s.end).unwrap_or("");
            format!("{} «{letter}» {}", s.choice.id(), s.taken)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every reading of a verse given as text, and what they say together.
fn scan_text(
    profiles: &[MeterProfile],
    scope: Scope,
    text: [&str; 2],
    emit: Option<&str>,
    out: &mut Out,
) -> Result<Verdict, String> {
    let result =
        watad_taqti::scan(profiles, scope, text[0], text[1]).map_err(|e| refused(e, text))?;
    if !watad_taqti::check(profiles, scope, text[0], text[1], &result) {
        return Err("reading replay failed".into());
    }
    let names = |meters: &[watad_daira::MeterName]| {
        meters
            .iter()
            .map(|m| m.name_ar())
            .collect::<Vec<_>>()
            .join(" ")
    };
    match &result.outcome {
        watad_taqti::Outcome::TooMany { sites } => {
            out.out(format_args!(
                "too many readings: {sites} choice sites, more than {}",
                watad_taqti::CAP
            ));
            return Ok(Verdict::TooMany);
        }
        watad_taqti::Outcome::Certified(m) => out.out(format_args!("certified {}", m.name_ar())),
        watad_taqti::Outcome::Ambiguous(ms) => out.out(format_args!("ambiguous {}", names(ms))),
        watad_taqti::Outcome::None => out.out(format_args!("none")),
    }
    let count = result.candidates.len();
    for (k, c) in result.candidates.iter().enumerate() {
        let meters = c.meters(profiles);
        let fits = if meters.is_empty() {
            "no meter".into()
        } else {
            names(&meters)
        };
        out.out(format_args!("reading {} of {count} · {fits}", k + 1));
        for (half, reading, text) in [("صدر", &c.sadr, text[0]), ("عجز", &c.ajuz, text[1])] {
            out.out(format_args!(
                "  {half} {} · {}",
                beats(&reading.beats()),
                sites(text, reading)
            ));
        }
        let halves = [c.sadr.beats(), c.ajuz.beats()];
        for m in &c.matches {
            let p = &profiles[m.profile];
            show(p, &m.certificate, "  ", out);
            let text = [(text[0], &c.sadr), (text[1], &c.ajuz)];
            feet(
                p,
                scope,
                [&halves[0], &halves[1]],
                &m.certificate,
                Some(text),
                "    ",
                out,
            )?;
        }
    }
    if let Some(file) = emit {
        let mut records = Vec::new();
        for c in &result.candidates {
            for m in &c.matches {
                let p = &profiles[m.profile];
                let sadr = (text[0], &c.sadr);
                let ajuz = (text[1], &c.ajuz);
                records.push(Record::Composed(
                    Composed::new(p, scope, sadr, ajuz, &m.certificate)
                        .ok_or("certificate replay failed")?,
                ));
            }
        }
        write(file, &composed::encode(&records), records.len(), out)?;
    }
    Ok(match result.outcome {
        watad_taqti::Outcome::None => Verdict::Nothing,
        _ => Verdict::Found,
    })
}

/// The meters a verse with missing marks may fit, by the constraints of
/// kitaba-v1's Missing marks section. No beats are printed: no string of the
/// sets is the verse's reading.
fn skeleton(
    profiles: &[MeterProfile],
    scope: Scope,
    text: [&str; 2],
    out: &mut Out,
) -> Result<Verdict, String> {
    use watad_taqti::skeleton::{self as sk, Outcome};
    let result = sk::scan(profiles, scope, text[0], text[1]).map_err(|e| refused(e, text))?;
    if !sk::check(profiles, scope, text[0], text[1], &result) {
        return Err("skeleton replay failed".into());
    }
    let names = |meters: &[watad_daira::MeterName]| {
        meters
            .iter()
            .map(|m| m.name_ar())
            .collect::<Vec<_>>()
            .join(" ")
    };
    match &result.outcome {
        Outcome::TooMany { cap } => {
            out.out(format_args!(
                "too many: the search took more than {cap} steps"
            ));
            return Ok(Verdict::TooMany);
        }
        Outcome::Unique(m) => out.out(format_args!("unique {}", m.name_ar())),
        Outcome::Several(ms) => out.out(format_args!("several {}", names(ms))),
        Outcome::None => out.out(format_args!("none")),
    }
    for (half, markable, unmarked) in [
        ("صدر", result.markable[0], result.unmarked[0]),
        ("عجز", result.markable[1], result.unmarked[1]),
    ] {
        out.out(format_args!(
            "  {half}: no mark on {unmarked} of {markable} letters that take one"
        ));
    }
    for s in &result.survivors {
        let p = &profiles[s.profile];
        let id = p.definition().id;
        out.out(format_args!(
            "  {} · profile {}:{}",
            p.definition().meter.name_ar(),
            id.family,
            id.revision
        ));
    }
    out.out(format_args!(
        "relative to the constraints U1-U8 of kitaba-v1; not a reading"
    ));
    Ok(match result.outcome {
        Outcome::None => Verdict::Nothing,
        _ => Verdict::Found,
    })
}

/// A hemistich's text error, as `صدر: Unknown at bytes 2..3 «x»`.
fn refused(e: watad_taqti::Error, text: [&str; 2]) -> String {
    match e {
        watad_taqti::Error::Text { half, error } => format!(
            "{}: {:?} at bytes {}..{} «{}»",
            half.name_ar(),
            error.fault,
            error.start,
            error.end,
            match half {
                watad_taqti::Half::Sadr => text[0],
                watad_taqti::Half::Ajuz => text[1],
            }
            .get(error.start..error.end)
            .unwrap_or("")
        ),
        watad_taqti::Error::Profile(e) => e.to_string(),
    }
}

/// Replay every record of a certificate file against this build's catalog.
fn verify(file: &str, out: &mut Out) -> Result<Verdict, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let records = composed::decode(&bytes).map_err(|e| format!("{file}: {e}"))?;
    let mut all = true;
    for (k, r) in records.iter().enumerate() {
        let m = r.meter();
        let text = match r {
            Record::Meter(_) => String::new(),
            Record::Composed(c) => format!(" · text kitaba {}", c.revision),
        };
        match r.verify_builtin() {
            Ok(p) => out.out(format_args!(
                "pass {} · {} · profile {}:{} · {} · branch {}{text}",
                k + 1,
                p.definition().meter.name_ar(),
                m.profile.family,
                m.profile.revision,
                m.hash,
                m.form
            )),
            Err(e) => {
                all = false;
                out.out(format_args!("fail {} · {e}", k + 1));
            }
        }
    }
    Ok(if all {
        Verdict::Found
    } else {
        Verdict::Rejected
    })
}

fn run(out: &mut Out) -> Result<Verdict, String> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() || args == ["--help"] || args == ["help"] {
        out.out(format_args!("{HELP}"));
        return Ok(Verdict::Found);
    }
    let command = args.remove(0);
    let mut circle = false;
    let mut initial = false;
    let mut context = 0;
    let mut meter = None;
    let mut emit = None;
    let mut bare = false;
    let mut optioned = false;
    let mut positional = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--circle" => {
                circle = true;
                optioned = true;
            }
            "--initial" => {
                initial = true;
                optioned = true;
            }
            "--skeleton" => {
                if command != "scan-text" {
                    return Err("--skeleton applies to scan-text only".into());
                }
                bare = true;
            }
            "--meter" | "--context" | "--emit-cert" => {
                optioned = true;
                let option = &args[i];
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| format!("{option} requires a value"))?;
                if option == "--meter" {
                    meter = Some(value.clone());
                } else if option == "--emit-cert" {
                    if command != "scan" && command != "scan-text" {
                        return Err("--emit-cert applies to scan and scan-text only".into());
                    }
                    emit = Some(value.clone());
                } else {
                    context = value.parse::<u16>().map_err(|_| "context must be a u16")?;
                }
            }
            a if a.starts_with("--") => return Err(format!("unknown option {a}")),
            _ => positional.push(args[i].clone()),
        }
        i += 1;
    }
    match command.as_str() {
        "meters" if positional.is_empty() => {
            for m in catalog::meters() {
                let count = catalog::hashimi(m)
                    .map_err(|e| e.to_string())?
                    .map(|p| p.definition().forms.len())
                    .unwrap_or(0);
                out.out(format_args!(
                    "{}\t{}\t{}\t{} usage branches",
                    m.id(),
                    m.name_ar(),
                    m.status().name_ar(),
                    count
                ));
            }
            Ok(Verdict::Found)
        }
        "example" if (1..=2).contains(&positional.len()) => {
            let profiles = load(circle, Some(&positional[0]))?;
            let p = &profiles[0];
            let f = positional
                .get(1)
                .map(|s| s.parse::<usize>())
                .transpose()
                .map_err(|_| "invalid branch")?
                .unwrap_or(0);
            let f = p.kernel().forms.get(f).ok_or("branch is out of range")?;
            if f.context != 0 {
                eprintln!(
                    "This branch requires context {}{}",
                    f.context,
                    if f.initial_only {
                        " and an initial verse"
                    } else {
                        ""
                    }
                );
            }
            let s: String = f
                .sadr
                .iter()
                .flat_map(|s| s.words[0].iter())
                .map(|b| if *b == 1 { '/' } else { '0' })
                .collect();
            let a: String = f
                .ajuz
                .iter()
                .flat_map(|s| s.words[0].iter())
                .map(|b| if *b == 1 { '/' } else { '0' })
                .collect();
            out.out(format_args!("{s} | {a}"));
            Ok(Verdict::Found)
        }
        "scan" if positional.len() == 2 => {
            let profiles = load(circle, meter.as_deref())?;
            let (s, a) = (parse(&positional[0])?, parse(&positional[1])?);
            let scope = Scope { context, initial };
            let found =
                watad_matcher::recognize(&profiles, scope, &s, &a).map_err(|e| e.to_string())?;
            for m in &found {
                let p = &profiles[m.profile];
                show(p, &m.certificate, "", out);
                feet(p, scope, [&s, &a], &m.certificate, None, "  ", out)?;
            }
            if let Some(file) = &emit {
                let mut records = Vec::new();
                for m in &found {
                    let p = &profiles[m.profile];
                    records.push(
                        Portable::new(p, scope, &s, &a, &m.certificate)
                            .ok_or("certificate replay failed")?,
                    );
                }
                write(file, &portable::encode(&records), records.len(), out)?;
            }
            Ok(Verdict::of(!found.is_empty()))
        }
        "verify" if positional.len() == 1 && !optioned => verify(&positional[0], out),
        "scan-text" if positional.len() == 2 && bare => {
            if emit.is_some() {
                return Err("--emit-cert does not apply to --skeleton: no reading is found".into());
            }
            let profiles = load(circle, meter.as_deref())?;
            let scope = Scope { context, initial };
            skeleton(&profiles, scope, [&positional[0], &positional[1]], out)
        }
        "scan-text" if positional.len() == 2 => {
            let profiles = load(circle, meter.as_deref())?;
            let scope = Scope { context, initial };
            scan_text(
                &profiles,
                scope,
                [&positional[0], &positional[1]],
                emit.as_deref(),
                out,
            )
        }
        "poem" if positional.len() == 1 => {
            let profiles = load(circle, meter.as_deref())?;
            let text = std::fs::read_to_string(&positional[0]).map_err(|e| e.to_string())?;
            let mut verses = Vec::new();
            for (line, content) in text
                .lines()
                .enumerate()
                .filter(|(_, s)| !s.trim().is_empty())
            {
                let (line_context, content) = if let Some((prefix, tail)) = content.split_once(':')
                {
                    (
                        prefix
                            .trim()
                            .parse::<u16>()
                            .map_err(|_| format!("line {} has an invalid context", line + 1))?,
                        tail,
                    )
                } else {
                    (context, content)
                };
                let (s, a) = content
                    .split_once('|')
                    .ok_or_else(|| format!("line {} requires SADR | AJUZ", line + 1))?;
                verses.push(watad_qasida::Verse {
                    context: line_context,
                    sadr: parse(s)?,
                    ajuz: parse(a)?,
                });
            }
            let found = watad_qasida::recognize(&profiles, &verses).map_err(|e| e.to_string())?;
            for m in &found {
                let p = &profiles[m.profile];
                if !watad_qasida::check(p, &verses, &m.certificates) {
                    return Err("poem certificate replay failed".into());
                }
                for c in &m.certificates {
                    show(p, c, "", out);
                }
            }
            Ok(Verdict::of(!found.is_empty()))
        }
        _ => Err(HELP.into()),
    }
}

fn finish(out: Out, code: ExitCode) -> ExitCode {
    match out.finish() {
        Ok(()) => code,
        Err(e) => {
            eprintln!("watad: cannot write output: {e}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    let mut out = Out::new();
    match run(&mut out) {
        Ok(Verdict::Found) => finish(out, ExitCode::SUCCESS),
        Ok(Verdict::Nothing) => {
            out.out(format_args!("No match in the selected profiles."));
            finish(out, ExitCode::from(1))
        }
        Ok(Verdict::TooMany) => finish(out, ExitCode::from(3)),
        Ok(Verdict::Rejected) => finish(out, ExitCode::from(1)),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ClosedPipe;

    impl Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn write_line_returns_broken_pipe_error() {
        let err = write_line(&mut ClosedPipe, format_args!("watad meters")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn an_open_pipe_gets_the_line() {
        let mut buf: Vec<u8> = Vec::new();
        write_line(&mut buf, format_args!("1\tالبسيط")).unwrap();
        assert_eq!(buf, "1\tالبسيط\n".as_bytes());
    }
}
