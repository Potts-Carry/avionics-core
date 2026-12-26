// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use core::time::Duration;

use avionics_base::readings::Knots;
use avionics_base::step::{Clock, Tick};
use avionics_base::time::{STEP, Time};

use super::*;

const ZERO: Duration = Duration::ZERO;

const fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// Gives the steps of a part, one after the other.
struct Steps {
    clock: Clock,
    now: Time,
}

impl Steps {
    /// Behind the first step, so that the next one is no gap.
    fn begun() -> Self {
        let mut clock = Clock::new();
        clock.tick(Time::START).expect("the first step");
        let now = Time::START;
        Self { clock, now }
    }

    fn after(&mut self, passed: Duration) -> Tick {
        self.now = self.now.after(passed);
        self.clock.tick(self.now).expect("a later step")
    }

    /// Goes on for `whole`, a step at a time.
    fn over(&mut self, whole: Duration, mut step: impl FnMut(&Tick)) {
        for _ in 0..whole.as_millis() / STEP.as_millis() {
            step(&self.after(STEP));
        }
    }
}

/// What the wheels and the speed say.
type Said = (Option<bool>, Option<Knots>);

const FLIES: Said = (Some(false), Some(Knots(90.0)));
const ROLLS: Said = (Some(true), Some(Knots(29.0)));

/// Whether it flies at the end of `whole` in which it is `said`.
fn flies(airborne: &mut Airborne, steps: &mut Steps, whole: Duration, said: Said) -> bool {
    let (on_ground, speed) = said;
    steps.over(whole, |tick| {
        airborne.step(tick, on_ground, speed);
    });
    airborne.flies()
}

#[test]
fn a_flight_begins_at_thirty_knots_off_the_ground() {
    let (mut airborne, mut steps) = (Airborne::new(), Steps::begun());
    let mut step = |on_ground, knots| {
        let speed = Some(Knots(knots));
        airborne.step(&steps.after(STEP), Some(on_ground), speed)
    };
    assert!(!step(true, 60.0), "still rolling");
    assert!(!step(false, 29.0), "too slow to fly");
    assert!(step(false, 30.0));
}

#[test]
fn a_flight_ends_after_rolling_slower_than_thirty_knots_for_a_while() {
    let (mut airborne, mut steps) = (Airborne::new(), Steps::begun());
    let mut after = |whole, said| flies(&mut airborne, &mut steps, whole, said);
    assert!(after(STEP, FLIES));
    let fast = (Some(true), Some(Knots(31.0)));
    assert!(after(secs(60), fast), "fast enough to take off again");
    assert!(after(secs(20), ROLLS));
    assert!(!after(STEP, ROLLS));
    assert!(after(STEP, FLIES), "the next flight");
    assert!(after(secs(20), ROLLS), "its landing is counted from zero");
}

#[test]
fn what_is_not_known_neither_begins_a_flight_nor_ends_it() {
    let nan = Some(Knots(f64::NAN));
    let in_the_air = [
        (None, Some(Knots(90.0))),
        (Some(false), None),
        (Some(false), nan),
        (None, None),
    ];
    for said in in_the_air {
        let (mut airborne, mut steps) = (Airborne::new(), Steps::begun());
        assert!(
            !flies(&mut airborne, &mut steps, secs(60), said),
            "{said:?}"
        );
    }
    let on_the_ground = [
        (None, Some(Knots(0.0))),
        (Some(true), None),
        (Some(true), nan),
    ];
    for said in on_the_ground {
        let (mut airborne, mut steps) = (Airborne::new(), Steps::begun());
        assert!(flies(&mut airborne, &mut steps, STEP, FLIES));
        assert!(flies(&mut airborne, &mut steps, secs(60), said), "{said:?}");
    }
}

#[test]
fn a_speed_that_is_lost_for_a_moment_lets_the_landing_begin_anew() {
    let (mut airborne, mut steps) = (Airborne::new(), Steps::begun());
    let mut after = |whole, said| flies(&mut airborne, &mut steps, whole, said);
    assert!(after(STEP, FLIES));
    assert!(after(secs(19), ROLLS));
    assert!(after(STEP, (Some(true), None)));
    assert!(after(secs(20), ROLLS));
    assert!(!after(STEP, ROLLS));
}

/// Nobody has seen the aircraft roll in between.
#[test]
fn a_gap_does_not_end_a_flight() {
    let (mut airborne, mut steps) = (Airborne::new(), Steps::begun());
    assert!(flies(&mut airborne, &mut steps, STEP, FLIES));
    assert!(flies(&mut airborne, &mut steps, secs(19), ROLLS));
    let (on_ground, speed) = ROLLS;
    assert!(airborne.step(&steps.after(secs(3_600)), on_ground, speed));
    assert!(flies(&mut airborne, &mut steps, secs(20) - STEP, ROLLS));
    assert!(!flies(&mut airborne, &mut steps, STEP, ROLLS));
}

#[test]
fn the_time_in_flight_goes_on_over_a_gap_and_stands_on_the_ground() {
    let (mut time, mut steps) = (FlightTime::new(), Steps::begun());
    time.step(&steps.after(STEP), false);
    assert_eq!(time.time(), ZERO);
    steps.over(secs(2), |tick| time.step(tick, true));
    assert_eq!(time.time(), secs(2));
    time.step(&steps.after(secs(60)), true);
    assert_eq!(time.time(), secs(62));
    time.step(&steps.after(secs(60)), false);
    assert_eq!(time.time(), secs(62));
    time.reset();
    assert_eq!(time.time(), ZERO);
}

/// The time shown, whether it has run out, and whether it runs.
fn shown(timer: &CrewTimer) -> (Duration, bool, bool) {
    let shown = timer.shown();
    (shown.time, shown.has_run_out, shown.runs)
}

#[test]
fn a_new_timer_counts_up_from_zero_when_it_is_started() {
    let (mut timer, mut steps) = (CrewTimer::default(), Steps::begun());
    assert!(!timer.step(&steps.after(secs(5))));
    assert_eq!(shown(&timer), (ZERO, false, false));
    timer.command(TimerCommand::Start);
    assert!(!timer.step(&steps.after(secs(5))));
    assert_eq!(shown(&timer), (secs(5), false, true));
    timer.command(TimerCommand::Stop);
    assert!(!timer.step(&steps.after(secs(5))));
    assert_eq!(shown(&timer), (secs(5), false, false));
}

#[test]
fn a_timer_that_counts_up_from_zero_never_runs_out() {
    let mut timer = CrewTimer::new(ZERO, Counts::Up);
    timer.command(TimerCommand::Start);
    Steps::begun().over(secs(60), |tick| assert!(!timer.step(tick)));
    assert_eq!(shown(&timer), (secs(60), false, true));
}

#[test]
fn a_timer_counts_down_to_zero_says_so_once_and_counts_up() {
    for (passes, over) in [(secs(1), ZERO), (secs(4), secs(3))] {
        let mut timer = CrewTimer::new(secs(3), Counts::Down);
        let mut steps = Steps::begun();
        timer.command(TimerCommand::Start);
        assert!(!timer.step(&steps.after(secs(2))));
        assert_eq!(shown(&timer), (secs(1), false, true));
        assert!(timer.step(&steps.after(passes)));
        assert_eq!(shown(&timer), (over, true, true));
        assert!(!timer.step(&steps.after(secs(1))), "once only");
        assert_eq!(shown(&timer), (over + secs(1), true, true));
    }
}

/// Every command on a timer that counts up, one that counts down and one that has run out,
/// each while it runs and while it stands.
#[test]
fn each_command_does_the_same_whether_the_timer_runs_or_stands() {
    let set = TimerCommand::Set {
        from: secs(9),
        counts: Counts::Down,
    };
    for (counts, passed, time, has_run_out, back_to) in [
        (Counts::Up, 2, secs(12), false, secs(10)),
        (Counts::Down, 2, secs(8), false, secs(10)),
        (Counts::Down, 11, secs(1), true, ZERO),
    ] {
        for runs in [true, false] {
            let after = |command| {
                let mut timer = CrewTimer::new(secs(10), counts);
                timer.command(TimerCommand::Start);
                timer.step(&Steps::begun().after(secs(passed)));
                if !runs {
                    timer.command(TimerCommand::Stop);
                }
                timer.command(command);
                shown(&timer)
            };
            assert_eq!(after(TimerCommand::Start), (time, has_run_out, true));
            assert_eq!(after(TimerCommand::Stop), (time, has_run_out, false));
            assert_eq!(after(TimerCommand::Reset), (back_to, has_run_out, false));
            assert_eq!(after(set), (secs(9), false, false));
        }
    }
}

#[test]
fn a_timer_that_counts_down_from_zero_runs_out_once_it_is_started() {
    let mut timer = CrewTimer::new(ZERO, Counts::Down);
    let mut steps = Steps::begun();
    assert!(!timer.step(&steps.after(STEP)), "it stands");
    timer.command(TimerCommand::Start);
    assert!(timer.step(&steps.after(STEP)));
    assert_eq!(shown(&timer), (STEP, true, true));
}
