// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether the aircraft flies, and what is counted while it does.

use core::time::Duration;

use avionics_base::readings::Knots;
use avionics_base::step::{Held, Tick, Timer};

/// Speed over the ground, or airspeed without it, that a flight begins at off the ground and
/// ends below on it. Basis: assumed.
const FLYING: Knots = Knots(30.0);
/// The time on the ground at low speed that ends a flight. Basis: assumed.
const LANDED: Duration = Duration::from_secs(20);

/// Whether the aircraft is in flight: the one answer for every part that asks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Airborne {
    flies: bool,
    rolls_out: Held,
}

impl Airborne {
    /// On the ground.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            flies: false,
            rolls_out: Held::new(),
        }
    }

    /// Whether it flies now. A flight begins off the ground at speed and ends after a while on
    /// the ground at low speed, so a bounce does not end it. What is not known neither begins
    /// a flight nor ends one: when it is known again, the while on the ground begins anew.
    pub fn step(&mut self, tick: &Tick, on_ground: Option<bool>, speed: Option<Knots>) -> bool {
        let speed = speed.filter(|speed| speed.0.is_finite());
        let is_fast = speed.map(|speed| speed >= FLYING);
        let is_slow_on_ground = on_ground == Some(true) && is_fast == Some(false);
        let slow_for = self.rolls_out.step(tick, self.flies && is_slow_on_ground);
        self.flies = if self.flies {
            slow_for.is_none_or(|slow_for| slow_for < LANDED)
        } else {
            on_ground == Some(false) && is_fast == Some(true)
        };
        self.flies
    }

    /// What the last step found.
    #[must_use]
    pub const fn flies(&self) -> bool {
        self.flies
    }
}

/// The time in flight, of every flight since it was set to zero.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlightTime(Timer);

impl FlightTime {
    /// None yet.
    #[must_use]
    pub const fn new() -> Self {
        Self(Timer::new())
    }

    /// Goes on when the aircraft `flies`, by the true difference, over a gap too.
    pub fn step(&mut self, tick: &Tick, flies: bool) {
        self.0.step(tick, flies);
    }

    /// The crew sets it to zero.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// The time.
    #[must_use]
    pub const fn time(&self) -> Duration {
        self.0.elapsed()
    }
}
