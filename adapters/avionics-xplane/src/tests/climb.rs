// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the accelerometers feel, and the vertical speed that is worked out with them.

use avionics_base::readings::{Failure, State};
use avionics_base::time::Time;

use super::{Datarefs, close, installation};
use crate::datarefs::{ACCELERATION, ATTITUDE_FAILS, PITCH, ROLL, TRUE_PITCH, TRUE_ROLL, all};
use crate::{Sensors, StandIn};

const AT: Time = Time::from_micros(5_000_000);
const FRAME_S: f64 = 0.02;
const FRAME_US: u64 = 20_000;

/// What X-Plane tells of the aircraft in the stand-in.
fn told(stand_in: &StandIn) -> Datarefs {
    let mut datarefs = Datarefs::flying();
    for path in all(&installation()) {
        datarefs.set(&path, stand_in.get(&path));
    }
    datarefs
}

/// The nose goes up and down, and with it the climb, twice in 40 seconds. The true vertical speed
/// and ours, feet per minute, in every frame of the second time.
fn wave(fails: Option<&str>, roll_deg: f64) -> Vec<[f64; 2]> {
    let mut stand_in = StandIn::start().unwrap();
    stand_in.roll_deg = roll_deg;
    if let Some(path) = fails {
        stand_in.set(path, 6.0);
    }
    let mut sensors = Sensors::new(installation());
    let mut both = Vec::new();
    for frame in 1_u32..=2_000 {
        let phase = f64::from(frame) * FRAME_S / 20.0 * std::f64::consts::TAU;
        stand_in.pitch_deg = 2.0 + 5.0 * phase.sin();
        stand_in.fly(FRAME_S);
        let at = Time::from_micros(FRAME_US * u64::from(frame));
        let sensed = sensors.sense_at(&told(&stand_in).record(), at);
        let ours = sensed.readings().air[0].read_at(at).vertical_speed;
        let truly = f64::from(stand_in.get("sim/flightmodel/position/local_vy"));
        if frame > 1_000 {
            both.push([truly / 0.304_8 * 60.0, ours.valid().unwrap().0]);
        }
    }
    both
}

/// By how many seconds ours is behind, where the two fit best, and how far they are apart at most
/// without a shift, feet per minute.
fn behind(both: &[[f64; 2]]) -> (f64, f64) {
    let apart = |frames: usize| -> f64 {
        let late = both.iter().skip(frames).map(|[_, ours]| ours);
        let pairs = both.iter().zip(late).take(both.len() - 200);
        pairs.map(|([truly, _], ours)| (truly - ours).powi(2)).sum()
    };
    let best = (0..200).min_by(|a, b| apart(*a).total_cmp(&apart(*b)));
    let most = both.iter().map(|[truly, ours]| (truly - ours).abs());
    let seconds = f64::from(u16::try_from(best.unwrap()).unwrap()) * FRAME_S;
    (seconds, most.fold(0.0, f64::max))
}

/// Without accelerometers the vertical speed is behind by twice the damping over the bandwidth of
/// its filter, two seconds, and so it was on X-Plane 12.4.4.
#[test]
fn a_changing_climb_is_shown_at_once_with_the_accelerometers() {
    for roll_deg in [0.0, 25.0] {
        let (seconds, most) = behind(&wave(None, roll_deg));
        assert!(seconds <= FRAME_S && most < 10.0, "{seconds} s, {most}");
    }
    for fails in ATTITUDE_FAILS {
        let (seconds, most) = behind(&wave(Some(fails), 0.0));
        assert!(
            (1.5..=2.1).contains(&seconds) && most > 200.0,
            "{seconds} s, {most}"
        );
    }
}

fn load(
    datarefs: &Datarefs,
) -> avionics_base::readings::Reading<avionics_base::readings::Gravities> {
    let sensed = Sensors::new(installation()).sense_at(&datarefs.record(), AT);
    sensed.readings().attitude[0].read_at(AT).load_factor
}

#[test]
fn the_load_factor_is_felt_along_the_axis_of_the_aircraft() {
    let lying = |pitch, roll, [east, up, south]: [f32; 3]| {
        let mut datarefs = Datarefs::flying();
        for (path, value) in [
            (TRUE_PITCH, pitch),
            (TRUE_ROLL, roll),
            ("sim/flightmodel/position/true_psi", 90.0),
            (ACCELERATION[0], east),
            (ACCELERATION[1], up),
            (ACCELERATION[2], south),
        ] {
            datarefs.set(path, value);
        }
        load(&datarefs)
    };
    close(lying(0.0, 0.0, [0.0; 3]), 1.0);
    close(lying(0.0, 0.0, [0.0, 4.903_325, 0.0]), 1.5);
    close(lying(60.0, 0.0, [0.0; 3]), 0.5);
    close(lying(0.0, 180.0, [0.0; 3]), -1.0);
    // A level turn to the right with 60 degrees of bank, heading east.
    close(lying(0.0, 60.0, [0.0, 0.0, 16.985_616]), 2.0);
    // It stands on its tail with its floor to the east, and is pushed to the west.
    close(lying(90.0, 0.0, [-9.806_65, 0.0, 0.0]), 1.0);
}

#[test]
fn an_acceleration_that_is_no_number_has_failed_and_leaves_the_climb() {
    let mut datarefs = Datarefs::flying();
    datarefs.set(ACCELERATION[1], f32::NAN);
    let failed = State::Failed(Failure::NotFinite);
    assert_eq!(load(&datarefs).state(), failed);
    let mut sensors = Sensors::new(installation());
    let mut last = None;
    for frame in 0..=30 {
        let at = Time::from_micros(FRAME_US * frame);
        let sensed = sensors.sense_at(&datarefs.record(), at);
        last = Some(sensed.readings().air[0].read_at(at).vertical_speed);
    }
    close(last.unwrap(), 0.0);
}

/// An attitude of its own that is wrong lets the unit take gravity off wrongly.
#[test]
fn the_unit_levels_by_the_attitude_that_it_has_measured() {
    let mut datarefs = Datarefs::flying();
    for (path, value) in [
        (PITCH, 0.0),
        (ROLL, 0.0),
        (TRUE_PITCH, 0.0),
        (TRUE_ROLL, 0.0),
    ] {
        datarefs.set(path, value);
    }
    let upward = |datarefs: &Datarefs| crate::sensing::upward_m_s2(&datarefs.record()).unwrap();
    assert!(upward(&datarefs).abs() < 1e-6);
    datarefs.set(ROLL, 60.0);
    assert!((upward(&datarefs) + 4.903_325).abs() < 1e-5);
}
