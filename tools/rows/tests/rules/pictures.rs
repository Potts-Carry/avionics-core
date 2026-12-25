// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::path::PathBuf;

use rows::Finding;
use rows::pictures::Fault;

use crate::fixture::{Fixture, PNG, TESTS, row};

const AFTER: &str = "2999-01-01T00:00:00Z";

fn faulted(fixture: &Fixture, expected: Fault) {
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [
            Finding::BadPicture { fault, .. },
            Finding::NoEvidence { row: r },
        ] if *fault == expected && *r == row(2)),
        "{findings:?}"
    );
}

#[test]
fn a_missing_picture_fails() {
    let fixture = Fixture::new("picture_missing");
    std::fs::remove_file(fixture.dir.join("pictures/b.png")).unwrap();
    faulted(&fixture, Fault::Missing);
}

#[test]
fn an_empty_picture_fails() {
    let fixture = Fixture::new("picture_empty");
    fixture.write("pictures/b.png", b"");
    faulted(&fixture, Fault::Empty);
}

#[test]
fn a_file_without_the_png_signature_fails() {
    for (name, content) in [
        ("picture_text", &b"not a picture"[..]),
        ("picture_cut", &PNG[..4]),
    ] {
        let fixture = Fixture::new(name);
        fixture.write("pictures/b.png", content);
        faulted(&fixture, Fault::NotPng);
    }
}

#[test]
fn a_picture_without_its_end_fails() {
    for (name, content) in [
        ("picture_head", &PNG[..8]),
        ("picture_half", &PNG[..PNG.len() - 1]),
    ] {
        let fixture = Fixture::new(name);
        fixture.write("pictures/b.png", content);
        faulted(&fixture, Fault::Cut);
    }
}

#[test]
fn a_picture_older_than_the_run_fails() {
    let fixture = Fixture::new("picture_stale");
    fixture.report(AFTER, &[("tests::a", ""), ("tests::b", "")]);
    faulted(&fixture, Fault::Stale);
}

#[test]
fn a_picture_needs_a_folder() {
    let fixture = Fixture::new("picture_folder");
    let mut args = fixture.args();
    args.pictures = None::<PathBuf>;
    let findings = rows::job::run_blocking(&args).unwrap().outcome.findings;
    assert!(
        matches!(
            findings.as_slice(),
            [Finding::NoPictureDir { .. }, Finding::NoEvidence { .. }]
        ),
        "{findings:?}"
    );
}

#[test]
fn a_high_row_is_not_closed_by_a_picture_alone() {
    let fixture = Fixture::new("high_picture");
    let tests = TESTS.replace("/// [2: CNS-001]", "/// Picture b.png [2: CNS-001]");
    fixture.write("src/src/lib.rs", tests);
    let report = fixture.run().unwrap();
    assert_eq!(
        report.outcome.findings,
        [Finding::OnlyPictures { row: row(1) }]
    );
    let first = report.outcome.lines.first().unwrap();
    assert_eq!(first, "2: CNS-001\tsourced\thigh\topen\t\t");
}

#[test]
fn a_high_row_with_a_picture_and_a_test_is_closed_and_lists_both() {
    let fixture = Fixture::new("high_both");
    let tests = TESTS.replace("2: CNS-002]", "2: CNS-001, 002]");
    fixture.write("src/src/lib.rs", tests);
    let report = fixture.run().unwrap();
    assert_eq!(report.outcome.findings, []);
    let high = report
        .outcome
        .lines
        .iter()
        .filter(|l| l.contains("CNS-001"));
    assert_eq!(high.count(), 2);
}
