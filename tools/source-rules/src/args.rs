// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The command line.
use std::path::PathBuf;

use crate::error::Error;

/// One line that names every argument.
pub const USAGE: &str = "usage: source-rules --root DIR --words FILE [--words-exempt PATH]... \
     [--logic DIR]... [--unsafe FILE]... < LIST, a file on each line";

/// What the command line asked for. Every path but `root` is relative to `root`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// The tree to check.
    pub root: PathBuf,
    /// The list of words that may not appear.
    pub words: PathBuf,
    /// Files and folders in which those words may appear.
    pub exempt: Vec<PathBuf>,
    /// Crates of pure logic, whose loops must have a limit.
    pub logic: Vec<PathBuf>,
    /// The only files that may allow unsafe code. Their crates may deny it where others forbid it.
    pub unsafe_files: Vec<PathBuf>,
}

/// Reads the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, Error> {
    let usage = |what: String| Error::Usage(format!("{what}\n{USAGE}"));
    let mut args = args.into_iter();
    let mut out = Args::default();
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .filter(|value| !value.is_empty() && !value.starts_with("--"))
            .map(PathBuf::from)
            .ok_or_else(|| usage(format!("{flag} needs a path after it")))?;
        match flag.as_str() {
            "--root" => out.root = value,
            "--words" => out.words = value,
            "--words-exempt" => out.exempt.push(value),
            "--logic" => out.logic.push(value),
            "--unsafe" => out.unsafe_files.push(value),
            _ => return Err(usage(format!("unknown argument `{flag}`"))),
        }
    }
    if out.root.as_os_str().is_empty() || out.words.as_os_str().is_empty() {
        return Err(usage("--root and --words are needed".into()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
