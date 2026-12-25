// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::process::Command;

use rows::{Error, Finding};

use crate::fixture::{Fixture, PLAN, TABLE, row};

#[test]
fn complete_inputs_pass_and_write_the_table_of_proofs() {
    let fixture = Fixture::new("complete");
    let report = fixture.run().unwrap();
    assert_eq!(report.outcome.findings, []);
    assert_eq!((report.rows, report.tags), (2, 2));
    let written = std::fs::read_to_string(fixture.dir.join("out.tsv")).unwrap();
    assert_eq!(
        written,
        "2: CNS-001\tsourced\thigh\ttest\t\tp tests::a\n\
         2: CNS-002\tderived\tmedium\tpicture b.png\t\tp tests::b\n"
    );
}

#[test]
fn a_finished_row_without_evidence_fails_and_an_unfinished_one_does_not() {
    let fixture = Fixture::new("no_evidence");
    fixture.write("src/src/lib.rs", "");
    assert_eq!(
        fixture.findings(),
        [
            Finding::NoEvidence { row: row(1) },
            Finding::NoEvidence { row: row(2) },
        ]
    );
    let mut args = fixture.args();
    args.done.clear();
    let report = rows::job::run_blocking(&args).unwrap();
    assert_eq!(report.outcome.findings, []);
    assert!(
        report
            .outcome
            .lines
            .iter()
            .all(|l| l.ends_with("\topen\t\t"))
    );
}

#[test]
fn any_failed_test_fails_and_proves_nothing() {
    let fixture = Fixture::new("failed");
    let failure = "<failure/>";
    fixture.report(
        "2000-01-01T00:00:00Z",
        &[
            ("tests::a", failure),
            ("tests::b", ""),
            ("untagged", failure),
        ],
    );
    let findings = fixture.findings();
    let failed = |name: &str| Finding::TestFailed { test: name.into() };
    assert_eq!(
        findings,
        [
            failed("p tests::a"),
            failed("p untagged"),
            Finding::NoEvidence { row: row(1) },
        ]
    );
}

#[test]
fn a_row_must_be_in_a_step() {
    let fixture = Fixture::new("no_step");
    fixture.write("plan.md", "## `s1`: 1 rows\nstd: CNS 001 (1)\n");
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [Finding::NoStep { row: r, place }]
            if *r == row(2) && place.line == 4),
        "{findings:?}"
    );
}

#[test]
fn a_row_must_be_in_only_one_step() {
    for (name, plan) in [
        (
            "two_steps",
            format!("{PLAN}## `s2`: 1 rows\nstd: CNS 002 (1)\n"),
        ),
        (
            "twice_in_one",
            "## `s1`: 3 rows\nstd: CNS 001-002 (2); CNS 002 (1)\n".into(),
        ),
    ] {
        let fixture = Fixture::new(name);
        fixture.write("plan.md", plan);
        let findings = fixture.findings();
        assert!(
            matches!(findings.as_slice(), [Finding::ManySteps { row: r, listed }]
                if *r == row(2) && listed.len() == 2),
            "{findings:?}"
        );
    }
}

#[test]
fn a_step_may_not_list_a_row_the_table_lacks() {
    let fixture = Fixture::new("unknown_step_row");
    fixture.write("plan.md", "## `s1`: 3 rows\nstd: CNS 001-003 (3)\n");
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [Finding::UnknownStepRow { row: r, .. }] if *r == row(3)),
        "{findings:?}"
    );
}

#[test]
fn basis_and_level_must_be_known_words() {
    let fixture = Fixture::new("bad_values");
    let table = TABLE.replace("sourced", "guess").replace("medium", "mid");
    fixture.write("table.md", table);
    let findings = fixture.findings();
    let columns: Vec<_> = findings
        .iter()
        .filter_map(|f| match f {
            Finding::BadValue { column, value, .. } => Some((*column, value.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(columns, [("basis", "guess"), ("level", "mid")]);
}

#[test]
fn a_table_without_the_columns_stops_the_check() {
    let fixture = Fixture::new("no_columns");
    fixture.write(
        "table.md",
        "| id | requirement |\n|---|---|\n| CNS-001 | a |\n",
    );
    let error = fixture.run().unwrap_err();
    assert!(matches!(
        error,
        Error::MissingColumn {
            column: "basis",
            ..
        }
    ));
    assert!(
        error
            .to_string()
            .ends_with("table.md:1: table has no `basis` column")
    );
}

#[test]
fn an_unknown_finished_step_and_an_unreadable_file_stop_the_check() {
    let fixture = Fixture::new("unreadable");
    let mut args = fixture.args();
    args.done = vec!["s9".into()];
    let error = rows::job::run_blocking(&args).unwrap_err();
    assert!(matches!(error, Error::UnknownStep(step) if step == "s9"));
    args.src = vec![fixture.dir.join("absent")];
    let error = rows::job::run_blocking(&args).unwrap_err();
    assert!(matches!(error, Error::Io { ref path, .. } if path.ends_with("absent")));
}

#[test]
fn the_program_exits_by_outcome_and_says_what_is_wrong() {
    let fixture = Fixture::new("program");
    let run = |extra: &[&str]| {
        let dir = |file: &str| fixture.dir.join(file).display().to_string();
        let out = Command::new(env!("CARGO_BIN_EXE_rows"))
            .args(["--table", &format!("2={}", dir("table.md"))])
            .args(["--steps", &format!("2={}", dir("plan.md"))])
            .args(["--junit", &dir("junit.xml"), "--src", &dir("src")])
            .args(["--done", "s1"])
            .args(extra)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8(out.stderr).unwrap())
    };
    let pictures = fixture.dir.join("pictures").display().to_string();
    let (code, said) = run(&["--pictures", &pictures]);
    assert_eq!(
        (code, said.as_str()),
        (
            Some(0),
            "hint: [2: CNS-001] is level high; no test names: normal, limit, invalid, failure\n\
             2 rows, 2 tags on tests, 0 wrong\n"
        )
    );
    let (code, said) = run(&[]);
    assert_eq!(code, Some(1));
    assert!(said.contains("a picture needs --pictures DIR"), "{said}");
    let (code, said) = run(&["--junit"]);
    assert_eq!(code, Some(2));
    assert!(
        said.starts_with("rows: --junit needs FILE after it\nusage: "),
        "{said}"
    );
    fixture.write("plan.md", PLAN.replace("2 rows", "3 rows"));
    let (code, said) = run(&[]);
    assert_eq!(code, Some(2));
    assert!(said.contains("plan.md:"), "{said}");
}
