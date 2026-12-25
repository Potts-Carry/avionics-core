// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! `rows`: exits 0 when every rule holds, 1 on findings, 2 when an input cannot be judged.
use std::io::Write;
use std::process::ExitCode;

fn main() -> std::io::Result<ExitCode> {
    let mut stderr = std::io::stderr().lock();
    let report =
        rows::args::parse(std::env::args().skip(1)).and_then(|args| rows::job::run_blocking(&args));
    let report = match report {
        Ok(report) => report,
        Err(error) => {
            writeln!(stderr, "rows: {error}")?;
            return Ok(ExitCode::from(2));
        }
    };
    for hint in &report.outcome.hints {
        writeln!(stderr, "{hint}")?;
    }
    let findings = &report.outcome.findings;
    for finding in findings {
        writeln!(stderr, "{finding}")?;
    }
    writeln!(
        stderr,
        "{} rows, {} tags on tests, {} wrong",
        report.rows,
        report.tags,
        findings.len()
    )?;
    Ok(if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
