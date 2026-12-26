// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which way the next picture goes to the cockpit: through main memory, or in one of the textures
//! that the cockpit has opened.
//!
//! Main memory is where every link begins, and what is left whenever there is nothing better.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use cockpit_link::Device;

/// How long the cockpit may have all the textures before pictures go through main memory again. It
/// gives none back while the simulator does not draw the screen, for another view is chosen.
const PATIENCE: Duration = Duration::from_millis(250);

/// The way of the next picture of a display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// Through main memory, with [`Server::show`](crate::Server::show).
    Memory,
    /// The same, and textures of this size are to be made for the cockpit and
    /// [offered](crate::Server::offer) to it.
    Offer {
        /// The link in which they are offered.
        link: u32,
        /// Width and height, pixels.
        size: [u16; 2],
    },
    /// Into the texture at this place of the offer. Once it is finished it is
    /// [shown](crate::Server::show_lent).
    Into(u8),
    /// None is drawn: the cockpit has all the textures, but not for long. The bell of the server
    /// rings when one is back.
    Wait,
}

/// How far the cockpit and the deck have agreed.
#[derive(Debug, Default)]
enum State {
    #[default]
    Begun,
    /// So many textures were offered.
    Offered(u8),
    Taken(u8),
    /// It stays with main memory.
    Over,
}

/// What is agreed in one link.
#[derive(Debug, Default)]
pub(super) struct Lending {
    /// The graphics processor of the cockpit, if it can open textures at all.
    theirs: Option<Device>,
    state: State,
    /// Those that the cockpit does not have, the one it had longest ago first.
    free: VecDeque<u8>,
    /// The one that is being drawn into.
    drawn: Option<u8>,
    /// Since when the deck has waited for one.
    waits: Option<Instant>,
}

impl Lending {
    pub(super) const fn named(&mut self, device: Device) {
        self.theirs = Some(device);
    }

    /// The cockpit has answered the offer. An answer to none is passed over.
    pub(super) fn answered(&mut self, has_opened: bool) {
        match self.state {
            State::Offered(count) if has_opened => {
                self.free = (0..count).collect();
                self.state = State::Taken(count);
            }
            State::Offered(_) => self.state = State::Over,
            _ => {}
        }
    }

    /// The cockpit has done with a texture. Whether the deck waits for one.
    pub(super) fn freed(&mut self, texture: u8) -> bool {
        let is_there = matches!(self.state, State::Taken(count) if texture < count)
            && self.drawn != Some(texture)
            && !self.free.contains(&texture);
        if !is_there {
            return false;
        }
        self.free.push_back(texture);
        self.waits.is_some()
    }

    /// The picture in this texture is finished, and the cockpit has it. `false` if it was not the
    /// turn of this one.
    pub(super) fn finished(&mut self, texture: u8) -> bool {
        let was_drawn = matches!(self.state, State::Taken(_)) && self.drawn == Some(texture);
        if was_drawn {
            self.drawn = None;
        }
        was_drawn
    }

    /// The way of the next picture at `now`, or none if textures are to be offered. `own` is the
    /// graphics processor that the deck draws on, if its textures can be lent.
    pub(super) fn turn(&mut self, own: Option<Device>, now: Instant) -> Option<Turn> {
        match self.state {
            State::Begun if self.theirs.is_some() && self.theirs == own => {
                return None;
            }
            State::Begun | State::Offered(_) | State::Over => return Some(Turn::Memory),
            State::Taken(_) => {}
        }
        // Whoever asks again has not drawn into the one before.
        if let Some(texture) = self.drawn.or_else(|| self.free.pop_front()) {
            self.drawn = Some(texture);
            self.waits = None;
            return Some(Turn::Into(texture));
        }
        let waits = *self.waits.get_or_insert(now);
        let is_patient = now.saturating_duration_since(waits) < PATIENCE;
        Some(if is_patient { Turn::Wait } else { Turn::Memory })
    }

    /// So many textures are offered. With 0 there are none, and it stays with main memory.
    pub(super) const fn offered(&mut self, count: u8) {
        self.state = match count {
            0 => State::Over,
            count => State::Offered(count),
        };
    }
}
