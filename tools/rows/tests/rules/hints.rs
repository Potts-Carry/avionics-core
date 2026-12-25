// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use rows::case::Case;
use rows::hint::Hint;

use crate::fixture::{Fixture, TESTS, row};

const TWO: &str = "/// [2: CNS-001 invalid]\n#[test]\nfn a() {}\n\
                   /// [2: CNS-001 limit]\n/// Picture b.png [2: CNS-002]\n#[test]\nfn b() {}\n";

#[test]
fn a_finished_high_row_lists_the_cases_no_test_names_and_nothing_fails() {
    let fixture = Fixture::new("hint_cases");
    fixture.write("src/src/lib.rs", TWO);
    fixture.report("2000-01-01T00:00:00Z", &[("a", ""), ("b", "")]);
    let outcome = fixture.run().unwrap().outcome;
    assert_eq!(outcome.findings, []);
    assert_eq!(
        outcome.hints,
        [Hint::CasesNotNamed {
            row: row(1),
            cases: vec![Case::Normal, Case::Failure],
        }]
    );
    assert_eq!(
        outcome.lines.first().unwrap(),
        "2: CNS-001\tsourced\thigh\ttest\tinvalid\tp a"
    );
}

#[test]
fn a_step_with_proven_rows_that_is_not_finished_is_pointed_out() {
    let fixture = Fixture::new("hint_step");
    let mut args = fixture.args();
    args.done.clear();
    let outcome = rows::job::run_blocking(&args).unwrap().outcome;
    assert_eq!(outcome.findings, []);
    let open = |proven| Hint::StepOpen {
        step: "s1".into(),
        proven,
        rows: 2,
    };
    assert_eq!(outcome.hints, [open(2)]);

    // A picture alone does not close the high row, so it is not counted as proven either.
    let tests = TESTS.replace("/// [2: CNS-001]", "/// Picture b.png [2: CNS-001]");
    fixture.write("src/src/lib.rs", tests);
    let outcome = rows::job::run_blocking(&args).unwrap().outcome;
    assert_eq!(outcome.hints, [open(1)]);
}

#[test]
fn a_misspelt_case_makes_the_tag_unreadable() {
    for word in ["invalidd", "Invalid", "limit normal", "wrong"] {
        let fixture = Fixture::new("hint_word");
        let tests = TESTS.replace("CNS-001]", &format!("CNS-001 {word}]"));
        fixture.write("src/src/lib.rs", tests);
        let findings = fixture.findings();
        assert!(
            findings
                .iter()
                .any(|f| matches!(f, rows::Finding::UnreadableTag { .. })),
            "{word}: {findings:?}"
        );
    }
}
