// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Everything that has to fail the build, one variant per broken rule.
use std::fmt;
use std::path::{Path, PathBuf};

use crate::ids::RowId;
use crate::pictures::Fault;

/// A line of a file, counted from one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The file as it was reached from the command line.
    pub file: PathBuf,
    /// Line number.
    pub line: usize,
}

impl Place {
    /// The line at zero-based index `at`.
    pub fn at(file: &Path, at: usize) -> Self {
        Self {
            file: file.to_path_buf(),
            line: at.saturating_add(1),
        }
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file.display(), self.line)
    }
}

/// One broken rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// A test of the run failed, tagged or not.
    TestFailed {
        /// Binary id and test name.
        test: String,
    },
    /// A tagged test is absent from the run: ignored, compiled out or misnamed.
    DidNotRun {
        /// The test function.
        place: Place,
        /// Binary id and test name.
        test: String,
    },
    /// Two tagged functions answer to one runner name, so a result proves neither.
    SameName {
        /// The second function.
        place: Place,
        /// The first function.
        first: Place,
        /// Binary id and test name.
        test: String,
    },
    /// A tag cites a row the tables do not have.
    NoSuchRow {
        /// The test function.
        place: Place,
        /// The cited row.
        row: RowId,
    },
    /// The picture a tag promises cannot count.
    BadPicture {
        /// The test function.
        place: Place,
        /// Path of the picture.
        picture: PathBuf,
        /// What is wrong with it.
        fault: Fault,
    },
    /// A tag promises a picture and `--pictures` was not given.
    NoPictureDir {
        /// The test function.
        place: Place,
    },
    /// A row of a finished step has nothing that proves it.
    NoEvidence {
        /// The row.
        row: RowId,
    },
    /// A high-level row of a finished step has pictures and no asserting test.
    OnlyPictures {
        /// The row.
        row: RowId,
    },
    /// A table row belongs to no step.
    NoStep {
        /// Where the table has it.
        place: Place,
        /// The row.
        row: RowId,
    },
    /// A row is listed more than once across the steps.
    ManySteps {
        /// The row.
        row: RowId,
        /// Step and line of every listing.
        listed: Vec<(String, Place)>,
    },
    /// A step lists a row the tables do not have.
    UnknownStepRow {
        /// The step's line.
        place: Place,
        /// The step.
        step: String,
        /// The row.
        row: RowId,
    },
    /// `basis`, `level` or `gear` is not one of its words, or the requirement says nothing.
    BadValue {
        /// The table line.
        place: Place,
        /// The row.
        row: RowId,
        /// Column name.
        column: &'static str,
        /// What the cell holds.
        value: String,
    },
    /// A row names no place of an original.
    NoSource {
        /// The table line.
        place: Place,
        /// The row.
        row: RowId,
    },
    /// A row cites a place that the list of anchors does not have.
    UnknownAnchor {
        /// The table line.
        place: Place,
        /// The row.
        row: RowId,
        /// What it cites.
        cited: String,
    },
    /// The list of anchors has a place that no row cites.
    IdleAnchor {
        /// The line of the list.
        place: Place,
        /// The place.
        anchor: String,
    },
    /// A row that no original states does not say why it is there.
    NoReason {
        /// The table line.
        place: Place,
        /// The row.
        row: RowId,
    },
    /// A reason stands for a row that is `sourced` or does not exist.
    IdleReason {
        /// The line of the reason.
        place: Place,
        /// The row.
        row: RowId,
    },
    /// A tag stands on something that is not a recognised test function.
    TagNotOnTest {
        /// The tag's line.
        place: Place,
    },
    /// Text that starts like a tag cannot be read as one.
    UnreadableTag {
        /// The tag's line.
        place: Place,
        /// The text.
        tag: String,
    },
    /// A tag is written where it cannot be joined to a test.
    HiddenTag {
        /// The line.
        place: Place,
        /// The construct that hides it.
        inside: &'static str,
    },
    /// A picture is named outside the form `/// Picture FILE.png [deck: ROW]`.
    MisplacedPicture {
        /// The line.
        place: Place,
    },
    /// `#[path]` moves a module away from the name its file gives it.
    PathAttribute {
        /// The attribute.
        place: Place,
    },
    /// A tagged file is not part of a cargo target that can be named.
    TagOutsideTarget {
        /// The test function.
        place: Place,
    },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TestFailed { test } => write!(f, "`{test}` failed"),
            Self::DidNotRun { place, test } => {
                write!(f, "{place}: `{test}` names rows but did not run")
            }
            Self::SameName { place, first, test } => write!(
                f,
                "{place}: `{test}` is also the tagged test at {first}; one result cannot prove both"
            ),
            Self::NoSuchRow { place, row } => write!(f, "{place}: no row [{row}]"),
            Self::BadPicture {
                place,
                picture,
                fault,
            } => write!(f, "{place}: picture {} {fault}", picture.display()),
            Self::NoPictureDir { place } => {
                write!(f, "{place}: a picture needs --pictures DIR")
            }
            Self::NoEvidence { row } => write!(
                f,
                "[{row}] is in a finished step and has neither test nor picture"
            ),
            Self::OnlyPictures { row } => write!(
                f,
                "[{row}] is level high and in a finished step, and only pictures show it"
            ),
            Self::NoStep { place, row } => write!(f, "{place}: [{row}] is in no step"),
            Self::ManySteps { row, listed } => {
                write!(f, "[{row}] is listed {} times:", listed.len())?;
                listed
                    .iter()
                    .try_for_each(|(step, place)| write!(f, " step {step} ({place})"))
            }
            Self::UnknownStepRow { place, step, row } => {
                write!(f, "{place}: step {step} lists [{row}], which no table has")
            }
            Self::BadValue {
                place,
                row,
                column,
                value,
            } => write!(f, "{place}: [{row}] has `{value}` for {column}"),
            Self::NoSource { place, row } => write!(f, "{place}: [{row}] has no source"),
            Self::UnknownAnchor { place, row, cited } => {
                write!(
                    f,
                    "{place}: [{row}] cites `{cited}`, which is not among the anchors"
                )
            }
            Self::IdleAnchor { place, anchor } => write!(f, "{place}: no row cites `{anchor}`"),
            Self::NoReason { place, row } => {
                write!(f, "{place}: [{row}] is not sourced and has no reason")
            }
            Self::IdleReason { place, row } => {
                write!(
                    f,
                    "{place}: a reason for [{row}], which no table has unsourced"
                )
            }
            Self::TagNotOnTest { place } => write!(f, "{place}: tag is not on a test function"),
            Self::UnreadableTag { place, tag } => write!(f, "{place}: unreadable tag `{tag}`"),
            Self::HiddenTag { place, inside } => {
                write!(f, "{place}: a tag inside {inside} joins no test")
            }
            Self::MisplacedPicture { place } => write!(
                f,
                "{place}: a picture is written `/// Picture FILE.png [deck: ROW]`"
            ),
            Self::PathAttribute { place } => write!(
                f,
                "{place}: #[path] changes a module's name and is not followed"
            ),
            Self::TagOutsideTarget { place } => write!(
                f,
                "{place}: tagged test is outside src/ and tests/ of any package under --src"
            ),
        }
    }
}
