// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Two decks in one cockpit, one frame after the other. All orders are in `orders`.

mod orders;

use std::collections::HashSet;
use std::num::NonZeroU16;
use std::time::Duration;

use crate::holder::{
    ANEW_AFTER, BEAT, Does, FREE_AFTER, Holder, LONGEST_GAP, LOOKS_AGAIN, Other, Seen,
};

const FRAME: Duration = Duration::from_millis(20);
/// The second is the largest there is.
const PORTS: [u16; 2] = [48_100, u16::MAX];

fn port(index: usize) -> NonZeroU16 {
    NonZeroU16::new(PORTS[index]).unwrap()
}

fn holder(index: usize) -> Holder {
    Holder::new(port(index))
}

/// The variable and those who go by it, a frame at a time.
struct Cockpit {
    says: f64,
    decks: [Holder; 2],
    wants: [bool; 2],
}

impl Cockpit {
    fn new() -> Self {
        Self {
            says: 0.0,
            decks: [holder(0), holder(1)],
            wants: [true, false],
        }
    }

    /// The first has it, and the second does not want it yet.
    fn held() -> Self {
        let mut cockpit = Self::new();
        let mut frames = 0;
        while !cockpit.frame(FRAME)[0].holds {
            frames += 1;
            assert!(frames < 1_000);
        }
        cockpit
    }

    fn frame(&mut self, passed: Duration) -> [Does; 2] {
        [0, 1].map(|index| self.step(index, passed))
    }

    fn step(&mut self, index: usize, passed: Duration) -> Does {
        let does = self.decks[index].step(Seen {
            passed,
            says: Some(self.says),
            wants: self.wants[index],
        });
        if let Some(writes) = does.writes {
            self.says = writes;
        }
        does
    }

    /// Goes on for so long, says who has it at the end, and never finds two.
    fn go_on(&mut self, time: Duration) -> [bool; 2] {
        let mut last = [false; 2];
        for _ in 0..time.as_millis() / FRAME.as_millis() {
            last = self.frame(FRAME).map(|does| does.holds);
            assert_ne!(last, [true; 2]);
        }
        last
    }
}

const fn secs(secs: u64) -> Duration {
    Duration::from_secs(secs)
}

#[test]
fn a_free_cockpit_is_taken_after_a_wait_and_a_second_look() {
    let mut cockpit = Cockpit::new();
    let mut now = Duration::ZERO;
    let mut wrote = None;
    loop {
        let does = cockpit.frame(FRAME)[0];
        if does.writes.is_some() && wrote.is_none() {
            wrote = Some(now);
            assert!(!does.holds);
        }
        if does.holds {
            break;
        }
        now += FRAME;
        assert!(now < secs(10));
    }
    let wrote = wrote.unwrap();
    assert!(
        (FREE_AFTER..FREE_AFTER + 2 * FRAME).contains(&wrote),
        "{wrote:?}"
    );
    let looked = now - wrote;
    assert!(
        (LOOKS_AGAIN..LOOKS_AGAIN + 2 * FRAME).contains(&looked),
        "{looked:?}"
    );
}

#[test]
fn who_has_it_beats_twice_a_second_and_the_other_knows_of_it() {
    let mut cockpit = Cockpit::held();
    cockpit.wants = [true; 2];
    let mut marks = HashSet::new();
    let mut beats = 0;
    for _ in 0..500 {
        let [first, second] = cockpit.frame(FRAME);
        assert!(first.holds && !second.holds);
        assert_eq!(first.other, None);
        assert_eq!(second.other, Some(Other::Port(port(0))));
        assert_eq!(second.writes, None);
        beats += u32::from(first.writes.is_some());
        marks.extend(first.writes.map(f64::to_bits));
    }
    // In ten seconds.
    assert_eq!((beats, marks.len()), (20, 10));
    assert_eq!(BEAT, Duration::from_millis(500));
}

#[test]
fn a_stall_of_the_simulator_frees_nothing() {
    let mut cockpit = Cockpit::held();
    cockpit.wants = [true; 2];
    cockpit.go_on(secs(1));
    for order in [[0, 1], [1, 0]] {
        for _ in 0..20 {
            // Longer than was measured, with one frame in between.
            for index in order {
                assert_eq!(cockpit.step(index, secs(6)).holds, index == 0);
            }
        }
    }
    assert_eq!(cockpit.go_on(secs(10)), [true, false]);
}

#[test]
fn a_program_that_is_gone_frees_it() {
    let mut cockpit = Cockpit::held();
    cockpit.wants = [true; 2];
    cockpit.go_on(secs(1));
    let mut waited = Duration::ZERO;
    while !cockpit.step(1, FRAME).holds {
        waited += FRAME;
        assert!(waited < secs(10));
    }
    assert!(waited >= FREE_AFTER + LOOKS_AGAIN - BEAT, "{waited:?}");
    // It was only slow, and steps back at its first look, without a word.
    let late = cockpit.step(0, secs(6));
    assert_eq!((late.holds, late.writes), (false, None));
    assert_eq!(late.other, Some(Other::Port(port(1))));
    assert_eq!(cockpit.go_on(secs(10)), [false, true]);
}

#[test]
fn a_variable_that_a_new_flight_wipes_is_written_again_at_once() {
    let mut cockpit = Cockpit::held();
    cockpit.wants = [true; 2];
    for wiped in [0.0, -0.0] {
        cockpit.go_on(secs(2));
        cockpit.says = wiped;
        // The other looks first, and does not take it.
        let other = cockpit.step(1, FRAME);
        assert_eq!((other.writes, other.other), (None, None));
        let does = cockpit.step(0, FRAME);
        assert!(does.holds && does.writes.is_some());
    }
    assert_eq!(cockpit.go_on(secs(10)), [true, false]);
}

#[test]
fn who_stood_still_himself_takes_a_zero_for_a_loss() {
    for (gap, holds) in [(ANEW_AFTER - FRAME, true), (ANEW_AFTER, false)] {
        let mut cockpit = Cockpit::held();
        cockpit.says = 0.0;
        let does = cockpit.step(0, gap);
        assert_eq!((does.holds, does.writes.is_some()), (holds, holds));
        // He gets it again when nobody else has it.
        assert_eq!(cockpit.go_on(secs(6)), [true, false]);
    }
}

#[test]
fn it_is_given_back_only_after_letting_go() {
    let mut cockpit = Cockpit::held();
    cockpit.wants = [false, true];
    let lets_go = cockpit.step(0, FRAME);
    assert_eq!((lets_go.holds, lets_go.writes), (false, None));
    let gives = cockpit.step(0, FRAME);
    assert_eq!((gives.holds, gives.writes), (false, Some(0.0)));
    assert!(!gives.is_out);
    // A beat that was on its way comes after the zero, and then another zero after a while.
    let late = f64::from(PORTS[0]) * 10.0 + 3.0;
    cockpit.says = late;
    assert_eq!(cockpit.step(0, FRAME).writes, None);
    assert_eq!(cockpit.step(0, LONGEST_GAP).writes, Some(0.0));
    assert_eq!(cockpit.go_on(secs(6)), [false, true]);
    assert!(cockpit.step(0, FRAME).is_out);
    // What another has written in between is left as it is.
    cockpit.wants = [false, false];
    cockpit.step(1, FRAME);
    cockpit.says = f64::from(PORTS[0]) * 10.0;
    assert_eq!(cockpit.step(1, FRAME).writes, None);
}

#[test]
fn who_changes_his_mind_while_he_asks_gives_it_back() {
    let mut cockpit = Cockpit::new();
    while cockpit.frame(FRAME)[0].writes.is_none() {}
    cockpit.wants = [false; 2];
    assert_eq!(cockpit.go_on(secs(2)), [false; 2]);
    assert_eq!(cockpit.says, 0.0);
}

#[test]
fn a_variable_that_cannot_be_read_is_not_taken_and_not_lost() {
    let step = |deck: &mut Holder| {
        deck.step(Seen {
            passed: LONGEST_GAP,
            says: None,
            wants: true,
        })
    };
    let mut deck = holder(0);
    for _ in 0..100 {
        assert_eq!(step(&mut deck).writes, None);
    }
    let mut cockpit = Cockpit::held();
    for _ in 0..100 {
        assert!(step(&mut cockpit.decks[0]).holds);
    }
}

/// How often a deck looks after `gap` until it takes a cockpit that stood still for nearly long
/// enough before.
fn looks_after(gap: Duration) -> u32 {
    let mut cockpit = Cockpit::new();
    cockpit.says = f64::from(PORTS[1]) * 10.0;
    for _ in 0..12 {
        assert_eq!(cockpit.step(0, LONGEST_GAP).writes, None);
    }
    let mut looks = 1;
    let mut passed = gap;
    while cockpit.step(0, passed).writes.is_none() {
        passed = LONGEST_GAP;
        looks += 1;
        assert!(looks < 100);
    }
    looks
}

#[test]
fn who_stood_still_himself_waits_anew() {
    assert_eq!(looks_after(ANEW_AFTER - FRAME), 1);
    assert_eq!(looks_after(ANEW_AFTER), 13);
    assert_eq!(looks_after(secs(60)), 13);
}

#[test]
fn a_cockpit_that_is_free_has_no_other_in_it() {
    let mut cockpit = Cockpit::new();
    cockpit.wants = [false; 2];
    cockpit.says = f64::from(PORTS[1]) * 10.0;
    for _ in 0..12 {
        let does = cockpit.step(0, LONGEST_GAP);
        assert_eq!(does.other, Some(Other::Port(port(1))));
    }
    assert_eq!(cockpit.step(0, LONGEST_GAP).other, None);
}

#[test]
fn a_few_slow_frames_free_nothing() {
    let mut cockpit = Cockpit::new();
    let mut looks = 0;
    while cockpit.step(0, ANEW_AFTER - FRAME).writes.is_none() {
        looks += 1;
    }
    // Not after the five that make three seconds.
    assert_eq!(looks, 12);
}

/// A fraction, below zero, no port, one above the largest mark, and no number at all.
const NO_MARKS: [f64; 8] = [
    481_000.5,
    -481_000.0,
    7.0,
    655_360.0,
    1e300,
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
];

#[test]
fn what_is_no_mark_is_of_somebody_unknown() {
    for says in NO_MARKS {
        let mut cockpit = Cockpit::held();
        cockpit.says = says;
        for index in [0, 1] {
            let does = cockpit.step(index, FRAME);
            assert_eq!((does.holds, does.writes), (false, None), "{says}");
            assert_eq!(does.other, Some(Other::Unknown), "{says}");
        }
        // It is not written over before it has stood still as long as any other.
        let mut waited = Duration::ZERO;
        while cockpit.frame(FRAME)[0].writes.is_none() {
            assert_eq!(cockpit.says.to_bits(), says.to_bits());
            waited += FRAME;
            assert!(waited < secs(10), "{says}");
        }
        assert!(waited >= FREE_AFTER - 2 * FRAME, "{says} {waited:?}");
        assert_eq!(cockpit.go_on(secs(2)), [true, false]);
    }
}

#[test]
fn somebody_unknown_who_goes_on_writing_keeps_it() {
    let mut cockpit = Cockpit::held();
    cockpit.wants = [true; 2];
    for says in NO_MARKS.into_iter().cycle().take(40) {
        cockpit.says = says;
        assert_eq!(cockpit.go_on(secs(2)), [false; 2]);
        assert_eq!(cockpit.says.to_bits(), says.to_bits());
    }
}
