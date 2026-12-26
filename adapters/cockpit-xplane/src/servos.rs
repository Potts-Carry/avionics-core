// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The autopilot's servos, when the program that drives them is killed.
//!
//! The deck engages X-Plane's servos from outside, and lets go of them when it ends. One
//! that is killed cannot: X-Plane would hold the last deflection for as long as it flies.

use std::time::{Duration, Instant};

/// X-Plane's switch that gives the servos to somebody else than its own autopilot.
pub const OVERRIDE: &str = "sim/operation/override/override_autopilot";
/// How far the servos deflect the controls: roll and pitch.
pub const DEFLECTIONS: [&str; 2] = [
    "sim/joystick/servo_roll_ratio",
    "sim/joystick/servo_pitch_ratio",
];

/// Servos that nobody has moved for this long are left behind. The deck moves them with
/// every frame.
const LEFT_BEHIND: Duration = Duration::from_secs(2);
/// X-Plane may stand still for longer than that, and nobody can move them then. So they are
/// also to have stood for as many frames.
const FRAMES: u32 = 30;

/// Watches over the servos, and tells when they are to be let go of.
///
/// Others than this deck may drive them too. They are left alone: the deck has to have been there
/// while the servos were engaged, and be gone. Should it fly on without its link, it moves the
/// servos, and would engage them again with the next frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Watch {
    /// The deck was there while the servos were engaged.
    ours: bool,
    stood: Option<Stood>,
}

/// Servos that have stood still.
#[derive(Debug, Clone, Copy)]
struct Stood {
    at: [f32; 2],
    since: Instant,
    frames: u32,
}

impl Watch {
    /// Looks at the servos in a frame at `now`, and says whether they are to be let go of.
    /// `deflections` are none while they are not engaged; `live` tells whether the deck is
    /// there.
    pub fn look(&mut self, now: Instant, live: bool, deflections: Option<[f32; 2]>) -> bool {
        let Some(at) = deflections else {
            *self = Self::default();
            return false;
        };
        self.ours |= live;
        let fresh = Stood {
            at,
            since: now,
            frames: 0,
        };
        let mut stood = self.stood.filter(|stood| stood.at == at).unwrap_or(fresh);
        stood.frames = stood.frames.saturating_add(1);
        self.stood = Some(stood);
        let long = now.saturating_duration_since(stood.since) >= LEFT_BEHIND;
        self.ours && !live && long && stood.frames >= FRAMES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(20);
    const STILL: Option<[f32; 2]> = Some([0.1, -0.2]);

    /// The frame, of so many, after which the servos are let go of.
    fn let_go(watch: &mut Watch, from: Instant, frame: Duration, live: bool) -> Option<u32> {
        (1..=500).find(|count| watch.look(from + frame * *count, live, STILL))
    }

    #[test]
    fn servos_of_a_killed_program_are_let_go_of() {
        let start = Instant::now();
        let mut watch = Watch::default();
        assert_eq!(let_go(&mut watch, start, FRAME, true), None, "it is there");
        let gone = start + FRAME * 501;
        // They had stood for long when the deck went.
        assert!(watch.look(gone, false, STILL));
        assert!(!watch.look(gone + FRAME, false, None), "they are off");
        // Who engages them now is somebody else.
        assert_eq!(let_go(&mut watch, gone + FRAME, FRAME, false), None);
    }

    #[test]
    fn servos_that_somebody_moves_are_left_alone() {
        let start = Instant::now();
        let mut watch = Watch::default();
        assert!(!watch.look(start, true, STILL));
        for count in 1..500_u16 {
            let at = Some([f32::from(count) / 1e4, 0.0]);
            assert!(!watch.look(start + FRAME * u32::from(count), false, at));
        }
    }

    #[test]
    fn servos_of_others_are_left_alone() {
        let mut watch = Watch::default();
        assert_eq!(let_go(&mut watch, Instant::now(), FRAME, false), None);
    }

    #[test]
    fn a_simulator_that_stood_still_gives_the_deck_time() {
        let start = Instant::now();
        let mut watch = Watch::default();
        assert!(!watch.look(start, true, STILL));
        let long = Duration::from_secs(5);
        assert_eq!(let_go(&mut watch, start, long, false), Some(FRAMES - 1));
    }
}
