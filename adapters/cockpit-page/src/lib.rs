// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The displays of a deck on a page in a browser: on a tablet beside the cockpit, or in a window of
//! the same computer.
//!
//! [`Pages`] stands beside the [`Server`](cockpit_screen::Server) for the cockpit of a simulator. The
//! deck gives both the same pictures, and what it [hears](Pages::heard) from both has the same form, so
//! it does not notice where a hand came from.
//!
//! - A browser sees nothing and works nothing until it has given the code that the deck shows. The
//!   rules are those of [`glass_pairing`].
//! - It is reached at the address that the user names, and nothing here opens a firewall. What goes over
//!   the network is **not encrypted**: whoever listens there sees the pictures, the code and the token.
//! - A page from elsewhere that the same browser has open is refused. The browser tells where it is
//!   from, and by which name it has called.
//! - A slow browser gets the newest picture and none of those between.
//! - What is held on a page is let go when its connection ends, however that happens.
//! - Everything that comes in has a greatest length and a time by which it must have come.
//!
//! The messages are those of [`cockpit_link`], each in a message of a WebSocket (RFC 6455). The
//! WebSocket and the parts of a picture come from the page server that the Sim3X deck has for the
//! display of a simulator.

mod board;
mod deck;
mod error;
mod hands;
mod pages;
mod parts;
mod request;
mod sheets;
mod sitting;
mod socket;
#[cfg(test)]
mod tests;

pub use deck::{Button, Deck, Display};
pub use error::PagesError;
pub use pages::Pages;

use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a mutex holds. A thread that has failed with it leaves nothing half done here.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
