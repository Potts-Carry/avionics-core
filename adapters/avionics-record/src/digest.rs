// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Digests of outputs and of the data a deck uses.

use sha2::{Digest as _, Sha256};

use crate::code::state_code;
use crate::row::Cells;

/// The 32 bytes of a SHA-256.
pub type Digest = [u8; 32];

/// The digest of all outputs of a step: the SHA-256 over 13 bytes for each, in the order of the
/// names in the head and then of the entries: the number of the name in two bytes, the entry in
/// two, the state in one and the bits in eight, each with the lowest byte first.
///
/// The states are 0 valid, 1 no data, 2 test, and failed: 3 told by the unit, 4 not finite,
/// 5 out of range, 6 silent, 7 ahead of the clock.
///
/// ```
/// use avionics_base::readings::State;
/// use avionics_record::{Cell, Cells, Place, digest_of};
///
/// let half = Cell { state: State::Valid, bits: 0.5_f64.to_bits() };
/// let none = Cell { state: State::NoData, bits: 0 };
/// let cells = Cells::from([(Place::of(0), half), (Place { name: 1, index: 2 }, none)]);
/// // Over 00000000 00 000000000000e03f 01000200 01 0000000000000000.
/// let wanted = "7875f5f39219bb0d3b5ebe5fb0b74cdc765e936e9a3665ed533141593789bec2";
/// let hex: String = digest_of(&cells).iter().map(|byte| format!("{byte:02x}")).collect();
/// assert_eq!(hex, wanted);
/// ```
#[must_use]
pub fn digest_of(cells: &Cells) -> Digest {
    let mut sha = Sha256::new();
    for (place, cell) in cells {
        sha.update(place.name.to_le_bytes());
        sha.update(place.index.to_le_bytes());
        sha.update([state_code(cell.state)]);
        sha.update(cell.bits.to_le_bytes());
    }
    sha.finalize().into()
}

/// The digest of a text file by what is in it: its `rows`, each of them its fields. Line endings
/// and comments are left out by whoever reads the file, so it is the same on every system. It
/// goes over the number of fields of each row and the length of each field, both in eight bytes
/// with the lowest first, and the field in UTF-8 after its length.
#[must_use]
pub fn digest_of_rows<'a>(rows: impl IntoIterator<Item = Vec<&'a str>>) -> Digest {
    let mut sha = Sha256::new();
    for row in rows {
        sha.update((row.len() as u64).to_le_bytes());
        for field in row {
            sha.update((field.len() as u64).to_le_bytes());
            sha.update(field.as_bytes());
        }
    }
    sha.finalize().into()
}
