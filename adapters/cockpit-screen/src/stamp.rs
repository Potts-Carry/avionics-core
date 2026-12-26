// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Instants that the logs of two programs have in common.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// An instant as the logs of the deck and of the plugin write it: the milliseconds since the
/// beginning of 1970, UTC, with three decimals. Both programs run on the same computer and so have
/// the same clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp(pub SystemTime);

impl Stamp {
    /// This instant.
    #[must_use]
    pub fn now() -> Self {
        Self(SystemTime::now())
    }
}

impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let since = self.0.duration_since(UNIX_EPOCH).unwrap_or_default();
        write!(
            f,
            "{}.{:03}",
            since.as_millis(),
            since.subsec_micros() % 1_000
        )
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn it_is_written_in_milliseconds() {
        let at = |micros| Stamp(UNIX_EPOCH + Duration::from_micros(micros)).to_string();
        assert_eq!(at(1_766_710_637_123_045), "1766710637123.045");
        assert_eq!(at(999), "0.999");
    }
}
