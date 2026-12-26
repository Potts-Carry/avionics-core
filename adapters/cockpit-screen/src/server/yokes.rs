// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is held on the yokes, and what has just been pressed or let go.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use cockpit_link::{Place, Yoke, YokeChange, YokeInput, YokeSide};

/// A hold of which the simulator's frame has said nothing for this long is over. The cockpit says so
/// four times a second. It is well below the seconds for which a button is held on purpose, so a
/// simulator that hangs cannot pass for such a hold.
const LAPSE: Duration = Duration::from_secs(1);

/// The inputs of a yoke. Each is held or not. None is no data: there is no cockpit, it has not this
/// input, or it cannot tell when the input is let go. That is not the same as not held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct YokeState {
    /// The button that takes the servos away.
    pub disconnect: Option<bool>,
    /// The switch of the pitch trim, for nose up.
    pub trim_up: Option<bool>,
    /// The switch of the pitch trim, for nose down. Held both ways at once it asks for nothing.
    pub trim_down: Option<bool>,
    /// The button for a go-around.
    pub go_around: Option<bool>,
}

impl YokeState {
    const fn input(&mut self, input: YokeInput) -> &mut Option<bool> {
        match input {
            YokeInput::Disconnect => &mut self.disconnect,
            YokeInput::TrimUp => &mut self.trim_up,
            YokeInput::TrimDown => &mut self.trim_down,
            YokeInput::GoAround => &mut self.go_around,
        }
    }
}

/// An input of a yoke was pressed or let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YokeHeard {
    /// Whose yoke.
    pub side: YokeSide,
    /// Which input.
    pub input: YokeInput,
    /// It was pressed. If not, it was let go or its hold is over for another reason.
    pub pressed: bool,
    /// How all inputs of this yoke stand right after that.
    pub state: YokeState,
}

/// An input as one link tells of it.
#[derive(Debug, Clone, Copy)]
struct Source {
    /// It tells when the input is let go.
    ends: bool,
    /// When it was last said to be held, if it is.
    held: Option<Instant>,
}

/// All inputs of all yokes.
#[derive(Debug, Default)]
pub(super) struct Yokes(BTreeMap<(Place, YokeSide, YokeInput), Source>);

impl Yokes {
    /// Whether anybody holds the input, or none if nobody could tell.
    fn held(&self, side: YokeSide, input: YokeInput) -> Option<bool> {
        let all = self.0.iter();
        let ours = all
            .filter(|((_, whose, which), source)| (*whose, *which) == (side, input) && source.ends);
        ours.map(|(_, source)| source.held.is_some())
            .reduce(|one, other| one || other)
    }

    /// How the yoke of `side` stands.
    pub(super) fn state(&self, side: YokeSide) -> YokeState {
        let mut state = YokeState::default();
        for input in YokeInput::ALL {
            *state.input(input) = self.held(side, input);
        }
        state
    }

    fn heard(&self, side: YokeSide, input: YokeInput, pressed: bool) -> YokeHeard {
        YokeHeard {
            side,
            input,
            pressed,
            state: self.state(side),
        }
    }

    /// Takes what the link of `place` says at `now`, and gives what has come of it.
    pub(super) fn take(&mut self, place: Place, yoke: Yoke, now: Instant) -> Vec<YokeHeard> {
        let Yoke {
            side,
            input,
            change,
        } = yoke;
        let mut heard = self.lapse(now);
        let was_held = self.held(side, input) == Some(true);
        // Of an input that nobody has spoken of before, no more is known than that it is pressed.
        let source = self.0.entry((place, side, input)).or_insert(Source {
            ends: false,
            held: None,
        });
        match change {
            YokeChange::Listens { ends } => *source = Source { ends, held: None },
            YokeChange::Pressed if source.ends => source.held = Some(now),
            YokeChange::Pressed => {
                if !was_held {
                    heard.extend([true, false].map(|pressed| {
                        let mut press = self.heard(side, input, pressed);
                        *press.state.input(input) = Some(pressed);
                        press
                    }));
                }
                return heard;
            }
            YokeChange::Released => source.held = None,
            // One that is over comes back only with a new press.
            YokeChange::StillHeld => source.held = source.held.map(|_| now),
        }
        let is_held = self.held(side, input) == Some(true);
        if is_held != was_held {
            heard.push(self.heard(side, input, is_held));
        }
        heard
    }

    /// Ends the holds of which nothing was said for too long.
    pub(super) fn lapse(&mut self, now: Instant) -> Vec<YokeHeard> {
        self.end(|_, at| now.saturating_duration_since(at) > LAPSE)
    }

    /// Ends every hold, until the input is pressed again.
    pub(super) fn let_go(&mut self) -> Vec<YokeHeard> {
        self.end(|_, _| true)
    }

    /// Forgets the link of `place`, which is over.
    pub(super) fn leave(&mut self, place: Place) -> Vec<YokeHeard> {
        let mut heard = self.end(|from, _| from == place);
        self.0.retain(|(from, ..), _| *from != place);
        for heard in &mut heard {
            heard.state = self.state(heard.side);
        }
        heard
    }

    /// Ends the holds that `is_over` names by their place and the last word on them.
    fn end(&mut self, is_over: impl Fn(Place, Instant) -> bool) -> Vec<YokeHeard> {
        let mut ended = Vec::new();
        for ((place, side, input), source) in &mut self.0 {
            if source.held.is_some_and(|at| is_over(*place, at)) {
                source.held = None;
                ended.push((*side, *input));
            }
        }
        // Somebody else may still hold it, and two may have let go of it.
        ended.sort_unstable();
        ended.dedup();
        ended.retain(|(side, input)| self.held(*side, *input) != Some(true));
        let ended = ended.into_iter();
        ended
            .map(|(side, input)| self.heard(side, input, false))
            .collect()
    }
}
