//! Runs every row of `spec/orthography/kitaba-v1.md` against the code: the
//! rule ids and names, each vector's beats, rules and sites, and each error.

use watad_kitaba::{Rule, convert};

const SPEC: &str = include_str!("../../../spec/orthography/kitaba-v1.md");

/// The cells of the table rows whose first cell starts with `prefix`.
fn rows(prefix: &str) -> Vec<Vec<&'static str>> {
    SPEC.lines()
        .filter(|line| line.starts_with(&format!("| {prefix}")))
        .map(|line| {
            let cells: Vec<_> = line.split('|').map(str::trim).collect();
            cells[1..cells.len() - 1].to_vec()
        })
        .filter(|cells| cells[0][prefix.len()..].chars().all(|c| c.is_ascii_digit()))
        .collect()
}

fn choices(cell: &str) -> Vec<u8> {
    cell.split(',').filter_map(|c| c.parse().ok()).collect()
}

#[test]
fn the_rule_table_names_every_rule() {
    let table: Vec<_> = rows("K")
        .iter()
        .map(|row| (row[0].to_string(), row[1].to_string()))
        .collect();
    let code: Vec<_> = Rule::ALL
        .iter()
        .map(|rule| (rule.id().to_string(), format!("{rule:?}")))
        .collect();
    assert_eq!(table, code);
}

#[test]
fn every_vector_reads_as_the_table_says() {
    let vectors = rows("V");
    assert_eq!(vectors.len(), 57);
    for row in vectors {
        let reading =
            convert(row[1], &choices(row[2])).unwrap_or_else(|e| panic!("{row:?}: {e:?}"));
        let beats: String = reading.beats().iter().map(|b| b.symbol()).collect();
        assert_eq!(format!("`{beats}`"), row[3], "{row:?}");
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
    assert_eq!(errors.len(), 36);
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
