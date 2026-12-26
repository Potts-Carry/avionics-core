// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How long a silence is taken for a standstill.

use std::time::{Duration, Instant};

use crate::Frames;

/// Whether a simulator stands still so many `millis` after its last frame, which was one of a flight.
fn stands_still(millis: u64, flies_on: bool) -> bool {
    let began = Instant::now();
    let mut frames = Frames::default();
    frames.hear(began, true);
    frames.stand_still(began + Duration::from_millis(millis), flies_on)
}

#[test]
fn a_late_frame_is_no_standstill() {
    assert!(!stands_still(0, false));
    assert!(!stands_still(700, false));
    assert!(stands_still(701, false));
}

/// Another simulator took up to 18 seconds to load a flight.
#[test]
fn a_simulator_that_loads_a_flight_is_waited_for() {
    assert!(stands_still(18_000, false));
    assert!(stands_still(19_999, false));
    assert!(!stands_still(20_000, false), "it hangs");
}

/// Its frames get lost, and its clock goes on.
#[test]
fn a_simulator_that_flies_on_without_frames_is_not_waited_for_as_long() {
    assert!(stands_still(4_999, true));
    assert!(!stands_still(5_000, true));
}

#[test]
fn only_a_flight_can_stand_still() {
    let began = Instant::now();
    let after = |millis| began + Duration::from_millis(millis);
    let mut frames = Frames::default();
    assert!(
        !frames.stand_still(after(1_000), false),
        "nothing ever came"
    );
    frames.hear(began, false);
    assert!(!frames.stand_still(after(1_000), false), "the menus");
    // In the menus after a flight the frames go on.
    frames.hear(after(1_000), true);
    frames.hear(after(2_000), false);
    assert!(!frames.stand_still(after(2_500), false));
}
