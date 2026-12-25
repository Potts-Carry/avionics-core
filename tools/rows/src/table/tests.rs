// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn read(text: &str) -> (Result<(), Error>, Table, Vec<Finding>) {
    let (mut table, mut findings) = (Table::new(), Vec::new());
    let result = parse("2", Path::new("r.md"), text, &mut table, &mut findings);
    (result, table, findings)
}

const HEAD: &str = "| id | requirement | basis | level |\n|---|---|---|---|\n";

#[test]
fn columns_are_taken_by_name_in_any_order() {
    let text = "| id | level | requirement | basis |\n|---|---|---|---|\n\
                | CNS-001 | high | a \\| b | derived |\n";
    let (result, table, findings) = read(text);
    assert!(
        result.is_ok() && findings.is_empty(),
        "{result:?} {findings:?}"
    );
    let row = table.values().next().unwrap();
    assert_eq!(
        (row.basis, row.level),
        (Some(Basis::Derived), Some(Level::High))
    );
}

#[test]
fn a_missing_basis_or_level_column_stops_at_the_header() {
    for (head, missing) in [("| id | level |", "basis"), ("| id | basis |", "level")] {
        let (result, ..) = read(&format!("{head}\n| CNS-001 | low |\n"));
        assert!(
            matches!(&result, Err(Error::MissingColumn { column, place })
                if *column == missing && place.line == 1),
            "{result:?}"
        );
    }
}

#[test]
fn a_word_outside_the_lists_is_reported_with_its_line() {
    let (result, _, findings) = read(&format!("{HEAD}| CNS-001 | x | guessed | |\n"));
    assert!(result.is_ok());
    let columns: Vec<_> = findings
        .iter()
        .map(|finding| match finding {
            Finding::BadValue {
                column,
                value,
                place,
                ..
            } => (*column, value.as_str(), place.line),
            _ => ("", "", 0),
        })
        .collect();
    assert_eq!(columns, [("basis", "guessed", 3), ("level", "", 3)]);
}

#[test]
fn a_row_says_something_and_which_gear_it_needs() {
    let head = "| id | requirement | gear | basis | level |\n|---|---|---|---|---|\n";
    let bad = |cells: &str| {
        let (result, _, findings) = read(&format!("{head}| CNS-001 | {cells} | sourced | low |\n"));
        assert!(result.is_ok(), "{result:?}");
        let column = |finding: &Finding| match finding {
            Finding::BadValue { column, .. } => Some(*column),
            _ => None,
        };
        findings.iter().map(column).collect::<Vec<_>>()
    };
    for cells in ["a | std", "a | opt: radar"] {
        assert_eq!(bad(cells), [], "{cells}");
    }
    for gear in ["", "maybe", "opt", "opt:", "optional"] {
        assert_eq!(bad(&format!("a | {gear}")), [Some("gear")], "{gear}");
    }
    assert_eq!(bad(" | std"), [Some("requirement")]);
}

#[test]
fn a_line_that_is_not_a_row_is_not_passed_over() {
    for line in ["| CNS-1 | x | sourced | low |", "| CNS-001 | x | sourced |"] {
        let (result, ..) = read(&format!("{HEAD}{line}\n"));
        assert!(matches!(result, Err(Error::BadRow { .. })), "{result:?}");
    }
    let (result, ..) = read("| CNS-001 | x |\n");
    assert!(matches!(result, Err(Error::BadRow { .. })), "{result:?}");
}

#[test]
fn an_id_twice_and_a_file_without_rows_are_errors() {
    let row = "| CNS-001 | x | sourced | low |\n";
    let (result, ..) = read(&format!("{HEAD}{row}{row}"));
    assert!(
        matches!(result, Err(Error::DuplicateRow { .. })),
        "{result:?}"
    );
    let (result, ..) = read("# nothing\n");
    assert!(matches!(result, Err(Error::NoRows { .. })), "{result:?}");
}
