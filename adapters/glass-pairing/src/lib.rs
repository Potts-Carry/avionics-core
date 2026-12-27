// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which devices may see and work a deck: those that have given the code that the deck shows.
//!
//! - The [`Code`] has six figures. It is new in each run of the program and holds until that ends, so
//!   any number of devices can be paired with it, each once.
//! - A device that gave it gets a [`Token`], which lets it in again. Nothing is written to a disk: with
//!   the program every token is lost.
//! - After [`WRONG_CODES`] wrong codes none is looked at for [`PAUSE`], from any device, since one that
//!   guesses can seem to be many. Devices that are paired already come in all the same.
//!
//! The rules are those of the bridge for panels in Simulate, which knows a device by its address. Here
//! a token takes the place of that: several browsers of one computer, or of the devices behind one
//! router, have the same address, and only one of them has given the code.

mod code;
mod pairing;
mod token;

pub use code::Code;
pub use pairing::{Answer, MOST_PAIRED, PAUSE, Pairing, WRONG_CODES};
pub use token::Token;

/// The system has given no random bytes, so there is no code that nobody could guess.
#[derive(Debug, thiserror::Error)]
#[error("the system gives no random bytes")]
pub struct NoRandom(#[from] getrandom::Error);
