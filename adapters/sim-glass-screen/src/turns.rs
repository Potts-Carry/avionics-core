// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which of several screens is drawn next.

/// How urgent it is to draw a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// Its picture is that of its frame, or there is none to draw.
    Nothing,
    /// It has a newer frame, and its picture may stand until its turn comes.
    Soon,
    /// It has a frame, and no picture that could stand meanwhile: there is none, or it has another size,
    /// or it is too old.
    Now,
}

/// Has the screens of a host take turns, so that it waits for one picture in a frame and not for all.
#[derive(Debug, Clone, Copy, Default)]
pub struct Turns {
    /// The place of the screen that was drawn last.
    last: Option<usize>,
}

impl Turns {
    /// Before the first picture. The first screen is the first in turn.
    #[must_use]
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// Which screens are drawn in this frame, given how urgent each is, always in the same order. All
    /// that cannot wait are; when there are none, it is the next in turn of those that can.
    pub fn take<const N: usize>(&mut self, due: [Due; N]) -> [bool; N] {
        let places = due.iter().enumerate();
        let of = |wanted: Due| {
            let found = places.clone().filter(move |(_, due)| **due == wanted);
            found.map(|(place, _)| place)
        };
        // First come those behind the last one, then it begins again at the front.
        let in_turn = |place: &usize| (self.last.is_some_and(|last| *place <= last), *place);
        let next = if due.contains(&Due::Now) {
            None
        } else {
            of(Due::Soon).min_by_key(in_turn)
        };
        let is_drawn = |place: usize| next == Some(place) || of(Due::Now).any(|now| now == place);
        let drawn = std::array::from_fn(is_drawn);
        self.last = next.or(of(Due::Now).max()).or(self.last);
        drawn
    }
}
