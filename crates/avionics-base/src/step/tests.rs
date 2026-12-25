// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use core::time::Duration;
use std::vec::Vec;

use super::*;
use crate::readings::{Degrees, Kind, Message, Range, Reading, State, Told, Unit, UnitKind};
use crate::time::{STEP, Time};

const fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn at(millis: u64) -> Time {
    Time::START.after(ms(millis))
}

/// A body of one value, which may be as old as an attitude.
#[derive(Debug, Clone, Copy, PartialEq)]
struct One(Reading<Degrees>);

impl Told for One {
    const KIND: Kind = Kind::Attitude;

    fn outdated(self, state: State) -> Self {
        Self(self.0.outdated(state))
    }
}

impl One {
    fn value(self) -> Option<f64> {
        self.0.valid().map(|Degrees(value)| value)
    }
}

/// What unit `number` measures `at` so many milliseconds; nothing without a `value`.
fn told(number: u8, millis: u64, value: Option<f64>) -> Message<One> {
    let range = Range::new(-1e9, 1e9).expect("a range");
    let reading = value.map_or(Reading::no_data(), |value| Reading::measured(value, range));
    Message::measured(at(millis), UnitKind::Attitude, number, One(reading))
}

/// A clock that was last ticked at `millis`.
fn ticked(millis: u64) -> Clock {
    let mut clock = Clock::new();
    clock.tick(at(millis)).expect("the first step");
    clock
}

#[test]
fn a_step_that_does_not_go_on_is_an_error_and_changes_nothing() {
    let mut clock = ticked(100);
    let before = clock.clone();
    for millis in [100, 80, 0] {
        let (now, last) = (at(millis), at(100));
        assert_eq!(clock.tick(now), Err(StepError { now, last }));
        assert_eq!(clock, before);
    }
    let tick = clock.tick(at(120)).expect("the next step");
    assert_eq!((tick.now(), tick.since_last()), (at(120), Some(STEP)));
}

#[test]
fn a_step_after_another_time_than_the_constant_is_a_gap() {
    let gap = |millis| ticked(100).tick(at(millis)).expect("a later step").is_gap();
    assert!(!gap(120));
    assert!(gap(119) && gap(121) && gap(5_000));
    assert!(Clock::new().tick(Time::START).expect("the first").is_gap());
}

#[test]
fn an_earlier_step_after_a_rewind_is_none_that_goes_back() {
    let mut clock = ticked(40_000);
    let kept = clock.clone();
    clock.tick(at(100_000)).expect("a later step");
    clock = kept;
    let tick = clock.tick(at(40_020)).expect("it goes on from there");
    assert!(!tick.is_gap());
}

#[test]
fn a_condition_has_not_held_over_a_gap_and_a_timer_has_gone_on() {
    let (mut clock, mut held, mut timer) = (Clock::new(), Held::new(), Timer::new());
    let mut step = |millis, holds| {
        let tick = clock.tick(at(millis)).expect("a later step");
        (held.step(&tick, holds), timer.step(&tick, true))
    };
    assert_eq!(step(0, true), (Some(ms(0)), ms(0)));
    assert_eq!(step(20, true), (Some(ms(20)), ms(20)));
    assert_eq!(step(40, false), (None, ms(40)));
    assert_eq!(step(60, true), (Some(ms(0)), ms(60)));
    assert_eq!(step(80, true), (Some(ms(20)), ms(80)));
    assert_eq!(step(5_000, true), (Some(ms(0)), ms(5_000)));
    assert_eq!(step(5_020, true), (Some(ms(20)), ms(5_020)));
}

#[test]
fn slower_work_is_due_once_a_period() {
    let (mut clock, mut timer) = (ticked(0), Timer::new());
    let mut due = Vec::new();
    for millis in (20..=200).step_by(20).chain([900, 920]) {
        let tick = clock.tick(at(millis)).expect("a later step");
        if timer.is_due(&tick, ms(60)) {
            due.push(millis);
        }
    }
    assert_eq!(due, [60, 120, 180, 900]);
}

/// The rates at steps of 20 ms, each with what is said there.
fn rates(rate: &mut Rate, messages: &[Message<One>]) -> Vec<Option<f64>> {
    let mut clock = Clock::new();
    let steps = messages.iter().zip(0..);
    steps
        .map(|(message, step)| {
            let tick = clock.tick(at(step * 20)).expect("a later step");
            rate.step(&tick, message, One::value)
        })
        .collect()
}

#[test]
fn a_rate_goes_by_the_time_between_two_measurements() {
    let said = [
        told(1, 0, Some(1.0)),
        told(1, 0, Some(1.0)),
        told(1, 25, Some(2.0)),
        told(1, 25, Some(2.0)),
    ];
    let known = Some(40.0);
    assert_eq!(rates(&mut Rate::new(), &said), [None, None, known, known]);
}

#[test]
fn a_rate_begins_anew_with_another_unit_and_after_a_missing_value() {
    let said = [
        told(1, 0, Some(1.0)),
        told(2, 20, Some(3.0)),
        told(2, 40, Some(3.0)),
        told(2, 60, None),
        told(2, 80, Some(5.0)),
        told(2, 70, Some(4.0)),
    ];
    let wanted = [None, None, Some(0.0), None, None, None];
    assert_eq!(rates(&mut Rate::new(), &said), wanted);
}

#[test]
fn an_angle_goes_the_shorter_way() {
    let said = [told(1, 0, Some(359.0)), told(1, 20, Some(1.0))];
    let turned = rates(&mut Rate::of_angle(), &said)[1].expect("a rate");
    assert!((turned - 100.0).abs() < 1e-9, "{turned}");
}

#[test]
fn a_rate_is_not_known_over_a_gap_nor_longer_than_its_measurement() {
    let mut rate = Rate::new();
    let mut clock = Clock::new();
    let mut step = |millis, message: &Message<One>| {
        let tick = clock.tick(at(millis)).expect("a later step");
        rate.step(&tick, message, One::value)
    };
    assert_eq!(step(0, &told(1, 0, Some(0.0))), None);
    assert_eq!(step(20, &told(1, 20, Some(1.0))), Some(50.0));
    assert_eq!(step(120, &told(1, 120, Some(2.0))), None, "a gap");
    let last = told(1, 140, Some(3.0));
    assert_eq!(step(140, &last), Some(50.0));
    let old = ms(140) + Kind::Attitude.limits().no_data_after;
    for millis in (160..500).step_by(20) {
        let wanted = (ms(millis) <= old).then_some(50.0);
        assert_eq!(step(millis, &last), wanted, "{millis}");
    }
}

/// A new measurement comes just before the old one would be too old, though the two lie
/// farther apart than that.
#[test]
fn two_measurements_too_far_apart_give_no_rate() {
    let first = told(1, 0, Some(0.0));
    let mut said = [first; 14];
    said[13] = told(1, 260, Some(9.0));
    assert_eq!(rates(&mut Rate::new(), &said)[13], None);
}

/// A sum of 100 after steps of 20 ms up to `millis`, for which `said` tells the rate.
fn summed(sum: &mut Sum, millis: u64, flows: bool, said: impl Fn(u64) -> Message<One>) {
    let mut clock = Clock::new();
    for now in (0..=millis).step_by(20) {
        let tick = clock.tick(at(now)).expect("a later step");
        sum.step(&tick, flows, &said(now), One::value);
    }
}

#[test]
fn a_sum_goes_on_for_two_seconds_and_is_lost_then_until_it_is_set() {
    let stops = |now| told(1, now, (now <= 1_000).then_some(-10.0));
    let left = |millis| {
        let mut sum = Sum::kept(Some(100.0));
        summed(&mut sum, millis, true, stops);
        sum.total()
    };
    assert!((left(3_000).expect("still known") - 70.0).abs() < 1e-9);
    assert_eq!(left(3_020), None);

    let mut sum = Sum::kept(left(3_020));
    summed(&mut sum, 1_000, true, |now| told(1, now, Some(-10.0)));
    assert_eq!(sum.total(), None, "it stays lost without power");
    sum.set(50.0);
    summed(&mut sum, 1_000, true, |now| told(1, now, Some(-10.0)));
    assert!((sum.total().expect("set") - 40.0).abs() < 1e-9);
}

#[test]
fn nothing_is_missed_before_the_first_measurement_or_while_nothing_flows() {
    let silent = |now| told(1, now, None);
    let mut sum = Sum::kept(Some(100.0));
    summed(&mut sum, 10_000, true, silent);
    assert_eq!(sum.total(), Some(100.0));

    let mut clock = Clock::new();
    for now in (0..=10_000).step_by(20) {
        let tick = clock.tick(at(now)).expect("a later step");
        let said = told(1, now, (now == 0).then_some(-10.0));
        sum.step(&tick, now == 0, &said, One::value);
    }
    assert_eq!(sum.total(), Some(100.0));
}

#[test]
fn a_sum_goes_on_over_a_short_gap_and_not_over_a_long_one() {
    for (gap, left) in [(1_500, Some(85.0)), (2_500, None)] {
        let mut sum = Sum::kept(Some(100.0));
        let mut clock = Clock::new();
        for now in [0, gap] {
            let tick = clock.tick(at(now)).expect("a later step");
            sum.step(&tick, true, &told(1, now, Some(-10.0)), One::value);
        }
        assert_eq!(sum.total(), left, "{gap}");
    }
}

#[test]
fn what_was_measured_before_an_event_is_not_let_in() {
    let (mut events, mut gate) = (Events::new(), Gate::new());
    let before = HandedOver::new(events.last(), told(1, 960, Some(1.0)));
    assert!(gate.take(before).is_ok());
    let unit = Unit {
        kind: UnitKind::Attitude,
        number: 1,
    };
    // By its age alone it would look new 40 ms later.
    let back = events.happen(at(1_000), Of::Unit(unit), Happening::PowerOn);
    assert_eq!(gate.hear(&back), Ok(()));
    let refused = OtherNumber {
        under: EventNumber::NONE,
        last: back.number,
    };
    assert_eq!(gate.take(before), Err(refused));
    let new = HandedOver::new(events.last(), told(1, 1_000, Some(1.0)));
    assert!(gate.take(new).is_ok());
}

#[test]
fn a_rewind_puts_the_gate_back_and_not_the_numbers() {
    let (mut events, mut gate) = (Events::new(), Gate::new());
    let kept = gate.clone();
    let on = events.happen(at(50_000), Of::Deck, Happening::PowerOn);
    gate.hear(&on).expect("a new event");
    let late = HandedOver::new(events.last(), told(1, 100_000, Some(1.0)));

    gate = kept;
    let rewind = events.happen(at(40_000), Of::Deck, Happening::Rewind);
    assert!(rewind.number > on.number);
    gate.hear(&rewind).expect("a new event");
    assert!(gate.take(late).is_err());
    assert!(gate.hear(&on).is_err(), "an old event");
}

/// Of a pacer that is given frames of `millis`, the steps of each.
fn frames(millis: u64, count: usize) -> Vec<Vec<Time>> {
    let mut pacer = Pacer::new(0);
    let frames = core::iter::repeat_n(ms(millis), count);
    frames.map(|frame| pacer.frame(frame).collect()).collect()
}

#[test]
fn a_frame_has_as_many_steps_as_are_due() {
    assert_eq!(frames(10, 3), [[].to_vec(), [at(20)].to_vec(), [].to_vec()]);
    assert_eq!(frames(50, 2)[1], [at(60), at(80), at(100)]);
    let ten: Vec<Time> = (1..=10).map(|step| at(step * 20)).collect();
    assert_eq!(frames(200, 1)[0], ten);
    assert_eq!(frames(220, 1)[0], [at(220)], "an eleventh is one gap");
}

/// Every step gets the newest measurement that is for it. The sensors measure at the end of
/// each frame and must not seem to be ahead of the clock.
#[test]
fn a_long_frame_does_not_make_a_sound_sensor_fail() {
    for millis in [60, 200] {
        let mut pacer = Pacer::new(0);
        let mut known = told(1, 0, Some(1.0));
        for frame in 1..=5 {
            let new = told(1, frame * millis, Some(1.0));
            for now in pacer.frame(ms(millis)) {
                if Pacer::is_for(now, new.at()) {
                    known = new;
                }
                let state = known.read_at(now).0.state();
                assert_eq!(state, State::Valid, "{millis} {now:?}");
            }
            assert_eq!(known, new, "the last step of a frame has its measurement");
        }
    }
}

#[test]
fn at_four_frames_in_a_second_nothing_is_seen_to_hold() {
    let (mut clock, mut held) = (Clock::new(), Held::new());
    let steps: Vec<Time> = frames(250, 40).concat();
    assert_eq!(steps.len(), 40);
    for now in steps {
        let tick = clock.tick(now).expect("a later step");
        assert!(tick.is_gap());
        assert_eq!(held.step(&tick, true), Some(Duration::ZERO));
    }
}

#[test]
fn the_clock_of_a_simulator_that_goes_back_is_an_event() {
    let (mut pacer, mut events) = (Pacer::new(5_000), Events::new());
    assert_eq!(pacer.time_of(25_000), Some(at(20)));
    assert_eq!(pacer.time_of(4_999), None);
    for _ in pacer.frame(ms(100)) {}
    let set = pacer.set_clock(1_000, &mut events);
    assert_eq!((set.at, set.what), (at(100), Happening::ClockSet));
    assert_eq!(events.last(), set.number);
    assert_eq!(pacer.time_of(1_000), Some(at(100)));
    assert_eq!(pacer.time_of(21_000), Some(at(120)));
}
