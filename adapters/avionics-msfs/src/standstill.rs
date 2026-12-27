// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether a simulator that is silent only stands still.

use std::time::{Duration, Instant};

/// The simulator's time goes on with its frames alone. While it draws none, as when it loads
/// scenery or the computer is busy, the flight stands still, and no sensor has failed. This
/// is how long after a frame of a flight a silence is taken for that, while the connection is
/// there. Another simulator took up to 18 seconds to load a flight, and 6 for another weather.
pub const STANDS_STILL: Duration = Duration::from_secs(20);
/// So long if its clock is seen to go on meanwhile: only its frames do not come then.
pub const FLIES_ON: Duration = Duration::from_secs(5);
/// A silence as short as this is only a late frame.
pub const LATE: Duration = Duration::from_millis(700);

/// When the last frames of one connection came.
#[derive(Debug, Clone, Copy, Default)]
pub struct Frames {
    /// The last one, of a flight or of the menus.
    any: Option<Instant>,
    /// The last one of a flight.
    flown: Option<Instant>,
}

impl Frames {
    /// Takes a frame that came at `now`. Those of the menus are not `of_a_flight`.
    pub const fn hear(&mut self, now: Instant, of_a_flight: bool) {
        self.any = Some(now);
        if of_a_flight {
            self.flown = Some(now);
        }
    }

    /// Until when a silence is taken for a standstill, if a flight has been heard of.
    #[must_use]
    pub fn still_until(&self, flies_on: bool) -> Option<Instant> {
        let longest = if flies_on { FLIES_ON } else { STANDS_STILL };
        self.flown.map(|flown| flown + longest)
    }

    /// Whether a flight went on a moment ago, and now no frame comes. In the menus the frames go
    /// on. Other answers may come all the while and mean nothing: the simulator sends what it
    /// was asked for once a second through a standstill too. By such an answer its clock may be seen to
    /// go on: then it `flies_on`.
    #[must_use]
    pub fn stand_still(&self, now: Instant, flies_on: bool) -> bool {
        let since = |then| now.saturating_duration_since(then);
        let flown = self.still_until(flies_on).is_some_and(|until| now < until);
        flown && self.any.is_some_and(|any| since(any) > LATE)
    }
}
