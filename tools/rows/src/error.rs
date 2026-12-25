// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What stops the check before it can judge anything.
use std::path::PathBuf;

use crate::finding::Place;
use crate::ids::RowId;

/// An input that cannot be read or understood.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The command line is incomplete or wrong.
    #[error("{0}")]
    Usage(String),
    /// A file or folder could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// The path.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A requirement table lacks a column.
    #[error("{place}: table has no `{column}` column")]
    MissingColumn {
        /// The header line.
        place: Place,
        /// The column.
        column: &'static str,
    },
    /// A line of a requirement table cannot be read as a row.
    #[error("{place}: {what}")]
    BadRow {
        /// The line.
        place: Place,
        /// What is wrong.
        what: &'static str,
    },
    /// Two table lines have one id.
    #[error("{place}: [{row}] appears twice")]
    DuplicateRow {
        /// The second line.
        place: Place,
        /// The id.
        row: RowId,
    },
    /// A table file holds no rows.
    #[error("{}: no requirement rows", path.display())]
    NoRows {
        /// The file.
        path: PathBuf,
    },
    /// The step list cannot be read.
    #[error("{place}: {what}")]
    BadStep {
        /// The line.
        place: Place,
        /// What is wrong.
        what: String,
    },
    /// `--done` names a step no step file has.
    #[error("--done {0}: no step file has this step")]
    UnknownStep(String),
    /// The JUnit file is not a whole nextest report.
    #[error("{}: {what}", path.display())]
    BadReport {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        what: &'static str,
    },
    /// A manifest has `[package]` without a readable name.
    #[error("{}: [package] has no readable name", path.display())]
    NoPackageName {
        /// The manifest.
        path: PathBuf,
    },
}

impl Error {
    /// Wraps an I/O failure with the path it happened on.
    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
