// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why bytes from the simulator are no message of SimConnect.

/// Why bytes from the simulator are no message of SimConnect.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    /// No message has this length.
    #[error("a message cannot have {length} bytes")]
    Length {
        /// The length it gives itself.
        length: usize,
    },
    /// Something that belongs in it is missing.
    #[error("a message of the kind {kind} is cut off after {length} bytes")]
    CutOff {
        /// Its kind.
        kind: u32,
        /// Its length.
        length: usize,
    },
}
