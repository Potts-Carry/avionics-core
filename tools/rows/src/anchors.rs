// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether every row says where an original has it, at a place that exists there.
use std::collections::BTreeSet;
use std::path::Path;

use crate::finding::{Finding, Place};
use crate::table::Table;

/// Compares column `source` with the list in `text`, one `document#anchor` on a line. The list has
/// what the rows cite and nothing else, so that a place no longer cited does not look like one.
pub fn check(file: &Path, text: &str, table: &Table) -> Vec<Finding> {
    let lines = text.lines().map(str::trim).enumerate();
    let mut idle: BTreeSet<&str> = text.lines().map(str::trim).collect();
    let known = idle.clone();
    let mut findings = Vec::new();
    for (row, entry) in table {
        let (place, row) = (&entry.place, row);
        if entry.source.is_empty() {
            findings.push(Finding::NoSource {
                place: place.clone(),
                row: row.clone(),
            });
            continue;
        }
        for cited in entry.source.split(',').map(str::trim) {
            idle.remove(cited);
            if cited.is_empty() || !known.contains(cited) {
                findings.push(Finding::UnknownAnchor {
                    place: place.clone(),
                    row: row.clone(),
                    cited: cited.into(),
                });
            }
        }
    }
    findings.extend(
        lines
            .filter(|(_, anchor)| !anchor.is_empty() && idle.contains(anchor))
            .map(|(at, anchor)| Finding::IdleAnchor {
                place: Place::at(file, at),
                anchor: anchor.into(),
            }),
    );
    findings
}
