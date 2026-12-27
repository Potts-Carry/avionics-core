// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Who has been let in.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::{Code, Token};

/// So many wrong codes one after the other are taken before a [`PAUSE`].
pub const WRONG_CODES: u32 = 5;
/// How long no code is looked at after [`WRONG_CODES`] wrong ones.
pub const PAUSE: Duration = Duration::from_secs(60);
/// So many devices are known at a time. The one that was paired first is forgotten for another.
pub const MOST_PAIRED: usize = 32;

/// What comes of a code that a device has given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// It is the right one. With this the device is let in from now on.
    Paired(Token),
    /// It is a wrong one.
    Wrong,
    /// It was not looked at, and none will be for so long.
    Paused(Duration),
    /// The deck has no code, so no device can be paired.
    Closed,
}

/// The code of a deck, and the devices that have given it.
#[derive(Debug)]
pub struct Pairing {
    code: Option<Code>,
    /// The one that was paired first is in front.
    paired: VecDeque<Token>,
    wrong: u32,
    paused_until: Option<Instant>,
    is_code_wanted: bool,
}

impl Pairing {
    /// Lets in whoever gives `code`. Without one it lets in nobody.
    #[must_use]
    pub const fn new(code: Option<Code>) -> Self {
        Self {
            code,
            paired: VecDeque::new(),
            wrong: 0,
            paused_until: None,
            is_code_wanted: false,
        }
    }

    /// The code, for the deck's own computer to show.
    #[must_use]
    pub const fn code(&self) -> Option<Code> {
        self.code
    }

    /// Whether a device with this token is paired. No pause changes that.
    #[must_use]
    pub fn is_paired(&self, token: &str) -> bool {
        self.paired.iter().any(|paired| paired.is(token))
    }

    /// How many devices are paired.
    #[must_use]
    pub fn count(&self) -> usize {
        self.paired.len()
    }

    /// Notes that somebody at a device needs to see the code.
    pub const fn want_code(&mut self) {
        self.is_code_wanted = true;
    }

    /// Whether a device has needed the code since this was last asked.
    pub const fn take_code_wanted(&mut self) -> bool {
        std::mem::replace(&mut self.is_code_wanted, false)
    }

    /// What comes of a code that a device has given `now`.
    pub fn offer(&mut self, typed: &str, now: Instant) -> Answer {
        let Some(code) = self.code else {
            return Answer::Closed;
        };
        let left = self
            .paused_until
            .map(|until| until.saturating_duration_since(now));
        if let Some(left) = left.filter(|left| !left.is_zero()) {
            return Answer::Paused(left);
        }
        self.paused_until = None;
        if !code.is(typed) {
            self.wrong = self.wrong.saturating_add(1);
            if self.wrong >= WRONG_CODES {
                self.wrong = 0;
                self.paused_until = now.checked_add(PAUSE);
            }
            return Answer::Wrong;
        }
        self.wrong = 0;
        // Without random bytes there is nothing to know the device by.
        let Ok(token) = Token::new() else {
            return Answer::Closed;
        };
        if self.paired.len() >= MOST_PAIRED {
            self.paired.pop_front();
        }
        self.paired.push_back(token.clone());
        Answer::Paired(token)
    }
}

#[cfg(test)]
mod tests;
