// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The buttons and switches of the yoke, to which the plugin only listens.
//!
//! X-Plane has a command for each, and several for some. It goes on with all of them: what they do in
//! X-Plane they do with a deck as without one.

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use cockpit_link::{Yoke, YokeChange, YokeInput, YokeSide};

/// The time between two words that an input is still held.
const AGAIN: Duration = Duration::from_millis(250);

/// The commands, and what the hand works with each. X-Plane has more for the trim, which move its wheel
/// and not its motor.
pub const YOKE_COMMANDS: [(&str, YokeInput); 12] = [
    ("sim/autopilot/servos_off_any", YokeInput::Disconnect),
    ("sim/autopilot/servos_yawd_off_any", YokeInput::Disconnect),
    (
        "sim/autopilot/servos_yawd_trim_off_any",
        YokeInput::Disconnect,
    ),
    ("sim/autopilot/servos_fdir_off", YokeInput::Disconnect),
    ("sim/autopilot/servos_fdir_yawd_off", YokeInput::Disconnect),
    (
        "sim/autopilot/servos_fdir_yawd_trim_off",
        YokeInput::Disconnect,
    ),
    (
        "sim/autopilot/ap_disc_trim_interrupt",
        YokeInput::Disconnect,
    ),
    ("sim/flight_controls/pitch_trim_up", YokeInput::TrimUp),
    ("sim/flight_controls/pitch_trim_up_elec", YokeInput::TrimUp),
    ("sim/flight_controls/pitch_trim_down", YokeInput::TrimDown),
    (
        "sim/flight_controls/pitch_trim_down_elec",
        YokeInput::TrimDown,
    ),
    ("sim/autopilot/take_off_go_around", YokeInput::GoAround),
];

/// X-Plane does not say on which yoke the hand is.
const fn yoke(input: YokeInput, change: YokeChange) -> Yoke {
    Yoke {
        side: YokeSide::Unknown,
        input,
        change,
    }
}

/// What every link to the deck begins with, when X-Plane knows the commands at these places of
/// [`YOKE_COMMANDS`].
pub fn listened(known: &[usize]) -> impl Iterator<Item = Yoke> {
    let all = YOKE_COMMANDS.iter().enumerate();
    let inputs = all.filter(|(index, _)| known.contains(index));
    let inputs = inputs.map(|(_, (_, input))| *input).collect::<Vec<_>>();
    let there = YokeInput::ALL.into_iter();
    let there = there.filter(move |input| inputs.contains(input));
    there.map(|input| yoke(input, YokeChange::Listens { ends: true }))
}

/// Which commands of the yoke last, and what the deck knows of that.
///
/// Two inputs can work the same command, so it can begin twice before it ends. And one hand can set off
/// two commands of the same input: that is one press.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnYoke {
    /// How often each command has begun and not ended.
    begun: [u32; YOKE_COMMANDS.len()],
    /// The inputs that the deck was told are held, and when it was told last.
    told: Vec<(YokeInput, Instant)>,
}

impl OnYoke {
    fn is_held(&self, input: YokeInput) -> bool {
        let all = self.begun.iter().zip(YOKE_COMMANDS);
        let mut ours = all.filter(|(_, (_, which))| *which == input);
        ours.any(|(begun, _)| *begun > 0)
    }

    /// The command at `index` begins. This is what the deck is told, if there is anything to tell.
    pub fn begin(&mut self, index: usize, now: Instant) -> Option<Yoke> {
        let (_, input) = YOKE_COMMANDS.get(index)?;
        let begun = self.begun.get_mut(index)?;
        *begun = begun.saturating_add(1);
        if self.told.iter().any(|(held, _)| held == input) {
            return None;
        }
        self.told.push((*input, now));
        Some(yoke(*input, YokeChange::Pressed))
    }

    /// The command at `index` ends. The deck is told so in the next [frame](Self::frame), since another
    /// command of the same hand may begin before that.
    pub fn end(&mut self, index: usize) {
        if let Some(begun) = self.begun.get_mut(index) {
            *begun = begun.saturating_sub(1);
        }
    }

    /// What the deck is told in a frame of X-Plane at `now`: what was let go, and four times a second
    /// what is still held.
    pub fn frame(&mut self, now: Instant) -> Vec<Yoke> {
        let mut tell = Vec::new();
        for (input, at) in std::mem::take(&mut self.told) {
            if !self.is_held(input) {
                tell.push(yoke(input, YokeChange::Released));
            } else if now.saturating_duration_since(at) >= AGAIN {
                tell.push(yoke(input, YokeChange::StillHeld));
                self.told.push((input, now));
            } else {
                self.told.push((input, at));
            }
        }
        tell
    }

    /// A new flight begins: whatever the hand does, nothing is held until it is pressed again. The deck
    /// is told so in the next [frame](Self::frame).
    pub const fn let_go(&mut self) {
        self.begun = [0; YOKE_COMMANDS.len()];
    }
}
