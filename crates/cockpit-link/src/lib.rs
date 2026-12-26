// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The messages between the display units of a deck and their screens in the cockpit of a simulator:
//! pictures one way, hands the other. Only the bytes, no socket, clock or memory allocator.
//!
//! There is one link for each [`Place`]. On each:
//!
//! 1. The cockpit sends a [`CockpitGreeting`], the deck answers with a [`DeckGreeting`]. Both read the
//!    [`Opening`] first and go on with the highest version that both speak. When there is none, both
//!    write it in their logs and close.
//! 2. Then either end sends messages: a [`Head`] of [`HEAD`] bytes with the kind, a mark and the length,
//!    and the body. The deck sends [`FromDeck`], the cockpit [`FromCockpit`].
//! 3. An end that closes says why, if it can, with a [`Reason`].
//!
//! What holds for all of them:
//!
//! - Numbers have their low byte first. A flag is 0 or 1. A text has its length in one byte before it.
//! - A length is checked before memory is taken for it. The longest message is a picture of [`LARGEST`]
//!   pixels each way.
//! - The colours of a picture are as on a screen (sRGB). [`Form`] says how its pixels are written.
//! - An unknown kind ends the link if its mark says that it matters, and is passed over if not.
//! - Later versions add fields at the end of a body, except to a picture, and never use a number again.
#![no_std]
#![cfg_attr(test, allow(clippy::arithmetic_side_effects))]

#[cfg(test)]
extern crate std;

mod bytes;
mod cockpit;
mod control;
mod deck;
mod fault;
mod greeting;
mod hand;
mod head;
mod part;
mod picture;
mod place;
mod reason;
#[cfg(test)]
mod tests;
mod yoke;

use avionics_base::memory::Name;

pub use bytes::Packet;
pub use cockpit::{Device, FromCockpit, Power};
pub use control::{Control, Direction, Key, Ring, TwoRings};
pub use deck::{FromDeck, MOST_TEXTURES, Offer, Texture};
pub use fault::Fault;
pub use greeting::{
    CockpitGreeting, DeckGreeting, MARK, MOST_PLACES, OPENING, Opening, Player, Versions,
};
pub use hand::{Hand, Movement, Phase};
pub use head::{End, HEAD, Head, LONGEST_BODY};
pub use part::{Part, Way};
pub use picture::{Form, LARGEST, Picture};
pub use place::Place;
pub use reason::Reason;
pub use yoke::{Yoke, YokeChange, YokeInput, YokeSide};

/// A name for the log, of 32 bytes at most.
pub type Label = Name<32>;
