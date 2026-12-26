// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The number of a run of the simulator.

use std::num::NonZeroU64;

/// The dataref under which the plugin offers the number, for the link that reads the sensors. It is 0
/// where there is none.
pub const RUN: &str = "avionics/cockpit/run";

/// X-Plane sends its datarefs as numbers that are exact up to here.
pub const LARGEST_RUN: u64 = 0xFF_FFFF;

/// A number for a run, made of `seed`, which should be another one for every run.
#[must_use]
pub const fn run_of(seed: u64) -> NonZeroU64 {
    // All bits of the seed count, also when only the high ones differ.
    let folded = seed ^ (seed >> 24) ^ (seed >> 48);
    match NonZeroU64::new(folded & LARGEST_RUN) {
        Some(run) => run,
        None => NonZeroU64::MIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_survives_the_way_as_a_short_number_and_is_never_0() {
        for seed in [
            0,
            1,
            1 << 24,
            1 << 63,
            u64::MAX,
            0xFF_FFFF,
            0x0123_4567_89AB_CDEF,
        ] {
            let run = run_of(seed).get();
            assert!((1..=LARGEST_RUN).contains(&run));
            assert_eq!(run as f32 as u64, run);
        }
        assert_ne!(run_of(1 << 30), run_of(1 << 31));
        assert_ne!(run_of(1 << 60), run_of(1 << 61));
    }
}
