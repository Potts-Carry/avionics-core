// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! When a key was pressed and when the pictures after it were on the display, for whoever measures
//! how long a deck takes to answer. The settings ask for it; otherwise nothing is written.

use std::cell::Cell;
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use cockpit_screen::Stamp;
use cockpit_xplane::Bezel;

use crate::plugin::Log;

/// The pictures that come this long after a key are told of.
const FOLLOWS: Duration = Duration::from_secs(1);

/// A picture that is new on the screen.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fresh {
    pub(crate) number: NonZeroU64,
    /// When all of it had come. Of one in a texture this is not known.
    pub(crate) came: Option<Instant>,
}

/// Tells the log of instants, if that is wanted.
#[derive(Debug)]
pub(crate) struct Instants {
    log: Log,
    wanted: bool,
    /// When a key was pressed last.
    pressed: Cell<Option<Instant>>,
}

impl Instants {
    pub(crate) const fn new(log: Log, wanted: bool) -> Self {
        Self {
            log,
            wanted,
            pressed: Cell::new(None),
        }
    }

    /// The key `name` was `seen` at that instant, and has just been given to the link.
    pub(crate) fn key(&self, name: &str, seen: Stamp) {
        if self.wanted {
            let passed_on = Stamp::now();
            self.pressed.set(Some(Instant::now()));
            self.log.line(&format!("instant {seen} key {name} seen"));
            let line = format!("instant {passed_on} key {name} passed on");
            self.log.line(&line);
        }
    }

    /// The command `name` of the yoke `does` something. The number of the frame shows whether two
    /// commands of one hand come in the same.
    pub(crate) fn yoke(&self, name: &str, does: &str, frame: u32) {
        if self.wanted {
            let line = format!(
                "instant {} yoke {name} {does} in frame {frame}",
                Stamp::now()
            );
            self.log.line(&line);
        }
    }

    /// The picture is drawn for the first time.
    pub(crate) fn drawn(&self, bezel: Bezel, Fresh { number, came }: Fresh) {
        let pressed = self.pressed.get();
        if !pressed.is_some_and(|at| at.elapsed() < FOLLOWS) {
            return;
        }
        let drawn = Stamp::now();
        let came = came.and_then(|at| SystemTime::now().checked_sub(at.elapsed()));
        if let Some(came) = came.map(Stamp) {
            let line = format!("instant {came} picture {number} came for the {bezel}");
            self.log.line(&line);
        }
        let line = format!("instant {drawn} picture {number} drawn on the {bezel}");
        self.log.line(&line);
    }
}
