// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the crew does.

use crate::bytes::{Fields, Packet};
use crate::{Control, Direction, Fault, Place};

/// How a finger on the picture moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It touches.
    Down,
    /// It moves while it touches.
    Moved,
    /// It leaves.
    Up,
    /// It is gone without having meant anything. This presses nothing.
    Cancelled,
}

impl Phase {
    pub(crate) const fn number(self) -> u8 {
        match self {
            Self::Down => 0,
            Self::Moved => 1,
            Self::Up => 2,
            Self::Cancelled => 3,
        }
    }

    pub(crate) const fn of(number: u8) -> Option<Self> {
        match number {
            0 => Some(Self::Down),
            1 => Some(Self::Moved),
            2 => Some(Self::Up),
            3 => Some(Self::Cancelled),
            _ => None,
        }
    }
}

/// How a control is moved.
///
/// How long one is held the deck measures by its own clock. A simulator that tells only of a
/// finished press or push gives the [`Self::Release`] right after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    /// It is pressed.
    Press,
    /// It is let go, after a press or a push to a side.
    Release,
    /// It is turned by so many detents, clockwise above zero.
    Turn(i16),
    /// The stick is pushed to a side.
    Tilt(Direction),
    /// It has been held for long, from a simulator that has an event of its own for that.
    Held,
}

/// A hand on a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hand {
    /// Where the control is. It need not be the place of the link: some cockpits tell of all hands
    /// in one spot.
    pub place: Place,
    /// The control.
    pub control: Control,
    /// What is done with it.
    pub movement: Movement,
}

impl Hand {
    pub(crate) fn body(&self) -> Packet {
        let (movement, by) = match self.movement {
            Movement::Press => (0, 0),
            Movement::Release => (1, 0),
            Movement::Turn(by) => (2, by),
            Movement::Tilt(direction) => (3, i16::from(direction.number())),
            Movement::Held => (4, 0),
        };
        Packet::EMPTY
            .with(&[self.place.0])
            .with(&self.control.number().to_le_bytes())
            .with(&[movement])
            .with(&by.to_le_bytes())
    }

    pub(crate) fn read(fields: &mut Fields<'_>) -> Result<Self, Fault> {
        let place = Place(fields.byte()?);
        let control = Control::of(fields.u16()?);
        let movement = fields.byte()?;
        let by = fields.array().map(i16::from_le_bytes)?;
        let direction = u8::try_from(by).ok().and_then(Direction::of);
        let movement = match (movement, direction) {
            (0, _) => Movement::Press,
            (1, _) => Movement::Release,
            (2, _) => Movement::Turn(by),
            (3, Some(direction)) => Movement::Tilt(direction),
            (4, _) => Movement::Held,
            _ => return Err(Fault::Wrong("a control cannot be moved like this")),
        };
        Ok(Self {
            place,
            control,
            movement,
        })
    }
}
