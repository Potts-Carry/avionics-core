// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Keys that the deck has taken from X-Plane.

#[cfg(test)]
mod tests;

use cockpit_link::{Hand, Movement, Place};

use crate::{Bezel, Command, Does};

/// Whether the deck takes a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// X-Plane goes on with it.
    No,
    /// X-Plane is not to have it. This is what the deck is told, if there is anything to tell.
    Yes(Option<Hand>),
}

/// The commands that the deck has taken and not yet seen the end of.
///
/// X-Plane wants whoever takes the begin of a command to take its end as well. A command that two
/// inputs work can begin twice before it ends.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Held(Vec<(usize, u32)>);

impl Held {
    /// The `command` at `index` begins. The deck takes it while its display is `shown`.
    pub fn begin(
        &mut self,
        index: usize,
        command: &Command,
        shown: impl Fn(Place) -> bool,
    ) -> Taken {
        let held = self.0.iter_mut().find(|(held, _)| *held == index);
        let is_first = held.is_none();
        if let Some((_, begun)) = held {
            *begun = begun.saturating_add(1);
        } else {
            let is_ours = if command.anywhere {
                Bezel::ALL.into_iter().any(|bezel| shown(bezel.place()))
            } else {
                shown(command.place)
            };
            if !is_ours {
                return Taken::No;
            }
            self.0.push((index, 1));
        }
        let movement = match command.does {
            Does::Turn(detents) => Some(Movement::Turn(detents)),
            Does::Press => is_first.then_some(Movement::Press),
            Does::Tilt(side) => is_first.then_some(Movement::Tilt(side)),
        };
        Taken::Yes(movement.map(|movement| hand(command, movement)))
    }

    /// The command at `index` goes on.
    #[must_use]
    pub fn go_on(&self, index: usize) -> Taken {
        if self.0.iter().any(|(held, _)| *held == index) {
            Taken::Yes(None)
        } else {
            Taken::No
        }
    }

    /// The `command` at `index` ends. A key that was pressed is let go, also when the display is not
    /// shown any more.
    pub fn end(&mut self, index: usize, command: &Command) -> Taken {
        let Some(place) = self.0.iter().position(|(held, _)| *held == index) else {
            return Taken::No;
        };
        if let Some((_, begun)) = self.0.get_mut(place)
            && *begun > 1
        {
            *begun = begun.saturating_sub(1);
            return Taken::Yes(None);
        }
        self.0.remove(place);
        let is_held = !matches!(command.does, Does::Turn(_));
        Taken::Yes(is_held.then(|| hand(command, Movement::Release)))
    }
}

const fn hand(command: &Command, movement: Movement) -> Hand {
    Hand {
        place: command.place,
        control: command.control,
        movement,
    }
}
