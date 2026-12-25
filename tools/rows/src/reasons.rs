// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why a row is not `sourced`: each such row has one line `row<TAB>why`, and no other row has one.
use std::collections::BTreeSet;
use std::path::Path;

use crate::error::Error;
use crate::finding::{Finding, Place};
use crate::ids::row_id;
use crate::table::{Basis, Row, Table};

/// The first line that is neither empty nor a comment.
const COLUMNS: &str = "row\twhy";

/// Joins the reasons in `text` with the rows of `deck`.
pub fn check(deck: &str, file: &Path, text: &str, table: &Table) -> Result<Vec<Finding>, Error> {
    let mut findings = Vec::new();
    let mut given = BTreeSet::new();
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'));
    let named = lines.next();
    if named.is_none_or(|(_, line)| line != COLUMNS) {
        let place = Place::at(file, named.map_or(0, |(at, _)| at));
        let what = "the columns are not `row` and `why`";
        return Err(Error::BadRow { place, what });
    }
    for (at, line) in lines {
        let place = Place::at(file, at);
        let read = line
            .split_once('\t')
            .filter(|(_, why)| !why.trim().is_empty() && !why.contains('\t'));
        let Some(row) = read.and_then(|(row, _)| row_id(deck, row)) else {
            let what = "not a row, a tab and a reason";
            return Err(Error::BadRow { place, what });
        };
        if given.contains(&row) {
            return Err(Error::DuplicateRow { place, row });
        }
        let open = |entry: &Row| entry.basis != Some(Basis::Sourced);
        if !table.get(&row).is_some_and(open) {
            let row = row.clone();
            findings.push(Finding::IdleReason { place, row });
        }
        given.insert(row);
    }
    for (row, entry) in table.iter().filter(|(row, _)| row.deck == deck) {
        if matches!(entry.basis, Some(Basis::Derived | Basis::Assumed)) && !given.contains(row) {
            let place = entry.place.clone();
            let row = row.clone();
            findings.push(Finding::NoReason { place, row });
        }
    }
    Ok(findings)
}
