// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What goes wrong between the deck and the cockpit.

use std::io;
use std::net::SocketAddr;

use cockpit_link::{Fault, Reason};

/// Why there is no link.
#[derive(Debug, thiserror::Error)]
pub enum CockpitError {
    /// The deck cannot wait for a cockpit.
    #[error("cannot listen on {address}")]
    Listen {
        /// Where it should have.
        address: SocketAddr,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// The address can be reached from other computers.
    #[error("{0} is not an address of this computer alone")]
    NotLocal(SocketAddr),
    /// The connection broke.
    #[error("the connection broke")]
    Broken(#[from] io::Error),
    /// The other end sent what this one cannot use.
    #[error("the two ends do not understand each other")]
    Fault(#[from] Fault),
    /// The other end has closed the link.
    #[error("the other end has closed the link: {0:?}")]
    Closed(Reason),
    /// A thread could not be started.
    #[error("cannot start a thread")]
    Thread(#[source] io::Error),
}
