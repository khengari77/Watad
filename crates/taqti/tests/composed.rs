//! Composed certificates (`spec/certificate-v1.md` §5): the example, round
//! trip, the one canonical form, replay of tampered records, and the map from
//! feet to words.

use core::ops::Range;
use proptest::prelude::*;
use watad_daira::MeterName;
use watad_kitaba::{REVISION, Reading};
use watad_lugha::{
    catalog,
    meter::{MeterProfile, Scope},
    portable::{self, DecodeError},
};
use watad_taqti::composed::{self, Composed, Hemistich, Record, Rejection};
use watad_taqti::{Cover, Half, cover, scan};
use watad_types::Beat;

const SADR: &str = "قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ";
const AJUZ: &str = "بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ";
const SCOPE: Scope = Scope {
    context: 0,
    initial: false,
};

fn profiles() -> Vec<MeterProfile> {
    catalog::meters()
        .filter_map(|m| catalog::hashimi(m).unwrap())
        .collect()
}

fn tawil() -> MeterProfile {
    catalog::hashimi(MeterName::Tawil).unwrap().unwrap()
}

/// The first ```text block after `heading` in the certificate spec.
fn example(heading: &str) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/certificate-v1.md");
    let spec = std::fs::read_to_string(path).unwrap();
    let section = spec.split(heading).nth(1).unwrap();
    let block = section.split("```text\n").nth(1).unwrap();
    block.split("```").next().unwrap().to_owned()
}

/// Every composed record a scan of the verse under `profiles` gives: one for
/// each match of each reading.
fn records(profiles: &[MeterProfile], scope: Scope, sadr: &str, ajuz: &str) -> Vec<Composed> {
    let result = scan(profiles, scope, sadr, ajuz).unwrap();
    let mut out = Vec::new();
    for c in &result.candidates {
        for m in &c.matches {
            let p = &profiles[m.profile];
            let r = Composed::new(p, scope, (sadr, &c.sadr), (ajuz, &c.ajuz), &m.certificate);
            out.push(r.unwrap());
        }
    }
    out
}

fn tawil_record() -> Composed {
    let mut r = records(&profiles(), SCOPE, SADR, AJUZ);
    assert_eq!(r.len(), 1);
    r.remove(0)
}

fn decode(text: &str) -> Result<Vec<Record>, DecodeError> {
    composed::decode(text.as_bytes())
}

#[test]
fn the_muallaqa_verse_is_the_example_in_the_spec() {
    let r = tawil_record();
    let text = example("## 5. Composed certificates");
    assert_eq!(r.encode(), text);
    // Its verse certificate is §4's.
    assert_eq!(r.meter.encode(), example("## 4. Example"));
    assert!(text.ends_with(&r.meter.encode()));
    assert_eq!(decode(&text), Ok(vec![Record::Composed(r.clone())]));
    assert_eq!(r.revision, REVISION);
    assert_eq!(r.sadr.text, SADR);
    assert_eq!(r.ajuz.text, AJUZ);
    assert_eq!(r.verify(&tawil()), Ok(()));
    let p = r.verify_builtin().unwrap();
    assert_eq!(p.definition().meter, MeterName::Tawil);
    assert_eq!(Record::Composed(r.clone()).meter(), &r.meter);
}

#[test]
fn a_reading_that_is_not_its_text_gets_no_record() {
    let p = tawil();
    let s = watad_kitaba::convert(SADR, &[]).unwrap();
    let a = watad_kitaba::convert(AJUZ, &[]).unwrap();
    let c = p.recognize(SCOPE, &s.beats(), &a.beats()).unwrap().unwrap();
    assert!(Composed::new(&p, SCOPE, (SADR, &s), (AJUZ, &a), &c).is_some());
    // The reading of another text, another revision, or a certificate that
    // does not replay.
    assert!(Composed::new(&p, SCOPE, (AJUZ, &s), (AJUZ, &a), &c).is_none());
    assert!(Composed::new(&p, SCOPE, (SADR, &s), (SADR, &a), &c).is_none());
    let old = Reading {
        revision: 1,
        ..a.clone()
    };
    assert!(Composed::new(&p, SCOPE, (SADR, &s), (AJUZ, &old), &c).is_none());
    let mut wrong = c;
    wrong.form = 0;
    assert!(Composed::new(&p, SCOPE, (SADR, &s), (AJUZ, &a), &wrong).is_none());
}

#[test]
fn a_file_holds_both_kinds_in_any_order() {
    let r = tawil_record();
    let records = vec![
        Record::Meter(r.meter.clone()),
        Record::Composed(r.clone()),
        Record::Composed(r.clone()),
        Record::Meter(r.meter.clone()),
    ];
    let text = composed::encode(&records);
    assert_eq!(
        text,
        format!(
            "{}{}{}{}",
            r.meter.encode(),
            r.encode(),
            r.encode(),
            r.meter.encode()
        )
    );
    assert_eq!(composed::decode(text.as_bytes()), Ok(records.clone()));
    for record in &records {
        assert!(record.verify_builtin().is_ok());
    }
    // A reader of verse certificates alone refuses a composed record at its
    // first line.
    let line = text.lines().position(|l| l == composed::HEADER).unwrap() + 1;
    assert!(matches!(
        portable::decode(text.as_bytes()),
        Err(DecodeError::Malformed { line: l, .. }) if l == line
    ));
}

#[test]
fn every_reading_of_an_ambiguous_verse_gets_a_record_per_match() {
    let rajaz = ["فِي أَبْحُرِ الْأَرْجَازِ بَحْرٌ يَسْهُلُ", "مُسْتَفْعِلُنْ مُسْتَفْعِلُنْ مُسْتَفْعِلُ"];
    let p = profiles();
    let all = records(&p, SCOPE, rajaz[0], rajaz[1]);
    let meters: Vec<_> = all
        .iter()
        .map(|r| r.verify_builtin().unwrap().definition().meter)
        .collect();
    assert!(meters.contains(&MeterName::Kamil), "{meters:?}");
    assert!(meters.contains(&MeterName::Rajaz), "{meters:?}");
    let file: Vec<_> = all.into_iter().map(Record::Composed).collect();
    let text = composed::encode(&file);
    assert_eq!(composed::decode(text.as_bytes()), Ok(file));
}

/// The example with `from` replaced by `to` once, decoded.
fn tampered(from: &str, to: &str) -> Composed {
    let text = tawil_record().encode();
    assert!(text.contains(from), "{from}");
    match decode(&text.replacen(from, to, 1)).unwrap().remove(0) {
        Record::Composed(r) => r,
        Record::Meter(_) => unreachable!(),
    }
}

#[test]
fn a_mark_the_trace_does_not_record_is_not_tampering() {
    // The trace names rules, not vowels: حَبِيبٌ reads as حَبِيبٍ does, so
    // the record is a true claim about the changed text too.
    let r = tampered("حَبِيبٍ", "حَبِيبٌ");
    assert_eq!(r.verify(&tawil()), Ok(()));
}

#[test]
fn a_tampered_text_or_choice_does_not_replay() {
    for (from, to, half) in [
        // A mark of the text, at the start, in the middle and at the end.
        ("sadr-text قِ", "sadr-text قْ", Half::Sadr),
        ("حَبِيبٍ", "حَبِيبِ", Half::Sadr),
        ("فَحَوْمَلِ\n", "فَحَوْمَلْ\n", Half::Ajuz),
        // The option at a site, its choice and its letter.
        ("sadr-sites C2:79-83:0", "sadr-sites C2:79-83:1", Half::Sadr),
        ("ajuz-sites C2:84-88:0", "ajuz-sites C3:84-88:0", Half::Ajuz),
        ("ajuz-sites C2:84-88:0", "ajuz-sites C2:80-84:0", Half::Ajuz),
        ("ajuz-sites C2:84-88:0", "ajuz-sites", Half::Ajuz),
        (
            "sadr-sites C2:79-83:0",
            "sadr-sites C2:79-83:0 C3:0-4:0",
            Half::Sadr,
        ),
        // A step's rule, span and beat, a dropped step, an added one.
        ("sadr-trace K01:0-4:/", "sadr-trace K06:0-4:/", Half::Sadr),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0-3:/", Half::Sadr),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0-4:0", Half::Sadr),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0-4", Half::Sadr),
        (" K10:17-19", "", Half::Ajuz),
        (" K10:17-19", " K10:17-19 L09:17-19", Half::Ajuz),
        (" K17:84-88:0\n", "\n", Half::Ajuz),
    ] {
        let r = tampered(from, to);
        assert_eq!(r.verify(&tawil()), Err(Rejection::Trace(half)), "{to}");
        assert_eq!(
            r.verify_builtin().err(),
            Some(Rejection::Trace(half)),
            "{to}"
        );
    }
}

#[test]
fn beats_that_do_not_follow_from_the_text_fail() {
    // The meter part's beats, changed so that its certificate would still
    // replay on them: a different reading of the same verse.
    let mut r = tawil_record();
    let other = watad_kitaba::convert(AJUZ, &[1]).unwrap();
    r.meter.ajuz = other.beats();
    assert_eq!(r.verify(&tawil()), Err(Rejection::Beats(Half::Ajuz)));
    // As text: a changed beat, and an emptied half.
    let r = tampered("sadr //0/0", "sadr //0//");
    assert_eq!(r.verify(&tawil()), Err(Rejection::Beats(Half::Sadr)));
    let r = tampered("ajuz //0/0//0/0/0//0///0//0\n", "ajuz\n");
    assert_eq!(r.verify(&tawil()), Err(Rejection::Beats(Half::Ajuz)));
    // A verse certificate whose beats agree but whose steps do not replay.
    let r = tampered(" 1:12-16 ", " 0:12-16 ");
    assert_eq!(
        r.verify(&tawil()),
        Err(Rejection::Meter(portable::Rejection::Replay))
    );
}

/// The example with each `from` replaced by its `to` once, decoded.
fn tampered_all(changes: &[(&str, &str)]) -> Composed {
    let mut text = tawil_record().encode();
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    match decode(&text).unwrap().remove(0) {
        Record::Composed(r) => r,
        Record::Meter(_) => unreachable!(),
    }
}

#[test]
fn a_record_with_two_faults_names_the_first_step() {
    // §5's steps in order: the revision, both traces, both halves' beats,
    // the verse certificate; within a step the صدر first.
    let revision = ("kitaba 2\n", "kitaba 3\n");
    let sadr_trace = ("sadr-text قِ", "sadr-text قْ");
    let ajuz_trace = ("بَيْنَ", "بَيْنَنَ");
    let sadr_beats = (
        "sadr //0/0//0/0/0//0/0//0//0\n",
        "sadr //0/0//0/0/0//0/0//0///\n",
    );
    let ajuz_beats = ("ajuz //0/0//0/0/0//0///0//0\n", "ajuz\n");
    let steps = (" 1:12-16 ", " 0:12-16 ");
    for (changes, rejection) in [
        (vec![revision, sadr_trace], Rejection::Revision { found: 3 }),
        (vec![ajuz_trace, sadr_beats], Rejection::Trace(Half::Ajuz)),
        (vec![sadr_trace, ajuz_trace], Rejection::Trace(Half::Sadr)),
        (vec![ajuz_beats, sadr_trace], Rejection::Trace(Half::Sadr)),
        (vec![sadr_beats, ajuz_beats], Rejection::Beats(Half::Sadr)),
        (vec![ajuz_trace, steps], Rejection::Trace(Half::Ajuz)),
        (vec![ajuz_beats, steps], Rejection::Beats(Half::Ajuz)),
    ] {
        let r = tampered_all(&changes);
        assert_eq!(r.verify(&tawil()), Err(rejection.clone()), "{changes:?}");
        assert_eq!(r.verify_builtin().err(), Some(rejection), "{changes:?}");
    }
}

#[test]
fn another_revision_or_profile_fails() {
    for found in [1, 3, 20] {
        let r = tampered("kitaba 2\n", &format!("kitaba {found}\n"));
        assert_eq!(r.verify(&tawil()), Err(Rejection::Revision { found }));
        assert_eq!(
            r.verify_builtin().err(),
            Some(Rejection::Revision { found })
        );
    }
    let r = tampered("profile 2000:1", "profile 2000:2");
    assert!(matches!(
        r.verify(&tawil()),
        Err(Rejection::Meter(portable::Rejection::Profile { .. }))
    ));
    let r = tampered("fnv1a64:deacac17", "fnv1a64:deacac18");
    assert!(matches!(
        r.verify_builtin(),
        Err(Rejection::Meter(portable::Rejection::Hash { .. }))
    ));
    let r = tampered("profile 2000:1", "profile 2099:1");
    assert_eq!(
        r.verify_builtin().err(),
        Some(Rejection::Meter(portable::Rejection::Unknown {
            family: 2099
        }))
    );
    // The right profile of the wrong meter.
    let hazaj = catalog::hashimi(MeterName::Hazaj).unwrap().unwrap();
    assert!(matches!(
        tawil_record().verify(&hazaj),
        Err(Rejection::Meter(portable::Rejection::Profile { .. }))
    ));
}

#[test]
fn a_rejection_says_which_half_and_why() {
    let cases = [
        (
            Rejection::Revision { found: 1 },
            format!("the record reads its text by kitaba revision 1, not {REVISION}, this build's"),
        ),
        (
            Rejection::Trace(Half::Ajuz),
            "the عجز's trace is not what kitaba gives for its text under its choices".into(),
        ),
        (
            Rejection::Beats(Half::Sadr),
            "the صدر beats of the verse certificate are not the beats of its trace".into(),
        ),
        (
            Rejection::Meter(portable::Rejection::Replay),
            "the certificate does not replay on these beats".into(),
        ),
    ];
    for (r, text) in cases {
        assert_eq!(r.to_string(), text);
    }
}

fn decode_error(text: &str) -> DecodeError {
    decode(text).unwrap_err()
}

#[test]
fn only_the_canonical_form_decodes() {
    let good = tawil_record().encode();
    let malformed = |line: usize| move |e: DecodeError| matches!(e, DecodeError::Malformed { line: l, .. } if l == line);
    for (from, to, line) in [
        ("watad-text-certificate 1", "watad-text-certificate  1", 1),
        ("watad-text-certificate 1", "watad-text-certificate", 1),
        ("watad-text-certificate 1", "watad-certificates 1", 1),
        ("watad-text-certificate 1", "text-certificate 1", 1),
        ("kitaba 2", "kitaba 02", 2),
        ("kitaba 2", "kitaba 2 ", 2),
        ("kitaba 2", "kitaba", 2),
        ("kitaba 2", "kitaba 70000", 2),
        ("kitaba 2", "revision 2", 2),
        ("sadr-text قِ", "sadr-text\tقِ", 3),
        ("وَمَنْزِلِ\n", "وَمَنْزِلِ\r\n", 3),
        ("sadr-text", "ajuz-text", 3),
        ("sadr-trace K01:0-4:/", "sadr-trace  K01:0-4:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:00-4:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K1:0-4:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K19:0-4:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace L24:0-4:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace k01:0-4:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0-4:1", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0-4:", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0-4:/:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K01:0-4-5:/", 4),
        ("sadr-trace K01:0-4:/", "sadr-trace K01", 4),
        (" K17:79-83:0\n", " K17:79-83:0 \n", 4),
        ("sadr-sites C2:79-83:0", "sadr-sites C2:79-83:00", 5),
        ("sadr-sites C2:79-83:0", "sadr-sites C4:79-83:0", 5),
        ("sadr-sites C2:79-83:0", "sadr-sites C2:79-83:256", 5),
        ("sadr-sites C2:79-83:0", "sadr-sites C2:79-83", 5),
        ("sadr-sites C2:79-83:0", "sadr-sites C2:79-83:0 ", 5),
        ("ajuz-sites C2:84-88:0", "ajuz-sites C2:84-88:x", 8),
        ("watad-certificate 1", "watad-text-certificate 1", 9),
        ("form 1", "form 01", 14),
    ] {
        assert!(good.contains(from), "{from}");
        let e = decode_error(&good.replacen(from, to, 1));
        assert!(malformed(line)(e.clone()), "{to:?}: {e:?}");
    }
    // Other versions, of either kind.
    for (from, to, line, version) in [
        (
            "watad-text-certificate 1",
            "watad-text-certificate 2",
            1,
            "2",
        ),
        (
            "watad-text-certificate 1",
            "watad-text-certificate 01",
            1,
            "01",
        ),
        ("watad-certificate 1", "watad-certificate 2", 9, "2"),
    ] {
        assert_eq!(
            decode_error(&good.replacen(from, to, 1)),
            DecodeError::Version {
                line,
                version: version.into()
            }
        );
    }
    let e = decode_error(&format!("{good}garbage\n"));
    assert!(malformed(19)(e));
    assert_eq!(decode_error(""), DecodeError::Empty);
    assert_eq!(
        decode_error(&good[..good.len() - 1]),
        DecodeError::Unterminated
    );
}

#[test]
fn a_truncated_record_names_the_missing_line() {
    let good = tawil_record().encode();
    let lines: Vec<&str> = good.lines().collect();
    assert_eq!(lines.len(), 18);
    for n in 1..lines.len() {
        let text: String = lines[..n].iter().map(|l| format!("{l}\n")).collect();
        let e = decode_error(&text);
        assert!(
            matches!(e, DecodeError::Malformed { line, .. } if line == n + 1),
            "{n}: {e:?}"
        );
    }
}

#[test]
fn an_empty_half_is_its_keys_alone() {
    let mut r = tawil_record();
    r.ajuz.text.clear();
    r.ajuz.steps.clear();
    r.ajuz.sites.clear();
    r.meter.ajuz.clear();
    let text = r.encode();
    assert!(text.contains("\najuz-text\najuz-trace\najuz-sites\nwatad-certificate 1\n"));
    assert_eq!(decode(&text), Ok(vec![Record::Composed(r.clone())]));
    // kitaba reads the empty text as no letters, so only the verse
    // certificate is wrong: الطويل has no single-line form.
    assert_eq!(
        r.verify(&tawil()),
        Err(Rejection::Meter(portable::Rejection::Replay))
    );
}

#[test]
fn the_feet_of_the_muallaqa_verse_cover_its_words() {
    let r = tawil_record();
    fn feet(revision: u16, h: &Hemistich, spans: Vec<Range<usize>>) -> Vec<(&str, usize, usize)> {
        spans
            .into_iter()
            .map(|span| {
                let c = cover(&h.text, &h.reading(revision), span).unwrap();
                (&h.text[c.start..c.end], c.first, c.last)
            })
            .collect()
    }
    assert_eq!(
        feet(
            r.revision,
            &r.sadr,
            r.meter.sadr_steps.iter().map(|s| s.start..s.end).collect()
        ),
        [
            ("قِفَا نَبْ", 1, 2),
            ("كِ مِنْ ذِكْرَى", 2, 4),
            ("حَبِيبٍ", 5, 5),
            ("وَمَنْزِلِ", 6, 6),
        ]
    );
    // A doubled letter split by a foot is in both; the ال before it, which
    // gives no beat, is in the foot before.
    assert_eq!(
        feet(
            r.revision,
            &r.ajuz,
            r.meter.ajuz_steps.iter().map(|s| s.start..s.end).collect()
        ),
        [
            ("بِسِقْطِ اللِّ", 1, 2),
            ("لِّوَى بَيْنَ الدَّ", 2, 4),
            ("دَّخُولِ", 4, 4),
            ("فَحَوْمَلِ", 5, 5),
        ]
    );
}

#[test]
fn a_cover_needs_beats_of_the_reading() {
    let reading = watad_kitaba::convert(SADR, &[]).unwrap();
    let n = reading.beats().len();
    assert_eq!(n, 23);
    let all = cover(SADR, &reading, 0..n).unwrap();
    assert_eq!(
        all,
        Cover {
            start: 0,
            end: SADR.len(),
            first: 1,
            last: 6
        }
    );
    // One beat: the ساكن ا of قِفَا, and the تنوين of حَبِيبٍ, which shares
    // its letter with the beat before.
    let alif = SADR.find('ا').unwrap();
    assert_eq!(
        cover(SADR, &reading, 2..3),
        Some(Cover {
            start: alif,
            end: alif + 2,
            first: 1,
            last: 1
        })
    );
    let tanwin = cover(SADR, &reading, 16..17).unwrap();
    assert_eq!(cover(SADR, &reading, 15..16), Some(tanwin));
    assert_eq!(&SADR[tanwin.start..tanwin.end], "بٍ");
    assert_eq!(cover(SADR, &reading, n..n), None);
    assert_eq!(cover(SADR, &reading, 3..3), None);
    assert_eq!(cover(SADR, &reading, n - 1..n + 1), None);
    assert_eq!(cover(SADR, &reading, n + 1..n + 2), None);
    #[allow(clippy::reversed_empty_ranges)]
    let backwards = 5..3;
    assert_eq!(cover(SADR, &reading, backwards), None);
    // Words are counted between spaces, however many.
    let spaced = "  قِفَا   نَبْكِ";
    let reading = watad_kitaba::convert(spaced, &[]).unwrap();
    let c = cover(spaced, &reading, 4..5).unwrap();
    assert_eq!((c.first, c.last), (2, 2), "{c:?}");
    assert_eq!(&spaced[c.start..c.end], "بْ");
    // A run of tatweels alone, which kitaba skips, is no word.
    for stray in ["قِفَا ـ نَبْكِ", "قِفَا ـــ نَبْكِ", "ـ قِفَا نَبْكِ", "قِفَاـ نَـبْكِ"]
    {
        let reading = watad_kitaba::convert(stray, &[]).unwrap();
        let c = cover(stray, &reading, 4..5).unwrap();
        assert_eq!((c.first, c.last), (2, 2), "{stray}: {c:?}");
        assert_eq!(&stray[c.start..c.end], "بْ", "{stray}");
    }
}

/// The feet of `text` read with no choice, one per span, as the text each
/// covers and its first and last word.
fn feet_of(text: &str, spans: &[Range<usize>]) -> Vec<(String, usize, usize)> {
    let reading = watad_kitaba::convert(text, &[]).unwrap();
    assert_eq!(reading.beats().len(), spans.last().unwrap().end, "{text}");
    spans
        .iter()
        .map(|span| {
            let c = cover(text, &reading, span.clone()).unwrap();
            (text[c.start..c.end].to_owned(), c.first, c.last)
        })
        .collect()
}

#[test]
fn a_tanwin_before_hamzat_al_wasl_is_in_both_feet() {
    // الرمل: فاعلاتُ with الكف ends in the `/` of تٌ, and the next فاعلاتن
    // opens with its tanwin, a second `/` (K16) of the same letter.
    let text = "قَالَ بَيْتٌ انْطَلَقْنَا جَاءَ مَنْ";
    assert_eq!(
        feet_of(text, &[0..6, 6..13, 13..18]),
        [
            ("قَالَ بَيْتٌ".to_owned(), 1, 2),
            ("تٌ انْطَلَقْنَا".to_owned(), 2, 3),
            ("جَاءَ مَنْ".to_owned(), 4, 5),
        ]
    );
    let reading = watad_kitaba::convert(text, &[]).unwrap();
    let ta = text.find("تٌ").unwrap();
    let steps: Vec<_> = reading
        .steps
        .iter()
        .filter(|s| s.start == ta)
        .map(|s| (s.rule, s.beat))
        .collect();
    use watad_kitaba::Rule;
    assert_eq!(
        steps,
        [
            (Rule::Haraka, Some(Beat::Mutaharrik)),
            (Rule::Joined, Some(Beat::Mutaharrik))
        ]
    );
}

#[test]
fn a_doubled_letter_inside_one_foot_is_in_that_foot_alone() {
    // مستفعلن three times: each قٌّ gives `0` `/` `0` inside one foot.
    let text = "حَقٌّ لَهُمْ حَقٌّ لَهُمْ حَقٌّ لَهُمْ";
    let foot = "حَقٌّ لَهُمْ".to_owned();
    assert_eq!(
        feet_of(text, &[0..7, 7..14, 14..21]),
        [(foot.clone(), 1, 2), (foot.clone(), 3, 4), (foot, 5, 6)]
    );
}

/// Vocalized words that give the multi-beat letters of kitaba-v1 and lexicon-v1
/// (for example doubled letters, tanwin, a tanwin before همزة الوصل, آ, the
/// dagger alif, a lengthened last vowel, a صلة and a ساكن the lexical table
/// adds), and letters that give no beat.
const WORDS: [&str; 26] = [
    "قِفَا",
    "نَبْكِ",
    "مِنْ",
    "ذِكْرَى",
    "حَبِيبٍ",
    "وَمَنْزِلِ",
    "بِسِقْطِ",
    "اللِّوَى",
    "بَيْنَ",
    "الدَّخُولِ",
    "فَحَوْمَلِ",
    "حَقٌّ",
    "لَهُمْ",
    "لَحَقٌّ",
    "بَيْتٌ",
    "انْطَلَقْنَا",
    "قَالَ",
    "جَاءَ",
    "آمَنَ",
    "بِهِ",
    "قَوْمُهُ",
    "هٰذَا",
    "كِتَابٌ",
    "دَاوُدَ",
    "عَمْرٌو",
    "أُولَئِكَ",
];

/// A doubled letter with tanwin, قٌّ, which gives `0` `/` `0`.
const DOUBLED_TANWIN: &str = "قَالُوا لَحَقٌّ شَاعِرٌ قَالُوا لَهُمْ";

#[test]
fn a_doubled_letter_with_tanwin_is_in_both_feet() {
    // مستفعلن three times: the second foot opens with the `/` of قٌّ, whose
    // `0` before it ends the first and whose tanwin is the second's.
    let reading = watad_kitaba::convert(DOUBLED_TANWIN, &[]).unwrap();
    assert_eq!(reading.beats().len(), 21);
    let feet: Vec<_> = [0..7, 7..14, 14..21]
        .into_iter()
        .map(|span| {
            let c = cover(DOUBLED_TANWIN, &reading, span).unwrap();
            (&DOUBLED_TANWIN[c.start..c.end], c.first, c.last)
        })
        .collect();
    assert_eq!(
        feet,
        [("قَالُوا لَحَقٌّ", 1, 2), ("قٌّ شَاعِرٌ", 2, 3), ("قَالُوا لَهُمْ", 4, 5),]
    );
    let qaf = DOUBLED_TANWIN.find("قٌّ").unwrap();
    let steps: Vec<_> = reading.steps.iter().filter(|s| s.start == qaf).collect();
    assert_eq!(steps.len(), 3, "{steps:?}");
}

/// A letter of the spelled verses: none is ا, و, ي, ه, ل or a hamza, so no
/// rule but K01, K02 and K05 applies and no word is in a table.
const CONSONANTS: [char; 10] = ['ب', 'ت', 'د', 'ر', 'س', 'ع', 'ق', 'م', 'ن', 'ج'];
/// Letters that may carry an ا: no clitic, so no ا is read as همزة الوصل.
const BEFORE_ALIF: [char; 6] = ['ت', 'د', 'ر', 'س', 'ع', 'ن'];

/// A spelling of `beats`: a متحرك letter with a vowel, then for a ساكن a
/// letter with a sukun or the long vowel of that vowel. A word break may
/// come before any متحرك letter.
fn spell(beats: &[Beat], picks: &[usize]) -> String {
    let mut out = String::new();
    let mut pick = picks.iter().cycle().copied();
    let mut vowel = None;
    for (i, beat) in beats.iter().enumerate() {
        let k = pick.next().unwrap_or(0);
        match beat {
            Beat::Mutaharrik => {
                if i > 0 && k % 3 == 0 {
                    out.push(' ');
                }
                let long = beats.get(i + 1) == Some(&Beat::Sakin) && k % 2 == 1;
                let letters: &[char] = if long { &BEFORE_ALIF } else { &CONSONANTS };
                out.push(letters[k % letters.len()]);
                let v = ['\u{64E}', '\u{64F}', '\u{650}'][(k / 7) % 3];
                out.push(v);
                vowel = long.then_some(v);
            }
            Beat::Sakin => match vowel.take() {
                Some('\u{64E}') => out.push('ا'),
                Some('\u{64F}') => out.push('و'),
                Some(_) => out.push('ي'),
                None => {
                    out.push(CONSONANTS[k % CONSONANTS.len()]);
                    out.push('\u{652}');
                }
            },
        }
    }
    out
}

/// The beats of form `f`, taking alternative `picks[i] % len` at slot `i`.
fn sample(p: &MeterProfile, f: usize, picks: &[usize]) -> (Vec<Beat>, Vec<Beat>) {
    let form = &p.kernel().forms[f];
    let beat = |b: &u8| {
        if *b == 1 {
            Beat::Mutaharrik
        } else {
            Beat::Sakin
        }
    };
    let half = |n: usize, offset: usize, sadr: bool| {
        (0..n)
            .flat_map(|i| {
                let slot = if sadr { &form.sadr[i] } else { &form.ajuz[i] };
                let k = picks.get(offset + i).copied().unwrap_or(0) % slot.words.len();
                slot.words[k].iter().map(beat).collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let sadr = half(form.sadr.len(), 0, true);
    let ajuz = half(form.ajuz.len(), form.sadr.len(), false);
    (sadr, ajuz)
}

proptest! {
    /// A verse spelled from beats a profile allows: every record its scan
    /// gives verifies and round-trips, there is at least one, and its feet
    /// cover the text in order.
    #[test]
    fn every_emitted_record_verifies(
        meter in 0usize..22,
        circle in any::<bool>(),
        f in any::<usize>(),
        picks in prop::collection::vec(any::<usize>(), 1..24),
        byte in any::<usize>(),
        value in any::<u8>(),
    ) {
        let m = catalog::meters().nth(meter).unwrap();
        let p = match (circle, catalog::hashimi(m).unwrap()) {
            (false, Some(p)) => p,
            _ => catalog::circle(m).unwrap(),
        };
        let f = f % p.kernel().forms.len();
        let form = &p.kernel().forms[f];
        let scope = Scope { context: form.context, initial: true };
        let (sadr, ajuz) = sample(&p, f, &picks);
        // The slots' alternatives are drawn alone, so the form's rules may
        // refuse them together.
        prop_assume!(p.recognize(scope, &sadr, &ajuz).unwrap().is_some());
        let (s, a) = (spell(&sadr, &picks), spell(&ajuz, &picks[1..]));
        let profiles = [p];
        let all = records(&profiles, scope, &s, &a);
        prop_assert!(!all.is_empty(), "{} / {}", s, a);
        for r in &all {
            prop_assert_eq!(r.verify(&profiles[0]), Ok(()));
            let record = Record::Composed(r.clone());
            let text = record.encode();
            prop_assert_eq!(decode(&text), Ok(vec![record.clone()]));
            for (h, steps) in [(&r.sadr, &r.meter.sadr_steps), (&r.ajuz, &r.meter.ajuz_steps)] {
                let reading = h.reading(r.revision);
                let mut end = 0;
                for step in steps {
                    let c = cover(&h.text, &reading, step.start..step.end).unwrap();
                    prop_assert!(c.start < c.end && c.first <= c.last);
                    // Each foot ends later than the foot before.
                    prop_assert!(c.end > end);
                    end = c.end;
                }
                if !steps.is_empty() {
                    prop_assert_eq!(end, h.text.len());
                }
            }
            // One changed byte: refused, or a different record whose
            // encoding is exactly the changed bytes.
            let mut bytes = text.into_bytes();
            let at = byte % bytes.len();
            prop_assume!(bytes[at] != value);
            bytes[at] = value;
            if let Ok(records) = composed::decode(&bytes) {
                prop_assert_eq!(composed::encode(&records).into_bytes(), bytes);
                prop_assert_ne!(records, vec![record]);
            }
        }
    }

    /// A foot covers every letter one of whose beats lies in its span, and
    /// no other letter that gives a beat: so the cover of a span is the
    /// union of the covers of its beats, and a letter is covered by exactly
    /// the feet its beats fall in.
    #[test]
    fn a_foot_covers_the_letters_of_its_beats(
        words in prop::collection::vec(0..WORDS.len(), 1..8),
        choices in prop::collection::vec(0u8..3, 0..4),
        cuts in prop::collection::vec(any::<usize>(), 0..6),
    ) {
        let text = words.iter().map(|&w| WORDS[w]).collect::<Vec<_>>().join(" ");
        // A choice vector that does not fit the text's sites gives the
        // default reading instead.
        let reading = watad_kitaba::convert(&text, &choices)
            .or_else(|_| watad_kitaba::convert(&text, &[]))
            .unwrap();
        let n = reading.beats().len();
        prop_assume!(n > 0);
        // The letters that give a beat, as (span, beat indices).
        let mut letters: Vec<(Range<usize>, Vec<usize>)> = Vec::new();
        for (i, s) in reading.steps.iter().filter(|s| s.beat.is_some()).enumerate() {
            match letters.last_mut() {
                Some((span, beats)) if *span == (s.start..s.end) => beats.push(i),
                _ => letters.push((s.start..s.end, vec![i])),
            }
        }
        // Random feet: a partition of the beats.
        let mut bounds: Vec<usize> = cuts.iter().map(|c| c % n).filter(|&c| c > 0).collect();
        bounds.extend([0, n]);
        bounds.sort_unstable();
        bounds.dedup();
        let feet: Vec<Range<usize>> = bounds.windows(2).map(|w| w[0]..w[1]).collect();
        let covers: Vec<Cover> = feet
            .iter()
            .map(|f| cover(&text, &reading, f.clone()).unwrap())
            .collect();
        for (foot, c) in feet.iter().zip(&covers) {
            let beats: Vec<Cover> = foot
                .clone()
                .map(|i| cover(&text, &reading, i..i + 1).unwrap())
                .collect();
            prop_assert_eq!(
                *c,
                Cover {
                    start: beats.iter().map(|b| b.start).min().unwrap(),
                    end: beats.iter().map(|b| b.end).max().unwrap(),
                    first: beats.iter().map(|b| b.first).min().unwrap(),
                    last: beats.iter().map(|b| b.last).max().unwrap(),
                },
                "{} {:?}", text, foot
            );
        }
        for (span, beats) in &letters {
            let mine: Vec<usize> = (0..feet.len())
                .filter(|&f| beats.iter().any(|b| feet[f].contains(b)))
                .collect();
            let shown: Vec<usize> = (0..feet.len())
                .filter(|&f| covers[f].start <= span.start && span.end <= covers[f].end)
                .collect();
            prop_assert_eq!(&shown, &mine, "{} {:?} {:?}", text, span, feet);
            if beats.len() == 1 {
                prop_assert_eq!(mine.len(), 1);
            }
        }
    }

    /// Decoding is total, and what it accepts is canonical.
    #[test]
    fn decoding_arbitrary_bytes_never_panics(
        bytes in prop::collection::vec(any::<u8>(), 0..256),
        prefix in 0usize..1000,
    ) {
        let good = tawil_record().encode();
        let prefix = prefix % good.len();
        for input in [bytes.clone(), [&good.as_bytes()[..prefix], &bytes].concat()] {
            if let Ok(records) = composed::decode(&input) {
                prop_assert!(!records.is_empty());
                prop_assert_eq!(composed::encode(&records).into_bytes(), input.clone());
            }
        }
    }
}

#[test]
fn a_meter_record_alone_still_reads() {
    let r = tawil_record();
    let text = r.meter.encode();
    let records = decode(&text).unwrap();
    assert_eq!(records, [Record::Meter(r.meter.clone())]);
    assert_eq!(portable::decode(text.as_bytes()), Ok(vec![r.meter.clone()]));
    let e = decode_error("watad-certificat 1\n");
    assert_eq!(
        e,
        DecodeError::Malformed {
            line: 1,
            expected: "`watad-certificate 1` or `watad-text-certificate 1`"
        }
    );
}
