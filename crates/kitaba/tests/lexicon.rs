//! Runs the tables of `spec/orthography/lexicon-v1.md` against the code: the
//! entries with their examples, readings and classes, each entry behind each
//! clitic, the vectors, and the near misses.

use watad_kitaba::{Fault, LEXICON, REVISION, Reading, Rule, check, convert};

const SPEC: &str = include_str!("../../../spec/orthography/lexicon-v1.md");

/// The cells of the table rows whose id is `prefix` and a number. The ids
/// must count up from 1, so a row cannot be lost or written twice.
fn rows(prefix: &str) -> Vec<Vec<&'static str>> {
    let rows: Vec<Vec<_>> = SPEC
        .lines()
        .filter(|line| line.starts_with(&format!("| {prefix}")))
        .map(|line| {
            let cells: Vec<_> = line.split('|').map(str::trim).collect();
            cells[1..cells.len() - 1].to_vec()
        })
        .filter(|cells| cells[0][prefix.len()..].chars().all(|c| c.is_ascii_digit()))
        .collect();
    for (n, row) in rows.iter().enumerate() {
        assert_eq!(row[0][prefix.len()..].parse(), Ok(n + 1), "{row:?}");
    }
    rows
}

fn read(text: &str) -> Reading {
    let reading = convert(text, &[]).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    assert!(check(text, &reading), "{text}");
    reading
}

fn beats(reading: &Reading) -> String {
    let symbols: String = reading.beats().iter().map(|b| b.symbol()).collect();
    format!("`{symbols}`")
}

/// The lexical steps of a reading: entry id, beat, and start in bytes.
fn lexical(reading: &Reading) -> Vec<(&'static str, bool, usize)> {
    reading
        .steps
        .iter()
        .filter(|s| matches!(s.rule, Rule::Lexical(_)))
        .map(|s| (s.rule.id(), s.beat.is_some(), s.start))
        .collect()
}

#[test]
fn every_entry_reads_its_example_as_its_spelled_out_reading() {
    let table = rows("L");
    assert_eq!(table.len(), LEXICON.len());
    for (row, entry) in table.iter().zip(&LEXICON) {
        assert_eq!(row[0], entry.id);
        assert_eq!(row[1], format!("`{}`", entry.written), "{row:?}");
        let example = read(row[2]);
        assert_eq!(beats(&example), row[4], "{row:?}");
        // The spelled-out reading has the same beats under kitaba-v1 alone.
        let spelled = read(row[3]);
        assert_eq!(beats(&spelled), row[4], "{row:?}");
        assert!(lexical(&spelled).is_empty(), "{row:?}");
        // Every lexical step names this entry; the class says which kinds
        // there are.
        let steps = lexical(&example);
        assert!(steps.iter().all(|(id, ..)| *id == entry.id), "{row:?}");
        let silent = steps.iter().any(|(_, beat, _)| !beat);
        let added = steps.iter().any(|(_, beat, _)| *beat);
        let class = match (silent, added) {
            (true, true) => "Silent Added",
            (true, false) => "Silent",
            (false, true) => "Added",
            (false, false) => panic!("{row:?}: no lexical step"),
        };
        assert_eq!(class, row[5], "{row:?}");
        // One step for each marker, and no letter is added at a word's end.
        let markers = entry.written.matches(['-', '+']).count();
        assert_eq!(steps.len(), markers, "{row:?}");
        let end = entry.written.trim_end_matches(['*', '-']);
        assert!(!end.ends_with('+'), "{row:?}");
        let source = row[6];
        assert!(source.starts_with('[') || source == "pending", "{row:?}");
    }
}

#[test]
fn every_entry_is_read_behind_every_clitic() {
    for row in rows("L") {
        let example = row[2];
        let alone = read(example);
        for clitic in ["أَ", "وَ", "فَ", "بِ", "كَ", "لِ"] {
            // Behind لِ an entry that opens with the article loses its ا.
            let word = match example.strip_prefix('ا') {
                Some(rest) if clitic == "لِ" => rest,
                _ => example,
            };
            let text = format!("{clitic}{word}");
            let behind = read(&text);
            // The clitic adds a `/`, or takes the place of همزة الوصل.
            let expected = if example.starts_with('ا') {
                beats(&alone)
            } else {
                format!("`/{}", &beats(&alone)[1..])
            };
            assert_eq!(beats(&behind), expected, "{text}");
            let shift = text.len() - example.len();
            let moved: Vec<_> = lexical(&alone)
                .into_iter()
                .map(|(id, beat, start)| (id, beat, start + shift))
                .collect();
            assert_eq!(lexical(&behind), moved, "{text}");
        }
    }
}

#[test]
fn every_vector_reads_as_the_table_says() {
    let vectors = rows("X");
    assert_eq!(vectors.len(), 13);
    for row in vectors {
        let reading = read(row[1]);
        assert_eq!(beats(&reading), row[2], "{row:?}");
        let rules: Vec<_> = reading.steps.iter().map(|s| s.rule.id()).collect();
        assert_eq!(rules.join(" "), row[3], "{row:?}");
    }
}

#[test]
fn a_near_miss_matches_no_entry() {
    let misses = rows("N");
    assert_eq!(misses.len(), 12);
    for row in misses {
        match convert(row[1], &[]) {
            Ok(reading) => {
                assert_eq!(beats(&reading), row[2], "{row:?}");
                assert!(lexical(&reading).is_empty(), "{row:?}");
            }
            Err(error) => {
                assert_eq!((error.fault, row[2]), (Fault::Unsupported, "Unsupported"));
                assert_eq!((error.start, error.end), (0, row[1].len()), "{row:?}");
            }
        }
    }
}

#[test]
fn a_lexical_step_spans_its_letter_and_replays() {
    // عَمْرٌو: the و is the last letter, not read.
    let text = "عَمْرٌو";
    let reading = read(text);
    let last = reading.steps.last().unwrap();
    let waw = text.rfind('و').unwrap();
    assert_eq!((last.start, last.end, last.beat), (waw, text.len(), None));
    assert_eq!(last.rule, Rule::Lexical(&LEXICON[15]));
    // هَذَا: the ا that is not written spans the ه, after its own step.
    let text = "هَذَا";
    let reading = read(text);
    let ha = &reading.steps[..2];
    assert_eq!((ha[0].start, ha[0].end), (ha[1].start, ha[1].end));
    assert_eq!((ha[1].start, ha[1].end), (0, "هَ".len()));
    assert_eq!(ha[1].rule, Rule::Lexical(&LEXICON[0]));
    // A forged entry, beat or revision does not replay.
    let mut other = reading.clone();
    other.steps[1].rule = Rule::Lexical(&LEXICON[1]);
    assert!(!check(text, &other));
    let mut other = reading.clone();
    other.steps[1].beat = None;
    assert!(!check(text, &other));
    let mut old = reading.clone();
    assert_eq!(old.revision, REVISION);
    old.revision = 1;
    assert!(!check(text, &old));
}

#[test]
fn a_word_matches_only_after_clitic_letters_and_as_a_whole() {
    // A letter that is not a clitic in front, alone or before a clitic, and a
    // letter more at the end: none is the entry, and each is read as written.
    for text in ["تَهَذَا", "تَوَهَذَا", "هَذَاكَ"] {
        assert!(lexical(&read(text)).is_empty(), "{text}");
    }
    // Behind بِ the article keeps its ا. Without it the matcher finds no
    // entry (its unit test checks), and the rules refuse the unmarked ل.
    let error = convert("بِلرَّحْمَنِ", &[]).unwrap_err();
    let lam = "بِ".len();
    assert_eq!(
        (error.fault, error.start, error.end),
        (Fault::Unmarked, lam, lam + "ل".len())
    );
    // The written ا of هذا ends the word, and is shortened before همزة
    // الوصل as any long vowel is (K15).
    assert_eq!(beats(&read("هَذَا الْقَوْلُ")), "`/0/0/0/0`");
}
