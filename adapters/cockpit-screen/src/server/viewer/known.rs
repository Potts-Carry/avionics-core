// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is known of the cockpit at a place.

use std::collections::VecDeque;
use std::num::NonZeroU64;

use cockpit_link::{CockpitGreeting, FromCockpit, Power};

use crate::Cockpit;

/// Of so many pictures on their way is it noted which they were.
const ON_THE_WAY: usize = 64;

/// What the cockpit has said last, and the pictures it has not shown yet.
#[derive(Debug)]
pub(super) struct Known {
    cockpit: Cockpit,
    /// The pictures on their way: the number in this link, and the deck's.
    sent: VecDeque<(NonZeroU64, u64)>,
}

impl Known {
    pub(super) const fn new(greeting: &CockpitGreeting) -> Self {
        Self {
            cockpit: Cockpit {
                wants: greeting.size,
                run: greeting.run,
                power: Power::Unknown,
                paused: false,
                brightness: None,
                shown: None,
            },
            sent: VecDeque::new(),
        }
    }

    pub(super) const fn cockpit(&self) -> Cockpit {
        self.cockpit
    }

    pub(super) fn note(&mut self, message: FromCockpit) {
        let cockpit = &mut self.cockpit;
        match message {
            FromCockpit::Paused(paused) => cockpit.paused = paused,
            FromCockpit::Power(power) => cockpit.power = power,
            FromCockpit::Brightness(level) => cockpit.brightness = Some(level),
            FromCockpit::Shown(number) => {
                // Those before it were passed over, and one that has gone dark is not here.
                let arrived = self.sent.iter().rposition(|(sent, _)| *sent == number);
                if let Some(arrived) = arrived {
                    let shown = self.sent.drain(..=arrived).next_back();
                    cockpit.shown = shown.map(|(_, deck)| deck);
                }
            }
            _ => {}
        }
    }

    /// The picture `number` is on its way, which is `deck` for the deck.
    pub(super) fn send(&mut self, number: NonZeroU64, deck: u64) {
        if self.sent.len() >= ON_THE_WAY {
            self.sent.pop_front();
        }
        self.sent.push_back((number, deck));
    }

    pub(super) fn go_dark(&mut self) {
        self.sent.clear();
        self.cockpit.shown = None;
    }
}
