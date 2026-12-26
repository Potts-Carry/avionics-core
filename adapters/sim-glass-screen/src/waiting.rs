// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A screen that is one of several, and may wait for its turn to be drawn.

use std::error::Error;
use std::time::Duration;

use sim_glass::UnitFrame;

use crate::{Camera, Due, Numbers, Screen, ScreenError, Shown, Went};

/// A picture so many steps behind its unit does not stand any longer: 0.2 s. A host may have stopped
/// drawing while nobody saw the screen. Basis: assumed.
const TOO_OLD: u64 = 10;

/// What a unit has to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// Its frame.
    pub frame: UnitFrame,
    /// How many steps it has taken.
    pub steps: u64,
    /// Whether the frame has all that one flies by. A host can hide its own instruments then.
    pub is_flown_by: bool,
}

/// A [`Screen`] whose old picture may stand for a moment while another screen is drawn.
///
/// A host waits for every picture. So one with several screens [looks](Self::look) at all of them,
/// has [`Turns`](crate::Turns) say which are drawn now, and [draws](Self::draw) those. What is left
/// out stays as it is, with its old count of steps, and the next look finds what is new then.
#[derive(Debug)]
pub struct WaitingScreen<E: Error + 'static> {
    screen: Screen<E>,
    numbers: Numbers,
    /// What the last look found to draw, until it is drawn.
    found: Option<Found>,
    is_flown_by: bool,
}

#[derive(Debug)]
struct Found {
    offer: Offer,
    size: [u32; 2],
    now: Duration,
}

impl<E: Error + 'static> Default for WaitingScreen<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: Error + 'static> WaitingScreen<E> {
    /// A dark screen.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            screen: Screen::new(),
            numbers: Numbers::new(),
            found: None,
            is_flown_by: false,
        }
    }

    /// Compares what the unit has to show with the picture of `size` pixels that is there, and says
    /// how urgent it is to draw it. Without an offer, as from a unit that has no power or no frame, the
    /// screen goes dark.
    ///
    /// `now` is that of [`Screen::wants`].
    pub fn look(&mut self, offer: Option<Offer>, size: [u32; 2], now: Duration) -> Due {
        let Some(offer) = offer else {
            self.go_dark();
            return Due::Nothing;
        };
        self.found = None;
        if !self.screen.wants(&offer.frame, offer.steps, size, now) {
            self.is_flown_by = offer.is_flown_by;
            return Due::Nothing;
        }
        // The old picture has not yet what has just come, and what has just gone is not to be flown by.
        self.is_flown_by &= offer.is_flown_by;
        let steps = offer.steps;
        self.found = Some(Found { offer, size, now });
        match self.screen.shown() {
            Shown::Picture {
                size: old,
                steps: drawn,
                ..
            } if old == size && steps.abs_diff(drawn) < TOO_OLD => Due::Soon,
            _ => Due::Now,
        }
    }

    /// Has `camera` draw what the last [look](Self::look) found, and says what came of it; none if
    /// there was nothing to draw.
    pub fn draw<C: Camera<Error = E>>(&mut self, camera: &mut C) -> Option<Went> {
        let Found { offer, size, now } = self.found.take()?;
        let tools = (camera, &mut self.numbers);
        let went = self
            .screen
            .show(&offer.frame, offer.steps, size, now, tools);
        self.is_flown_by = offer.is_flown_by;
        Some(went)
    }

    /// Makes the screen dark.
    pub fn go_dark(&mut self) {
        self.found = None;
        self.is_flown_by = false;
        self.screen.go_dark();
    }

    /// What it shows.
    #[must_use]
    pub fn shown(&self) -> Shown<'_> {
        self.screen.shown()
    }

    /// Whether its picture has all that one flies by now. A dark screen has nothing.
    #[must_use]
    pub fn is_flown_by(&self) -> bool {
        self.is_flown_by && self.shown() != Shown::Dark
    }

    /// Why the last frame could not be drawn, while there is no picture.
    #[must_use]
    pub fn failure(&self) -> Option<&ScreenError<E>> {
        self.screen.failure()
    }
}
