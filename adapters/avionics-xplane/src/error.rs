// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why a datagram is no record, and why there is no connection.

use std::net::SocketAddr;

/// Why a datagram from X-Plane is no record.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecordError {
    /// It is something else that X-Plane sends, or not from X-Plane.
    #[error("the datagram of {length} bytes has no datarefs")]
    Foreign {
        /// Its length.
        length: usize,
    },
    /// Not everything that was asked for is in it: X-Plane has not taken every request yet, or
    /// one was lost.
    #[error("{} of the datarefs asked for are missing", missing.len())]
    Incomplete {
        /// The numbers of those that are missing, by which they were asked for.
        missing: Vec<usize>,
    },
}

/// Why X-Plane cannot be heard.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// X-Plane is to be on this computer: nothing here listens to the network.
    #[error("{address} is not on this computer")]
    Elsewhere {
        /// Where it was to be.
        address: SocketAddr,
    },
    /// There is no way to X-Plane.
    #[error("cannot speak to X-Plane at {address}")]
    Connect {
        /// Where it was to be.
        address: SocketAddr,
        /// Why.
        #[source]
        source: std::io::Error,
    },
    /// Receiving X-Plane's datarefs failed.
    #[error("receiving X-Plane's datarefs failed")]
    Receive(#[source] std::io::Error),
}
