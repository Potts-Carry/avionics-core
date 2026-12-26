// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is written is read again, has the bytes it had in the first version, and nothing else is
//! taken for a message.

use core::num::NonZeroU64;
use std::vec::Vec;

use crate::{End, Fault, FromCockpit, FromDeck, HEAD, Head, Label};

mod cockpit;
mod control;
mod deck;
mod greeting;
mod head;
mod part;

fn n(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

/// The head of `message`, and what follows it.
fn apart(message: &[u8], from: End) -> Result<(Head, &[u8]), Fault> {
    let (head, body) = message.split_first_chunk::<HEAD>().unwrap();
    Head::read(*head, from).map(|head| (head, body))
}

/// Reads a message of the deck without the pixels of a picture.
fn from_deck(message: &[u8]) -> Result<Option<FromDeck>, Fault> {
    let (head, body) = apart(message, End::Deck)?;
    FromDeck::read(&head, &body[..head.fields()])
}

fn from_cockpit(message: &[u8]) -> Result<Option<FromCockpit>, Fault> {
    let (head, body) = apart(message, End::Cockpit)?;
    FromCockpit::read(&head, &body[..head.fields()])
}

/// A message of `kind` that matters, with `body`.
fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(body.len()).unwrap();
    let mut message = std::vec![kind, 1];
    message.extend(length.to_le_bytes());
    message.extend(body);
    message
}
