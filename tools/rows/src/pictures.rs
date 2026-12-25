// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether a picture on disk is one this run could have made.
use std::fmt;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::SystemTime;

const PNG: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
/// The empty `IEND` chunk every PNG closes with.
const END: [u8; 12] = *b"\0\0\0\0IEND\xaeB`\x82";

/// Why a picture does not count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// No such file.
    Missing,
    /// Zero length.
    Empty,
    /// Does not start with the PNG signature.
    NotPng,
    /// Does not end with the closing chunk.
    Cut,
    /// Written before the test run began.
    Stale,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "is missing",
            Self::Empty => "is empty",
            Self::NotPng => "is not a PNG",
            Self::Cut => "is a PNG without its end",
            Self::Stale => "is older than the test run",
        })
    }
}

/// `None` for a picture that counts. A read error other than absence is returned.
pub fn inspect_blocking(path: &Path, started: SystemTime) -> std::io::Result<Option<Fault>> {
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => metadata,
        Ok(_) => return Ok(Some(Fault::Missing)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Some(Fault::Missing));
        }
        Err(error) => return Err(error),
    };
    if metadata.len() == 0 {
        return Ok(Some(Fault::Empty));
    }
    let mut file = File::open(path)?;
    let mut head = Vec::new();
    file.by_ref().take(8).read_to_end(&mut head)?;
    if head != PNG {
        return Ok(Some(Fault::NotPng));
    }
    let mut tail = Vec::new();
    file.seek(SeekFrom::Start(metadata.len().saturating_sub(12).max(8)))?;
    file.read_to_end(&mut tail)?;
    if tail != END {
        return Ok(Some(Fault::Cut));
    }
    Ok((metadata.modified()? < started).then_some(Fault::Stale))
}
