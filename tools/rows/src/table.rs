// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The requirement tables: Markdown, columns taken by the names in their header.
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;
use std::path::Path;

use crate::error::Error;
use crate::finding::{Finding, Place};
use crate::ids::{RowId, row_id};

/// Where a row's content comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// Stated by a source.
    Sourced,
    /// Follows from sources.
    Derived,
    /// Chosen without a source.
    Assumed,
}

impl Basis {
    fn read(word: &str) -> Option<Self> {
        match word {
            "sourced" => Some(Self::Sourced),
            "derived" => Some(Self::Derived),
            "assumed" => Some(Self::Assumed),
            _ => None,
        }
    }
}

impl fmt::Display for Basis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Sourced => "sourced",
            Self::Derived => "derived",
            Self::Assumed => "assumed",
        })
    }
}

/// How much depends on a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// A picture alone does not prove it.
    High,
    /// Medium.
    Medium,
    /// Low.
    Low,
}

impl Level {
    fn read(word: &str) -> Option<Self> {
        match word {
            "high" => Some(Self::High),
            "medium" => Some(Self::Medium),
            "low" => Some(Self::Low),
            _ => None,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        })
    }
}

/// What the check needs of one row. A value is `None` after it was reported as bad.
#[derive(Debug, Clone)]
pub struct Row {
    /// Column `source`; empty in a table without one.
    pub source: String,
    /// Column `requirement`; empty in a table without one.
    pub text: String,
    /// Column `gear`; empty in a table without one.
    pub gear: String,
    /// Column `basis`.
    pub basis: Option<Basis>,
    /// Column `level`.
    pub level: Option<Level>,
    /// The table line.
    pub place: Place,
}

/// All rows of all decks.
pub type Table = BTreeMap<RowId, Row>;

/// Adds the rows of every table in `text` whose first column is `id`.
pub fn parse(
    deck: &str,
    file: &Path,
    text: &str,
    table: &mut Table,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let mut header: Option<Header> = None;
    let mut found = false;
    for (at, line) in text.lines().enumerate() {
        let Some(cells) = cells(line) else {
            header = None;
            continue;
        };
        let place = Place::at(file, at);
        let first = cells.first().copied().unwrap_or_default();
        if first == "id" {
            header = Some(Header::read(&cells, &place)?);
            continue;
        }
        let id = row_id(deck, first);
        let Some(header) = &header else {
            if id.is_some() {
                let what = "row outside a table headed `| id |`";
                return Err(Error::BadRow { place, what });
            }
            continue;
        };
        if first.starts_with('-') || first.starts_with(':') {
            continue;
        }
        let Some(id) = id else {
            let what = "first cell is not an id like `CNS-122`";
            return Err(Error::BadRow { place, what });
        };
        if cells.len() != header.width {
            let what = "row and header differ in the number of cells";
            return Err(Error::BadRow { place, what });
        }
        let row = header.row(&cells, &id, place.clone(), findings);
        match table.entry(id) {
            Entry::Vacant(slot) => slot.insert(row),
            Entry::Occupied(taken) => {
                let row = taken.key().clone();
                return Err(Error::DuplicateRow { place, row });
            }
        };
        found = true;
    }
    if !found {
        let path = file.to_path_buf();
        return Err(Error::NoRows { path });
    }
    Ok(())
}

/// The cells of a table line; `\|` stays inside its cell.
fn cells(line: &str) -> Option<Vec<&str>> {
    let inner = line.trim().strip_prefix('|')?;
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut escaped = false;
    let split = inner.split(move |c: char| {
        let cut = c == '|' && !escaped;
        escaped = c == '\\' && !escaped;
        cut
    });
    Some(split.map(str::trim).collect())
}

struct Header {
    width: usize,
    source: Option<usize>,
    text: Option<usize>,
    gear: Option<usize>,
    basis: usize,
    level: usize,
}

impl Header {
    fn read(cells: &[&str], place: &Place) -> Result<Self, Error> {
        let find = |column: &'static str| {
            let place = place.clone();
            cells
                .iter()
                .position(|cell| *cell == column)
                .ok_or(Error::MissingColumn { place, column })
        };
        Ok(Self {
            width: cells.len(),
            source: cells.iter().position(|cell| *cell == "source"),
            text: cells.iter().position(|cell| *cell == "requirement"),
            gear: cells.iter().position(|cell| *cell == "gear"),
            basis: find("basis")?,
            level: find("level")?,
        })
    }

    fn row(&self, cells: &[&str], id: &RowId, place: Place, findings: &mut Vec<Finding>) -> Row {
        let word = |at: usize| cells.get(at).copied().unwrap_or_default();
        let basis = Basis::read(word(self.basis));
        let level = Level::read(word(self.level));
        let text = self.text.map(word);
        let gear = self.gear.map(word);
        let known = |gear: &str| gear == "std" || gear.starts_with("opt: ");
        let bad = [
            ("basis", basis.is_none(), word(self.basis)),
            ("level", level.is_none(), word(self.level)),
            ("requirement", text == Some(""), ""),
            ("gear", !gear.is_none_or(known), gear.unwrap_or_default()),
        ];
        for (column, _, value) in bad.into_iter().filter(|(_, bad, _)| *bad) {
            findings.push(Finding::BadValue {
                place: place.clone(),
                row: id.clone(),
                column,
                value: value.into(),
            });
        }
        Row {
            source: self.source.map(word).unwrap_or_default().into(),
            text: text.unwrap_or_default().into(),
            gear: gear.unwrap_or_default().into(),
            basis,
            level,
            place,
        }
    }
}

#[cfg(test)]
mod tests;
