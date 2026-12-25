// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use rows::{Error, Finding};

use crate::fixture::{Fixture, TABLE, row};

#[test]
fn a_row_that_is_not_sourced_says_why() {
    let fixture = Fixture::new("no_reason");
    fixture.write("reasons.tsv", "row\twhy\n");
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [Finding::NoReason { place, row: r }]
            if *r == row(2) && place.line == 4),
        "{findings:?}"
    );
}

#[test]
fn a_reason_does_not_outlive_its_row() {
    let fixture = Fixture::new("idle_reason");
    let reasons = "row\twhy\nCNS-001\ta\nCNS-002\tb\nCNS-009\tc\n";
    fixture.write("reasons.tsv", reasons);
    let idle = |findings: Vec<Finding>| -> Vec<_> {
        let of = |finding| match finding {
            Finding::IdleReason { row, .. } => Some(row.number),
            _ => None,
        };
        findings.into_iter().map(of).collect()
    };
    assert_eq!(idle(fixture.findings()), [Some(1), Some(9)]);
    fixture.write("table.md", TABLE.replace("derived", "sourced"));
    assert_eq!(idle(fixture.findings()), [Some(1), Some(2), Some(9)]);
}

#[test]
fn a_line_without_a_reason_or_twice_stops_the_check() {
    let fixture = Fixture::new("bad_reason");
    for line in [
        "CNS-002",
        "CNS-002\t ",
        "CNS\ta",
        "CNS-002\ta\tb",
        "row\twhy",
    ] {
        fixture.write("reasons.tsv", format!("row\twhy\n{line}\n"));
        let error = fixture.run().unwrap_err();
        assert!(matches!(error, Error::BadRow { .. }), "{line:?}: {error}");
    }
    fixture.write("reasons.tsv", "row\twhy\nCNS-002\ta\nCNS-002\tb\n");
    let error = fixture.run().unwrap_err();
    assert!(matches!(error, Error::DuplicateRow { .. }), "{error}");
}

#[test]
fn the_columns_are_named_before_the_first_reason() {
    let fixture = Fixture::new("reason_columns");
    for text in ["", "CNS-002\ta\n", "CNS-002\ta\nrow\twhy\n", "row\n"] {
        fixture.write("reasons.tsv", text);
        let error = fixture.run().unwrap_err();
        assert!(matches!(error, Error::BadRow { .. }), "{text:?}: {error}");
    }
    fixture.write("reasons.tsv", "# why\n\nrow\twhy\n\nCNS-002\ta\n");
    assert_eq!(fixture.findings(), []);
}
