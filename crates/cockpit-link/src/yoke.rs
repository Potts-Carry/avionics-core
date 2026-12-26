// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The buttons and switches of the yoke.
//!
//! The cockpit only listens to them: what they do in the simulator they go on doing. They have a link of
//! their own, that of [`Place::YOKE`](crate::Place::YOKE), so that a hold does not depend on a display.
//!
//! A new link begins with one [`YokeChange::Listens`] for each input, and with none held, whatever the
//! hand does. While an input is held, the cockpit says [`YokeChange::StillHeld`] at least four times a
//! second, in the simulator's own frame. So the deck can end a hold when the simulator hangs.

use crate::Fault;
use crate::bytes::{Fields, Packet};

/// Whose yoke it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum YokeSide {
    /// The simulator does not say.
    Unknown,
    /// The one on the left.
    Left,
    /// The one on the right.
    Right,
}

/// What the hand works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum YokeInput {
    /// The button that takes the servos away.
    Disconnect,
    /// The switch of the pitch trim, for nose up. Held together with the other way it is neither.
    TrimUp,
    /// The switch of the pitch trim, for nose down.
    TrimDown,
    /// The button for a go-around.
    GoAround,
}

impl YokeInput {
    /// All of them.
    pub const ALL: [Self; 4] = [
        Self::Disconnect,
        Self::TrimUp,
        Self::TrimDown,
        Self::GoAround,
    ];
}

/// What has become of an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YokeChange {
    /// The cockpit has this input. Nothing has happened yet.
    Listens {
        /// It also tells when the input is let go. Of one of which it cannot, only presses are told,
        /// and nobody knows how long they last.
        ends: bool,
    },
    /// It is pressed, or pushed.
    Pressed,
    /// It is let go. The cockpit also says this of what is held when a new flight begins.
    Released,
    /// It has been held since it was pressed.
    StillHeld,
}

/// What the cockpit says of the yoke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yoke {
    /// Which yoke.
    pub side: YokeSide,
    /// Which input.
    pub input: YokeInput,
    /// What has become of it.
    pub change: YokeChange,
}

impl Yoke {
    pub(crate) fn body(self) -> Packet {
        let side = match self.side {
            YokeSide::Unknown => 0,
            YokeSide::Left => 1,
            YokeSide::Right => 2,
        };
        let input = match self.input {
            YokeInput::Disconnect => 1,
            YokeInput::TrimUp => 2,
            YokeInput::TrimDown => 3,
            YokeInput::GoAround => 4,
        };
        let change = match self.change {
            YokeChange::Listens { ends: true } => 0,
            YokeChange::Pressed => 1,
            YokeChange::Released => 2,
            YokeChange::StillHeld => 3,
            YokeChange::Listens { ends: false } => 4,
        };
        Packet::EMPTY.with(&[side, input, change])
    }

    /// None for an input or a change that is not known here. Input 5 is kept for the button with which
    /// the pilot flies by hand while the autopilot stays engaged.
    pub(crate) fn read(fields: &mut Fields<'_>) -> Result<Option<Self>, Fault> {
        let [side, input, change] = fields.array()?;
        let side = match side {
            1 => YokeSide::Left,
            2 => YokeSide::Right,
            _ => YokeSide::Unknown,
        };
        let input = match input {
            1 => YokeInput::Disconnect,
            2 => YokeInput::TrimUp,
            3 => YokeInput::TrimDown,
            4 => YokeInput::GoAround,
            _ => return Ok(None),
        };
        let change = match change {
            0 => YokeChange::Listens { ends: true },
            1 => YokeChange::Pressed,
            2 => YokeChange::Released,
            3 => YokeChange::StillHeld,
            4 => YokeChange::Listens { ends: false },
            _ => return Ok(None),
        };
        Ok(Some(Self {
            side,
            input,
            change,
        }))
    }
}
