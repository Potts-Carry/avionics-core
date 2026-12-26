// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a stand-in for X-Plane lets others write and run: what a deck of this adapter asks for,
//! and nothing else.

use std::ffi::CStr;

use super::RADIOS;
use crate::datarefs::Part;
use crate::datarefs::transponder::{CODE, IDENTIFY, MODE};

/// What changes something in X-Plane.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Change {
    /// The dataref at a path gets a value.
    Value(String, f32),
    /// A command is run.
    Command(String),
}

impl Change {
    /// None when X-Plane would take the datagram for neither.
    pub(super) fn read(datagram: &[u8]) -> Option<Self> {
        if let Some(path) = datagram.strip_prefix(b"CMND\0") {
            return Some(Self::Command(text(path)?));
        }
        let rest = datagram.strip_prefix(b"DREF\0")?;
        let (value, path) = rest.split_first_chunk()?;
        let path = text(path)?;
        (datagram.len() == 509).then(|| Self::Value(path, f32::from_le_bytes(*value)))
    }

    /// Whether a deck may ask for it.
    pub(super) fn is_let(&self) -> bool {
        match self {
            Self::Value(path, _) => path == CODE || path == MODE || is_a_frequency(path),
            Self::Command(path) => path == IDENTIFY,
        }
    }

    /// The dataref, or the command.
    pub(super) fn path(self) -> String {
        match self {
            Self::Value(path, _) | Self::Command(path) => path,
        }
    }
}

fn text(path: &[u8]) -> Option<String> {
    let path = CStr::from_bytes_until_nul(path).ok()?.to_str().ok()?;
    Some(path.to_owned())
}

/// Whether the dataref at `path` is a frequency of one of the radios.
fn is_a_frequency(path: &str) -> bool {
    let mut parts = RADIOS.iter().flat_map(|(radio, index, _)| {
        [Part::Active, Part::Standby].map(|part| radio.of(part, *index))
    });
    parts.any(|its| its == path)
}
