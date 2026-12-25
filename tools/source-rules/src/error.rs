// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What stops the check before it can judge anything.
use std::path::PathBuf;

/// An input that cannot be read or understood.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The command line is incomplete or wrong.
    #[error("{0}")]
    Usage(String),
    /// A file or folder could not be read.
    #[error("{}: {source}", path.display())]
    Io {
        /// The path.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// No file was named.
    #[error("standard input names no file")]
    NoFiles,
    /// A list of words that holds none.
    #[error("{}: no words", path.display())]
    NoWords {
        /// The file.
        path: PathBuf,
    },
    /// A folder named on the command line holds no Rust file, so nothing in it was checked.
    #[error("{}: no Rust files", path.display())]
    NothingThere {
        /// The folder.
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
