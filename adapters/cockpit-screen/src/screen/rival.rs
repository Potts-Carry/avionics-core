// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether another screen wants the same place.
//!
//! The deck gives a place to whoever of the same run called last. So it finds its screen again after a
//! link that broke on one side only. But two screens for one place would then take it from each
//! other with every call.

use std::time::Duration;

use cockpit_link::Reason;

use crate::CockpitError;

/// Two screens that call in turn have the place for less than this, also when the deck answers late.
const SHORT: Duration = Duration::from_secs(30);

/// How often in a row the place was taken away.
#[derive(Debug, Default)]
pub(super) struct Rival {
    taken: u8,
}

impl Rival {
    /// Takes that a link has ended with `error`, `lasted` after its call. `true` when this screen is
    /// to leave the place to another one.
    ///
    /// Once is not enough: when a busy deck answers two calls of one screen in the wrong order, the
    /// older one, which nobody holds any more, takes the place of the newer.
    pub(super) fn has_won(&mut self, error: &CockpitError, lasted: Duration) -> bool {
        self.taken = match error {
            CockpitError::Closed(Reason::Replaced) if lasted < SHORT => {
                self.taken.saturating_add(1)
            }
            CockpitError::Closed(Reason::Replaced) => 1,
            _ => 0,
        };
        self.taken >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLACED: CockpitError = CockpitError::Closed(Reason::Replaced);
    const BRIEF: Duration = Duration::from_secs(1);

    #[test]
    fn once_is_no_rival_and_twice_in_a_row_is() {
        let mut rival = Rival::default();
        assert!(!rival.has_won(&REPLACED, BRIEF));
        assert!(rival.has_won(&REPLACED, SHORT - BRIEF));
    }

    #[test]
    fn what_happened_long_ago_does_not_count() {
        let mut rival = Rival::default();
        for _ in 0..3 {
            assert!(!rival.has_won(&REPLACED, SHORT));
        }
        assert!(rival.has_won(&REPLACED, BRIEF));
    }

    #[test]
    fn a_deck_that_ends_in_between_begins_anew() {
        let mut rival = Rival::default();
        for _ in 0..3 {
            assert!(!rival.has_won(&REPLACED, BRIEF));
            assert!(!rival.has_won(&CockpitError::Closed(Reason::Ends), BRIEF));
        }
    }
}
