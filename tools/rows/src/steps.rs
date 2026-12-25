// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The steps of the work and the rows each one closes.
use std::collections::BTreeMap;
use std::path::Path;

use crate::error::Error;
use crate::finding::Place;
use crate::ids::{RowId, span};

/// Every listing of a row under a step, repeats included.
pub type Steps = BTreeMap<String, Vec<(RowId, Place)>>;

/// Adds the lines `std: SYS 002, 006-009 (5); CNS 001 (1)` and `opt: …` found under headings like
/// `` ## `2.1`: 6 rows ``.
pub fn parse(deck: &str, file: &Path, text: &str, steps: &mut Steps) -> Result<(), Error> {
    let mut announced: BTreeMap<&str, (usize, Place)> = BTreeMap::new();
    let mut read: BTreeMap<&str, usize> = BTreeMap::new();
    let mut step = None;
    for (at, line) in text.lines().enumerate() {
        let place = Place::at(file, at);
        let bad = |what: String| Error::BadStep {
            place: place.clone(),
            what,
        };
        if let Some(heading) = line.strip_prefix("## ") {
            step = heading
                .strip_prefix('`')
                .and_then(|rest| Some(rest.split_once('`')?.0));
            if let Some(name) = step {
                let total =
                    total(heading).ok_or_else(|| bad(format!("step {name}: no row count")))?;
                if announced.insert(name, (total, place.clone())).is_some() {
                    return Err(bad(format!("step {name}: headed twice")));
                }
            }
        }
        let list = line
            .split_once(": ")
            .filter(|(key, _)| matches!(*key, "std" | "opt"));
        let (Some(step), Some((_, list))) = (step, list) else {
            continue;
        };
        for part in list.split("; ") {
            let rows = listed(deck, part)
                .ok_or_else(|| bad(format!("step {step}: cannot read or count `{part}`")))?;
            *read.entry(step).or_default() += rows.len();
            let rows = rows.into_iter().map(|row| (row, place.clone()));
            steps.entry(step.into()).or_default().extend(rows);
        }
    }
    for (step, (total, place)) in announced {
        let found = read.get(step).copied().unwrap_or(0);
        if found != total {
            let what = format!("step {step}: heading says {total} rows, lines hold {found}");
            return Err(Error::BadStep { place, what });
        }
        steps.entry(step.into()).or_default();
    }
    Ok(())
}

/// The `221` of `…: 221 rows`.
fn total(heading: &str) -> Option<usize> {
    let (_, rest) = heading.split_once("`: ")?;
    rest.strip_suffix(" rows")?.parse().ok()
}

/// `SYS 002, 006-009 (5)`.
fn listed(deck: &str, part: &str) -> Option<Vec<RowId>> {
    let (group, rest) = part.trim().split_once(' ')?;
    let (numbers, count) = rest.split_once(" (")?;
    let rows: Option<Vec<_>> = numbers.split(", ").map(|n| span(deck, group, n)).collect();
    let rows = rows?.concat();
    (rows.len() == count.strip_suffix(')')?.parse::<usize>().ok()?).then_some(rows)
}

#[cfg(test)]
mod tests;
