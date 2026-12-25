// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Tables that come as text: one entry on a line and a tab between cells.
//!
//! Lines that start with `#` and empty lines are remarks. The first other line names the columns.
//! A cell is never empty; `-` says that there is nothing.

use core::fmt;

/// Why a table cannot be used, with the line counted from one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableError {
    /// The text holds no line that names columns.
    NoColumns,
    /// The columns are not those the reader knows, or stand in another order.
    OtherColumns {
        /// Where.
        line: usize,
    },
    /// The columns are there and no entry follows.
    NoEntries,
    /// An entry has more or fewer cells than there are columns.
    OtherCells {
        /// Where.
        line: usize,
    },
    /// A cell holds nothing, not even `-`, or has a space at one of its ends.
    LooseCell {
        /// Where.
        line: usize,
    },
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (line, what) = match self {
            Self::NoColumns => return f.write_str("no line names the columns"),
            Self::NoEntries => return f.write_str("no entry follows the columns"),
            Self::OtherColumns { line } => (line, "these are not the columns of this table"),
            Self::OtherCells { line } => (line, "the number of cells is not the number of columns"),
            Self::LooseCell { line } => (line, "a cell is empty or not trimmed"),
        };
        write!(f, "line {line}: {what}")
    }
}

impl core::error::Error for TableError {}

/// One entry and where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a, const N: usize> {
    /// Its line, counted from one.
    pub line: usize,
    /// Its cells in the order of the columns.
    pub cells: [&'a str; N],
}

/// The entries of a table with exactly `columns`. Each entry is checked when it is reached.
pub fn entries<'a, const N: usize>(
    text: &'a str,
    columns: [&str; N],
) -> Result<impl Iterator<Item = Result<Entry<'a, N>, TableError>>, TableError> {
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(before, line)| (before.saturating_add(1), line))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'));
    let (line, named) = lines.next().ok_or(TableError::NoColumns)?;
    if cells(named) != Some(columns) {
        return Err(TableError::OtherColumns { line });
    }
    let mut lines = lines.peekable();
    if lines.peek().is_none() {
        return Err(TableError::NoEntries);
    }
    Ok(lines.map(|(line, text)| {
        let cells = cells(text).ok_or(TableError::OtherCells { line })?;
        if cells
            .iter()
            .any(|cell| cell.is_empty() || cell.trim() != *cell)
        {
            return Err(TableError::LooseCell { line });
        }
        Ok(Entry { line, cells })
    }))
}

/// The cells of a line, if there are `N`.
fn cells<const N: usize>(line: &str) -> Option<[&str; N]> {
    let mut out = [""; N];
    let mut split = line.split('\t');
    for cell in &mut out {
        *cell = split.next()?;
    }
    split.next().is_none().then_some(out)
}

#[cfg(test)]
mod tests;
