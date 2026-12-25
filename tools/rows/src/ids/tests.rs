// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn shown(inside: &str) -> Vec<String> {
    let rows = cited(inside).unwrap_or_default();
    rows.iter().map(ToString::to_string).collect()
}

#[test]
fn a_deck_holds_until_a_semicolon_and_a_group_until_the_next() {
    assert_eq!(
        shown("2: SYS-044-045, 081; 3: XPR-007"),
        ["2: SYS-044", "2: SYS-045", "2: SYS-081", "3: XPR-007"]
    );
}

#[test]
fn malformed_citations_are_refused_whole() {
    for bad in [
        "2:CNS-998",
        "2: CNS-12",
        "2: CNS-005-004",
        "2: CNS-001 to nothing",
        "2: 001",
        "2: CNS-+01",
        "x: CNS-001",
    ] {
        assert_eq!(cited(bad), None, "{bad}");
    }
}

#[test]
fn an_id_cell_is_one_row_of_three_digits() {
    assert!(row_id("2", "CNS-122").is_some());
    for bad in ["CNS-1", "CNS-0001", "C-001", "CNS-001-002", "cns-001"] {
        assert_eq!(row_id("2", bad), None, "{bad}");
    }
}
