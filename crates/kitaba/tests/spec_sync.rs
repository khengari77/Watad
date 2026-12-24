//! Runs the tables of `spec/orthography/kitaba-v1.md` against the code: the
//! rules with their beats, the choices, each vector's beats, rules and sites,
//! each error, and the refused words.

use std::collections::{BTreeMap, BTreeSet};

use watad_kitaba::{Choice, Error, Fault, ODD, Rule, SHORT, convert};

const SPEC: &str = include_str!("../../../spec/orthography/kitaba-v1.md");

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

fn choices(cell: &str) -> Vec<u8> {
    if cell == "-" {
        return vec![];
    }
    cell.split(',').map(|c| c.parse().unwrap()).collect()
}

fn symbols(reading: &watad_kitaba::Reading) -> String {
    reading.beats().iter().map(|b| b.symbol()).collect()
}

#[test]
fn the_rule_table_names_every_rule_and_its_beats() {
    // What each rule gave, over all the vectors.
    let mut given: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for row in rows("V") {
        for step in convert(row[1], &choices(row[2])).unwrap().steps {
            let beat = step
                .beat
                .map_or("none".to_string(), |b| format!("`{}`", b.symbol()));
            given.entry(step.rule.id()).or_default().insert(beat);
        }
    }
    let table = rows("K");
    assert_eq!(table.len(), Rule::ALL.len());
    for (row, rule) in table.iter().zip(Rule::ALL) {
        assert_eq!((row[0], row[1]), (rule.id(), format!("{rule:?}").as_str()));
        let beats: BTreeSet<_> = row[2].split(' ').map(str::to_string).collect();
        assert_eq!(given.get(row[0]), Some(&beats), "{row:?}");
    }
}

#[test]
fn the_choice_table_names_every_choice_and_the_vectors_take_both_options() {
    let table = rows("C");
    assert_eq!(table.len(), Choice::ALL.len());
    let mut taken = BTreeSet::new();
    for row in rows("V") {
        for site in convert(row[1], &choices(row[2])).unwrap().sites {
            taken.insert((site.choice.id(), site.taken));
        }
    }
    for (row, choice) in table.iter().zip(Choice::ALL) {
        assert_eq!(
            (row[0], row[1]),
            (choice.id(), format!("{choice:?}").as_str())
        );
        for option in [0, 1] {
            assert!(taken.contains(&(row[0], option)), "{row:?} {option}");
        }
    }
}

#[test]
fn every_vector_reads_as_the_table_says() {
    let vectors = rows("V");
    assert_eq!(vectors.len(), 80);
    for row in vectors {
        let reading =
            convert(row[1], &choices(row[2])).unwrap_or_else(|e| panic!("{row:?}: {e:?}"));
        assert_eq!(format!("`{}`", symbols(&reading)), row[3], "{row:?}");
        let rules: Vec<_> = reading.steps.iter().map(|s| &s.rule.id()[1..]).collect();
        assert_eq!(rules.join(" "), row[4], "{row:?}");
        let sites: Vec<_> = reading
            .sites
            .iter()
            .map(|s| format!("{:?}", s.choice))
            .collect();
        let sites = if sites.is_empty() {
            "-".to_string()
        } else {
            sites.join(" ")
        };
        assert_eq!(sites, row[5], "{row:?}");
    }
}

#[test]
fn every_error_is_the_fault_the_table_says_where_it_says() {
    let errors = rows("E");
    assert_eq!(errors.len(), 59);
    for row in errors {
        let error = convert(row[1], &[]).expect_err(row[0]);
        assert_eq!(format!("{:?}", error.fault), row[2], "{row:?}");
        let position = row[1][..error.start].chars().count();
        assert_eq!(position.to_string(), row[3], "{row:?}");
        assert!(
            error.start < error.end && row[1].is_char_boundary(error.end),
            "{row:?}"
        );
    }
}

#[test]
fn every_refused_word_is_refused_whole_alone_and_behind_a_clitic() {
    let table: Vec<_> = rows("W").iter().map(|row| (row[1], row[2])).collect();
    let code: Vec<_> = SHORT
        .iter()
        .map(|w| (*w, "Short"))
        .chain(ODD.iter().map(|w| (*w, "Odd")))
        .collect();
    assert_eq!(table, code);
    let whole = |text: &str| {
        Err(Error {
            fault: Fault::Unsupported,
            start: 0,
            end: text.len(),
        })
    };
    for (word, kind) in table {
        let mut texts = vec![word.to_string(), format!("و{word}"), format!("فب{word}")];
        // Behind لِ an ال word loses its ا: لِلرَّحْمَنِ.
        if let Some(article) = word.strip_prefix('ا') {
            texts.extend([format!("ل{article}"), format!("ول{article}")]);
        }
        for text in texts {
            assert_eq!(convert(&text, &[]), whole(&text), "{text}");
        }
        // With a dagger alif on its first letter, a Short word is let through
        // to the rules, which then ask for its other marks.
        let mut marked = word.to_string();
        marked.insert(word.chars().next().unwrap().len_utf8(), '\u{670}');
        assert_eq!(
            convert(&marked, &[]) == whole(&marked),
            kind == "Odd",
            "{marked}"
        );
    }
    // Only the six clitic letters are taken off the front, and only a ل
    // takes the ا of the article with it.
    for text in ["تهذا", "لرحمن", "ولرحمن"] {
        assert_ne!(convert(text, &[]), whole(text), "{text}");
    }
    // The word is refused where it stands, not the hemistich.
    let second = "قَالَ اللَهُ";
    let start = second.find(' ').unwrap() + 1;
    let error = convert(second, &[]).unwrap_err();
    assert_eq!(
        (error.fault, error.start, error.end),
        (Fault::Unsupported, start, second.len())
    );
}
