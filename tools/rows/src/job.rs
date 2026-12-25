// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One whole check: read every input, apply the rules, write the table of proofs.
use std::path::Path;

use crate::args::Args;
use crate::check::{Input, Outcome, check_blocking};
use crate::error::Error;
use crate::{anchors, junit, reasons, sources, steps, table};

/// The outcome and how much was looked at.
#[derive(Debug)]
pub struct Report {
    /// Lines and findings.
    pub outcome: Outcome,
    /// Rows in the tables.
    pub rows: usize,
    /// Tag lines on tests.
    pub tags: usize,
}

fn read(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(Error::io(path))
}

/// Runs what the arguments describe.
pub fn run_blocking(args: &Args) -> Result<Report, Error> {
    let mut findings = Vec::new();
    let mut rows = table::Table::new();
    for (deck, path) in &args.tables {
        table::parse(deck, path, &read(path)?, &mut rows, &mut findings)?;
    }
    if let Some(path) = &args.anchors {
        findings.extend(anchors::check(path, &read(path)?, &rows));
    }
    for (deck, path) in &args.reasons {
        findings.extend(reasons::check(deck, path, &read(path)?, &rows)?);
    }
    let mut plan = steps::Steps::new();
    for (deck, path) in &args.steps {
        steps::parse(deck, path, &read(path)?, &mut plan)?;
    }
    let mut ran = junit::Run::new();
    for path in &args.junit {
        junit::parse(path, &read(path)?, &mut ran)?;
    }
    let mut tests = Vec::new();
    for dir in &args.src {
        sources::collect_blocking(dir, &mut tests, &mut findings)?;
    }
    let mut outcome = check_blocking(&Input {
        table: &rows,
        steps: &plan,
        done: &args.done,
        tests: &tests,
        run: &ran,
        pictures: args.pictures.as_deref(),
    })?;
    findings.append(&mut outcome.findings);
    outcome.findings = findings;
    if let Some(path) = &args.out {
        let text: String = outcome.lines.iter().flat_map(|l| [l, "\n"]).collect();
        std::fs::write(path, text).map_err(Error::io(path))?;
    }
    Ok(Report {
        outcome,
        rows: rows.len(),
        tags: tests.len(),
    })
}
