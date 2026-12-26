// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How long the simulator's frame spends on the screens.

use std::fmt;
use std::time::Duration;

/// Times of the same piece of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    count: u32,
    total: Duration,
    longest: Duration,
    /// How many took over a millisecond.
    long: u32,
}

impl Tally {
    /// Counts one more that took `spent`.
    pub fn add(&mut self, spent: Duration) {
        self.count = self.count.saturating_add(1);
        self.total = self.total.saturating_add(spent);
        self.longest = self.longest.max(spent);
        if spent > Duration::from_millis(1) {
            self.long = self.long.saturating_add(1);
        }
    }

    /// How many there were.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.count
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mean = self.total.checked_div(self.count).unwrap_or_default();
        let ms = |spent: Duration| spent.as_secs_f64() * 1_000.0;
        write!(
            f,
            "{} times, {:.3} ms on average, {:.3} ms at most, {} over 1 ms",
            self.count,
            ms(mean),
            ms(self.longest),
            self.long
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_long_things_took() {
        let mut tally = Tally::default();
        assert!(tally.to_string().starts_with("0 times, 0.000 ms"));
        tally.add(Duration::from_micros(500));
        tally.add(Duration::from_micros(1_500));
        assert_eq!(tally.count(), 2);
        let said = "2 times, 1.000 ms on average, 1.500 ms at most, 1 over 1 ms";
        assert_eq!(tally.to_string(), said);
    }
}
