// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How a navigation database answers.

use core::ops::ControlFlow;

/// Why a database has no answer. That there is nothing of the kind is an answer and no error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavDbError {
    /// No such data is installed.
    Missing,
    /// It is there and cannot be read.
    Unreadable,
    /// The place lies outside of what the data covers.
    NotCovered,
    /// A procedure or an airway has more points than the avionics take.
    TooLong,
    /// The question is about an entry of an edition that is not in use any more.
    OtherEdition,
}

impl core::fmt::Display for NavDbError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Missing => "no such data is installed",
            Self::Unreadable => "the data cannot be read",
            Self::NotCovered => "the data does not cover the place",
            Self::TooLong => "it has too many points",
            Self::OtherEdition => "the data has another edition now",
        })
    }
}

impl core::error::Error for NavDbError {}

/// Why a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ended {
    /// All there was has been given.
    All,
    /// Whoever asked had enough.
    Enough,
    /// As many were given as were asked for, and there is at least one more.
    Limit,
}

/// How a search went. What was found has been given while it went on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Found {
    /// Why it ended.
    pub ended: Ended,
    /// How many entries could not be read or did not fit, up to where it ended.
    pub left_out: u32,
    /// The data covers all of the area that was searched.
    pub covered: bool,
}

/// Counts what a search gives, for those who answer one.
#[derive(Debug, Clone)]
pub struct Count {
    left: usize,
    found: Found,
}

impl Count {
    /// Of a search that is to give `most` at most.
    #[must_use]
    pub const fn of(most: usize) -> Self {
        Self {
            left: most,
            found: Found {
                ended: Ended::All,
                left_out: 0,
                covered: true,
            },
        }
    }

    /// Gives one more by `give`, unless there have been enough. The search goes on only where
    /// this says so.
    pub fn give(&mut self, give: impl FnOnce() -> ControlFlow<()>) -> ControlFlow<()> {
        let Some(left) = self.left.checked_sub(1) else {
            self.found.ended = Ended::Limit;
            return ControlFlow::Break(());
        };
        self.left = left;
        let flow = give();
        if flow.is_break() {
            self.found.ended = Ended::Enough;
        }
        flow
    }

    /// Passes over an entry that cannot be read or does not fit.
    pub const fn leave_out(&mut self) {
        self.found.left_out = self.found.left_out.saturating_add(1);
    }

    /// Part of the area is not covered.
    pub const fn uncovered(&mut self) {
        self.found.covered = false;
    }

    /// What another search, by which this one is answered, has left out or does not cover.
    pub const fn after(&mut self, other: Found) {
        self.found.left_out = self.found.left_out.saturating_add(other.left_out);
        self.found.covered = self.found.covered && other.covered;
    }

    /// How the search went.
    #[must_use]
    pub const fn found(&self) -> Found {
        self.found
    }
}

/// Gives a sequence of up to `most` pieces, for those who answer with one: all of it, or
/// nothing where a piece cannot be read or there are too many. False where it is empty.
///
/// It goes through `pieces` twice, so both times they have to be of the same edition. A piece
/// that is sound the first time and not the second ends it with its error.
pub fn give_whole<T>(
    pieces: impl Iterator<Item = Result<T, NavDbError>> + Clone,
    most: usize,
    each: &mut dyn FnMut(&T),
) -> Result<bool, NavDbError> {
    let mut left = most;
    for piece in pieces.clone() {
        piece?;
        left = left.checked_sub(1).ok_or(NavDbError::TooLong)?;
    }
    for piece in pieces {
        each(&piece?);
    }
    Ok(left < most)
}

#[cfg(test)]
mod tests;
