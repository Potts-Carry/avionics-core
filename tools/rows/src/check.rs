// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The rules that join rows, steps, tags and results.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::case::Case;
use crate::error::Error;
use crate::finding::{Finding, Place};
use crate::hint::Hint;
use crate::ids::RowId;
use crate::junit::{Ran, Run};
use crate::pictures::inspect_blocking;
use crate::sources::Tagged;
use crate::steps::Steps;
use crate::table::{Level, Table};

/// Everything the rules look at.
#[derive(Debug)]
pub struct Input<'a> {
    /// Requirement rows.
    pub table: &'a Table,
    /// Steps and their rows.
    pub steps: &'a Steps,
    /// Names of the finished steps.
    pub done: &'a [String],
    /// Tagged tests.
    pub tests: &'a [Tagged],
    /// Test results.
    pub run: &'a Run,
    /// Where tests leave pictures.
    pub pictures: Option<&'a Path>,
}

/// The generated table, and everything that has to fail the build.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Tab-separated: row, basis, level, how it is proven, case, test.
    pub lines: Vec<String>,
    /// What to look at although nothing is broken.
    pub hints: Vec<Hint>,
    /// Broken rules.
    pub findings: Vec<Finding>,
}

/// One passing way a row is shown.
struct Proof {
    picture: Option<String>,
    case: Option<Case>,
    test: String,
}

type Proofs<'a> = BTreeMap<&'a RowId, Vec<Proof>>;

/// Applies every rule.
pub fn check_blocking(input: &Input<'_>) -> Result<Outcome, Error> {
    let mut findings: Vec<Finding> = input
        .run
        .iter()
        .filter(|(_, ran)| !ran.passed)
        .map(|((binary, name), _)| Finding::TestFailed {
            test: format!("{binary} {name}"),
        })
        .collect();
    one_step_each(input, &mut findings);
    same_names(input.tests, &mut findings);
    let proofs = proofs(input, &mut findings)?;
    finished(input, &proofs, &mut findings)?;
    Ok(Outcome {
        lines: lines(input.table, &proofs),
        hints: hints(input, &proofs),
        findings,
    })
}

fn one_step_each(input: &Input<'_>, findings: &mut Vec<Finding>) {
    let mut listed: BTreeMap<&RowId, Vec<(String, Place)>> = BTreeMap::new();
    for (step, rows) in input.steps {
        for (row, place) in rows {
            listed
                .entry(row)
                .or_default()
                .push((step.clone(), place.clone()));
        }
    }
    for (row, entry) in input.table {
        if !listed.contains_key(row) {
            findings.push(Finding::NoStep {
                place: entry.place.clone(),
                row: row.clone(),
            });
        }
    }
    for (row, listed) in listed {
        if !input.table.contains_key(row) {
            findings.extend(listed.iter().map(|(step, place)| Finding::UnknownStepRow {
                place: place.clone(),
                step: step.clone(),
                row: row.clone(),
            }));
        }
        if listed.len() > 1 {
            let row = row.clone();
            findings.push(Finding::ManySteps { row, listed });
        }
    }
}

fn same_names(tests: &[Tagged], findings: &mut Vec<Finding>) {
    let mut seen: BTreeMap<(&str, &str), &Place> = BTreeMap::new();
    for test in tests {
        let first = seen
            .entry((&test.binary, &test.name))
            .or_insert(&test.place);
        if **first != test.place {
            findings.push(Finding::SameName {
                place: test.place.clone(),
                first: (*first).clone(),
                test: format!("{} {}", test.binary, test.name),
            });
        }
    }
}

/// What each row has that ran, passed and left what it promised.
fn proofs<'a>(input: &Input<'a>, findings: &mut Vec<Finding>) -> Result<Proofs<'a>, Error> {
    let mut proofs = Proofs::new();
    for test in input.tests {
        let shown = format!("{} {}", test.binary, test.name);
        for row in test.rows.iter().filter(|r| !input.table.contains_key(r)) {
            findings.push(Finding::NoSuchRow {
                place: test.place.clone(),
                row: row.clone(),
            });
        }
        let key = (test.binary.clone(), test.name.clone());
        let Some(ran) = input.run.get(&key) else {
            findings.push(Finding::DidNotRun {
                place: test.place.clone(),
                test: shown,
            });
            continue;
        };
        let sound = picture_is_sound(input.pictures, test, *ran, findings)?;
        if !(sound && ran.passed) {
            continue;
        }
        for row in &test.rows {
            if let Some((row, _)) = input.table.get_key_value(row) {
                let picture = test.picture.as_ref().map(|p| p.display().to_string());
                proofs.entry(row).or_default().push(Proof {
                    picture,
                    case: test.case,
                    test: shown.clone(),
                });
            }
        }
    }
    Ok(proofs)
}

fn picture_is_sound(
    folder: Option<&Path>,
    test: &Tagged,
    ran: Ran,
    findings: &mut Vec<Finding>,
) -> Result<bool, Error> {
    let Some(picture) = &test.picture else {
        return Ok(true);
    };
    let place = test.place.clone();
    let Some(folder) = folder else {
        findings.push(Finding::NoPictureDir { place });
        return Ok(false);
    };
    let picture = folder.join(picture);
    let fault = inspect_blocking(&picture, ran.started).map_err(Error::io(&picture))?;
    if let Some(fault) = fault {
        findings.push(Finding::BadPicture {
            place,
            picture,
            fault,
        });
    }
    Ok(fault.is_none())
}

/// Whether the proofs close a row; a high one needs a test that asserts, not only a picture.
fn closes(level: Option<Level>, proofs: &[Proof]) -> bool {
    proofs
        .iter()
        .any(|proof| proof.picture.is_none() || level != Some(Level::High))
}

fn finished(
    input: &Input<'_>,
    proofs: &Proofs<'_>,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let mut closed = BTreeSet::new();
    for step in input.done {
        let rows = input
            .steps
            .get(step)
            .ok_or_else(|| Error::UnknownStep(step.clone()))?;
        closed.extend(rows.iter().map(|(row, _)| row));
    }
    for row in closed {
        let Some(entry) = input.table.get(row) else {
            continue;
        };
        let row_proofs = proofs.get(row).map_or(&[][..], Vec::as_slice);
        if row_proofs.is_empty() {
            findings.push(Finding::NoEvidence { row: row.clone() });
        } else if !closes(entry.level, row_proofs) {
            findings.push(Finding::OnlyPictures { row: row.clone() });
        }
    }
    Ok(())
}

fn lines(table: &Table, proofs: &Proofs<'_>) -> Vec<String> {
    let mut lines = Vec::new();
    for (row, entry) in table {
        let basis = entry.basis.map(|b| b.to_string()).unwrap_or_default();
        let level = entry.level.map(|l| l.to_string()).unwrap_or_default();
        let head = format!("{row}\t{basis}\t{level}");
        let row_proofs = proofs.get(row).map_or(&[][..], Vec::as_slice);
        if !closes(entry.level, row_proofs) {
            lines.push(format!("{head}\topen\t\t"));
            continue;
        }
        for proof in row_proofs {
            let how = proof
                .picture
                .as_ref()
                .map_or("test".into(), |p| format!("picture {p}"));
            let case = proof.case.map(|c| c.to_string()).unwrap_or_default();
            lines.push(format!("{head}\t{how}\t{case}\t{}", proof.test));
        }
    }
    lines
}

fn hints(input: &Input<'_>, proofs: &Proofs<'_>) -> Vec<Hint> {
    let closed = |row: &RowId| {
        let level = input.table.get(row).and_then(|entry| entry.level);
        proofs.get(row).is_some_and(|proofs| closes(level, proofs))
    };
    let mut hints = Vec::new();
    for (step, rows) in input.steps {
        if input.done.contains(step) {
            hints.extend(
                rows.iter()
                    .filter_map(|(row, _)| unnamed(input, proofs, row)),
            );
            continue;
        }
        let proven = rows.iter().filter(|(row, _)| closed(row)).count();
        if proven > 0 {
            hints.push(Hint::StepOpen {
                step: step.clone(),
                proven,
                rows: rows.len(),
            });
        }
    }
    hints
}

fn unnamed(input: &Input<'_>, proofs: &Proofs<'_>, row: &RowId) -> Option<Hint> {
    let level = input.table.get(row)?.level;
    let proofs = proofs.get(row)?;
    let cases: Vec<Case> = Case::ALL
        .into_iter()
        .filter(|case| !proofs.iter().any(|proof| proof.case == Some(*case)))
        .collect();
    (level == Some(Level::High) && !cases.is_empty()).then(|| Hint::CasesNotNamed {
        row: row.clone(),
        cases,
    })
}
