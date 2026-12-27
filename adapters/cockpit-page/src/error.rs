// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What goes wrong with the pages.

use std::io;
use std::net::SocketAddr;

use cockpit_link::Fault;

/// Why there are no pages.
#[derive(Debug, thiserror::Error)]
pub enum PagesError {
    /// The deck cannot wait for a browser.
    #[error("cannot listen on {address}")]
    Listen {
        /// Where it should have.
        address: SocketAddr,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A thread could not be started.
    #[error("cannot start a thread")]
    Thread(#[source] io::Error),
}

/// Why the talk with a browser is over.
#[derive(Debug, thiserror::Error)]
pub(crate) enum End {
    /// The browser has ended it.
    #[error("the browser has gone")]
    Gone,
    /// The connection broke, or nothing came for too long.
    #[error("the connection broke")]
    Broken(#[from] io::Error),
    /// The browser said what a page of this deck does not say.
    #[error("{0}")]
    Foreign(&'static str),
    /// It said what cannot be.
    #[error("the browser is not understood")]
    Fault(#[from] Fault),
}
