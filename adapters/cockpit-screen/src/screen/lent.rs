// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Textures of the deck that the cockpit opens, on their way to the simulator's thread.

use std::num::NonZeroU64;

use cockpit_link::{Fault, Offer};

/// Textures of the deck, to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The link they came in. It is said again with the [answer](crate::Screen::answer) and with
    /// each texture that is [free](crate::Screen::free), so that none goes to another link.
    pub link: u32,
    /// The textures, of the size that the cockpit asked for.
    pub offer: Offer,
}

/// A finished picture in a texture. The cockpit has to wait once on its semaphore, whether it shows
/// the picture or not, and to [free](crate::Screen::free) the texture afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ready {
    /// The place of the texture in the offer.
    pub texture: u8,
    /// The number of the picture, for [`FromCockpit::Shown`](cockpit_link::FromCockpit::Shown).
    pub number: NonZeroU64,
}

/// What has come of the deck's textures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Came {
    /// A link has ended: let go of all textures from before.
    pub ended: bool,
    /// Textures to open, and to [answer](crate::Screen::answer) for.
    pub offer: Option<Offered>,
    /// The pictures that were finished, the newest one last.
    pub ready: Vec<Ready>,
}

impl Came {
    /// The link has ended, and what came in it means nothing any more.
    pub(super) fn end(&mut self) {
        *self = Self {
            ended: true,
            ..Self::default()
        };
    }

    /// Another picture is ready. A deck may use a texture again only once it is free, so there are
    /// never more pictures here than textures.
    pub(super) fn add(&mut self, ready: Ready) -> Result<(), Fault> {
        if self.ready.iter().any(|one| one.texture == ready.texture) {
            return Err(Fault::Wrong("a texture is used again before it is free"));
        }
        self.ready.push(ready);
        Ok(())
    }
}
