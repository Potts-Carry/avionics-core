// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The command line.
use std::path::PathBuf;

use crate::error::Error;

/// One line that names every argument.
pub const USAGE: &str = "usage: rows --table DECK=FILE --steps DECK=FILE --junit FILE --src DIR \
                         [--anchors FILE] [--reasons DECK=FILE] [--done STEP] [--pictures DIR] [--out FILE]";

/// What the command line asked for.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// Requirement tables by deck.
    pub tables: Vec<(String, PathBuf)>,
    /// Step lists by deck.
    pub steps: Vec<(String, PathBuf)>,
    /// The places of the originals that rows may cite.
    pub anchors: Option<PathBuf>,
    /// Why rows are not `sourced`, by deck.
    pub reasons: Vec<(String, PathBuf)>,
    /// Finished steps.
    pub done: Vec<String>,
    /// JUnit reports.
    pub junit: Vec<PathBuf>,
    /// Source folders.
    pub src: Vec<PathBuf>,
    /// Picture folder.
    pub pictures: Option<PathBuf>,
    /// Where to write the table of proofs.
    pub out: Option<PathBuf>,
}

/// What each flag takes.
fn wants(flag: &str) -> Option<&'static str> {
    Some(match flag {
        "--table" | "--steps" | "--reasons" => "DECK=FILE",
        "--done" => "STEP",
        "--anchors" | "--junit" | "--out" => "FILE",
        "--src" | "--pictures" => "DIR",
        _ => return None,
    })
}

fn usage(what: String) -> Error {
    Error::Usage(format!("{what}\n{USAGE}"))
}

/// Reads the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, Error> {
    let mut args = args.into_iter();
    let mut out = Args::default();
    while let Some(flag) = args.next() {
        let wants = wants(&flag).ok_or_else(|| usage(format!("unknown argument `{flag}`")))?;
        let value = args
            .next()
            .filter(|value| !value.is_empty() && !value.starts_with("--"))
            .ok_or_else(|| usage(format!("{flag} needs {wants} after it")))?;
        let deck_file = || {
            value
                .split_once('=')
                .filter(|(deck, file)| {
                    !file.is_empty() && !deck.is_empty() && deck.bytes().all(|b| b.is_ascii_digit())
                })
                .map(|(deck, file)| (deck.to_string(), PathBuf::from(file)))
                .ok_or_else(|| {
                    usage(format!(
                        "{flag} needs DECK=FILE with a numeric deck, got `{value}`"
                    ))
                })
        };
        match flag.as_str() {
            "--table" => out.tables.push(deck_file()?),
            "--steps" => out.steps.push(deck_file()?),
            "--reasons" => out.reasons.push(deck_file()?),
            "--done" => out.done.push(value),
            "--junit" => out.junit.push(value.into()),
            "--src" => out.src.push(value.into()),
            "--anchors" => once(&mut out.anchors, value, &flag)?,
            "--pictures" => once(&mut out.pictures, value, &flag)?,
            _ => once(&mut out.out, value, &flag)?,
        }
    }
    let missing: Vec<String> = [
        ("--table", out.tables.is_empty()),
        ("--steps", out.steps.is_empty()),
        ("--junit", out.junit.is_empty()),
        ("--src", out.src.is_empty()),
    ]
    .into_iter()
    .filter(|(_, absent)| *absent)
    .map(|(flag, _)| format!("{flag} {}", wants(flag).unwrap_or_default()))
    .collect();
    if missing.is_empty() {
        Ok(out)
    } else {
        Err(usage(format!("missing {}", missing.join(", "))))
    }
}

fn once(slot: &mut Option<PathBuf>, value: String, flag: &str) -> Result<(), Error> {
    match slot.replace(value.into()) {
        None => Ok(()),
        Some(_) => Err(usage(format!("{flag} given twice"))),
    }
}

#[cfg(test)]
mod tests;
