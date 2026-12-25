// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the test run reported: nextest's JUnit file, by binary id and test name.
use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

use crate::clock::rfc3339;
use crate::error::Error;

/// One test across every report that has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ran {
    /// Passed wherever it ran.
    pub passed: bool,
    /// Start of the earliest run that had it.
    pub started: SystemTime,
}

/// Keyed by binary id and test name. Ignored and compiled-out tests are not in the report.
pub type Run = BTreeMap<(String, String), Ran>;

/// Merges one report; nextest escapes `<` inside captured output, so every `<` opens an element.
pub fn parse(path: &Path, text: &str, run: &mut Run) -> Result<(), Error> {
    let bad = |what| Error::BadReport {
        path: path.to_path_buf(),
        what,
    };
    if !text.contains("</testsuites>") {
        return Err(bad("not a whole JUnit report: no </testsuites>"));
    }
    let (mut suite, mut case, mut started) = (None, None, None);
    for element in text.split('<').skip(1) {
        let tag = element.split('>').next().unwrap_or_default();
        match tag.split(|c: char| c.is_whitespace() || c == '/').next() {
            Some("testsuites") => {
                started = attribute(tag, "timestamp").and_then(rfc3339);
            }
            Some("testsuite") => suite = attribute(tag, "name"),
            Some("testcase") => {
                let (Some(suite), Some(name)) = (suite, attribute(tag, "name")) else {
                    return Err(bad("a test case without suite or name"));
                };
                let started = started.ok_or_else(|| bad("no readable start timestamp"))?;
                let key = (suite.to_string(), name.to_string());
                let ran = run.entry(key.clone()).or_insert(Ran {
                    passed: true,
                    started,
                });
                ran.started = ran.started.min(started);
                case = Some(key);
            }
            Some("failure" | "error" | "skipped") => {
                if let Some(ran) = case.as_ref().and_then(|key| run.get_mut(key)) {
                    ran.passed = false;
                }
            }
            _ => {}
        }
    }
    match started {
        Some(_) => Ok(()),
        None => Err(bad("no readable start timestamp")),
    }
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = tag.split_once(&format!(" {name}=\""))?;
    Some(rest.split_once('"')?.0)
}

#[cfg(test)]
mod tests;
