//! `watad scan-text`: each result kind, its exit status, and bad input.

use std::process::{Command, Output};

const SADR: &str = "قِفَا نَبْكِ مِنْ ذِكْرَى حَبِيبٍ وَمَنْزِلِ";
const AJUZ: &str = "بِسِقْطِ اللِّوَى بَيْنَ الدَّخُولِ فَحَوْمَلِ";
const RAJAZ: [&str; 2] = ["فِي أَبْحُرِ الْأَرْجَازِ بَحْرٌ يَسْهُلُ", "مُسْتَفْعِلُنْ مُسْتَفْعِلُنْ مُسْتَفْعِلُ"];

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_watad"))
        .args(args)
        .output()
        .unwrap()
}

/// What the binary printed, for a failure message.
fn shown(out: &Output) -> String {
    format!(
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

#[test]
fn the_help_names_scan_text() {
    let out = run(&["--help"]);
    let text = stdout(&out);
    assert!(
        text.contains("watad scan-text SADR AJUZ [--meter METER]"),
        "{}",
        shown(&out)
    );
    assert!(text.contains("scan-text reads fully vocalized Arabic"));
}

#[test]
fn a_certified_verse_lists_every_reading_and_exits_zero() {
    let out = run(&["scan-text", SADR, AJUZ]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    let expected = "\
certified الطويل
reading 1 of 4 · الطويل
  صدر //0/0//0/0/0//0/0//0//0 · C2 «لِ» 0
  عجز //0/0//0/0/0//0///0//0 · C2 «لِ» 0
  الطويل · profile 2000:1 · branch 1 · class 1
    صدر: فعولن · سالم · 0..5 · words 1-2 · «قِفَا نَبْ»
    صدر: مفاعيلن · سالم · 5..12 · words 2-4 · «كِ مِنْ ذِكْرَى»
    صدر: فعولن · سالم · 12..17 · word 5 · «حَبِيبٍ»
    صدر: مفاعيلن · القَبْض · 17..23 · word 6 · «وَمَنْزِلِ»
    عجز: فعولن · سالم · 0..5 · words 1-2 · «بِسِقْطِ اللِّ»
    عجز: مفاعيلن · سالم · 5..12 · words 2-4 · «لِّوَى بَيْنَ الدَّ»
    عجز: فعولن · القَبْض · 12..16 · word 4 · «دَّخُولِ»
    عجز: مفاعيلن · القَبْض · 16..22 · word 5 · «فَحَوْمَلِ»
reading 2 of 4 · no meter
  صدر //0/0//0/0/0//0/0//0//0 · C2 «لِ» 0
  عجز //0/0//0/0/0//0///0// · C2 «لِ» 1
reading 3 of 4 · no meter
  صدر //0/0//0/0/0//0/0//0// · C2 «لِ» 1
  عجز //0/0//0/0/0//0///0//0 · C2 «لِ» 0
reading 4 of 4 · no meter
  صدر //0/0//0/0/0//0/0//0// · C2 «لِ» 1
  عجز //0/0//0/0/0//0///0// · C2 «لِ» 1
";
    assert_eq!(stdout(&out), expected);
    assert!(out.stderr.is_empty(), "{}", shown(&out));
}

#[test]
fn a_stray_tatweel_is_no_word() {
    let stray = SADR.replacen(' ', " ـ ", 1);
    let out = run(&["scan-text", &stray, AJUZ]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    let text = stdout(&out);
    for line in [
        "    صدر: فعولن · سالم · 0..5 · words 1-2 · «قِفَا ـ نَبْ»\n",
        "    صدر: مفاعيلن · سالم · 5..12 · words 2-4 · «كِ مِنْ ذِكْرَى»\n",
        "    صدر: فعولن · سالم · 12..17 · word 5 · «حَبِيبٍ»\n",
    ] {
        assert!(text.contains(line), "{line}{text}");
    }
}

#[test]
fn an_ambiguous_verse_names_its_meters_and_exits_zero() {
    let out = run(&["scan-text", RAJAZ[0], RAJAZ[1]]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    let text = stdout(&out);
    assert!(text.starts_with("ambiguous الكامل الرجز\n"), "{text}");
    assert!(text.contains("reading 1 of 4 · الكامل الرجز\n"), "{text}");
    // --meter selects the profiles, as for `scan`.
    let out = run(&["scan-text", RAJAZ[0], RAJAZ[1], "--meter", "الرجز"]);
    assert_eq!(out.status.code(), Some(0), "{}", shown(&out));
    assert!(
        stdout(&out).starts_with("certified الرجز\n"),
        "{}",
        shown(&out)
    );
}

#[test]
fn a_verse_no_reading_fits_exits_one() {
    let out = run(&["scan-text", "قَالَ", "قَالَ"]);
    assert_eq!(out.status.code(), Some(1), "{}", shown(&out));
    let text = stdout(&out);
    assert!(
        text.starts_with("none\nreading 1 of 4 · no meter\n"),
        "{text}"
    );
    assert!(text.contains("  عجز /0/ · C2 «لَ» 1\n"), "{text}");
    assert!(
        text.ends_with("No match in the selected profiles.\n"),
        "{text}"
    );
    // A hemistich with no site says so.
    let out = run(&["scan-text", "حَقٌّ", "قَالَ"]);
    assert!(
        stdout(&out).contains("  صدر /0/0 · no choice\n"),
        "{}",
        shown(&out)
    );
}

#[test]
fn too_many_readings_exits_three_and_scans_nothing() {
    let over = vec!["لَهُ"; 13].join(" ");
    let out = run(&["scan-text", &over, "قَالَ"]);
    assert_eq!(out.status.code(), Some(3), "{}", shown(&out));
    assert_eq!(
        stdout(&out),
        "too many readings: 14 choice sites, more than 12\n"
    );
    assert!(out.stderr.is_empty(), "{}", shown(&out));
}

#[test]
fn refused_text_and_bad_arguments_exit_two() {
    let out = run(&["scan-text", "قَالَ", "لَكُنْ"]);
    assert_eq!(out.status.code(), Some(2), "{}", shown(&out));
    assert!(out.stdout.is_empty(), "{}", shown(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(stderr, "عجز: Unsupported at bytes 0..12 «لَكُنْ»\n");
    let out = run(&["scan-text", "لَكُنْ", "قَالَ"]);
    assert!(String::from_utf8_lossy(&out.stderr).starts_with("صدر: "));
    for args in [
        &["scan-text", "قَالَ"][..],
        &["scan-text", "قَالَ", "قَالَ", "قَالَ"],
        &["scan-text", "قَالَ", "قَالَ", "--meter", "99"],
        &["scan-text", "قَالَ", "قَالَ", "--bad"],
    ] {
        assert_eq!(run(args).status.code(), Some(2), "{args:?}");
    }
}
