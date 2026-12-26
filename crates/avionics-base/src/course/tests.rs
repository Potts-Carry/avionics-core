// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::readings::{Bearing, Failure};

/// Every number of a radial is one of degrees here.
const RULE: Rule = Rule {
    full: Degrees(1.0),
    across: Degrees(5.0),
};

fn bearing(value: f64) -> Reading<Bearing> {
    Reading::measured(value, Range::new(0.0, 360.0).expect("a range"))
}

fn scales(value: f64) -> Reading<FullScales> {
    Reading::measured(value, Range::new(-180.0, 180.0).expect("a range"))
}

fn on_radial(radial: f64) -> NavSignal {
    NavSignal {
        heard: Reading::told(Heard::Vor),
        radial: bearing(radial),
        ..NavSignal::default()
    }
}

/// The beam lies `beam` to the right of one that flies in on `inbound`.
fn on_localizer(inbound: f64, beam: f64) -> NavSignal {
    NavSignal {
        heard: Reading::told(Heard::Localizer),
        inbound: bearing(inbound),
        beam: Deflection {
            by: scales(beam),
            is_least: false,
        },
        ..NavSignal::default()
    }
}

/// The deflection and the way for `selected`.
fn seen(signal: &NavSignal, selected: f64) -> (Option<f64>, Option<Way>) {
    let along = along(signal, Degrees(selected), RULE);
    (along.deflection.by.valid().map(|by| by.0), along.way)
}

/// North of the station and a little east of its radial 360, so that the course out lies to the
/// left, and the same line flown in lies to the right.
#[test]
fn a_radial_is_flown_out_and_in() {
    let signal = on_radial(10.0);
    assert_eq!(seen(&signal, 0.0), (Some(-10.0), Some(Way::From)));
    assert_eq!(seen(&signal, 360.0), (Some(-10.0), Some(Way::From)));
    assert_eq!(seen(&signal, 180.0), (Some(10.0), Some(Way::To)));
    assert_eq!(seen(&signal, 10.0), (Some(0.0), Some(Way::From)));
    assert_eq!(seen(&signal, 190.0), (Some(0.0), Some(Way::To)));
}

#[test]
fn north_is_no_edge() {
    assert_eq!(seen(&on_radial(355.0), 5.0), (Some(10.0), Some(Way::From)));
    assert_eq!(seen(&on_radial(5.0), 355.0), (Some(-10.0), Some(Way::From)));
    assert_eq!(seen(&on_radial(175.0), 5.0), (Some(-10.0), Some(Way::To)));
    assert_eq!(seen(&on_radial(185.0), 355.0), (Some(10.0), Some(Way::To)));
    let across_north = on_localizer(355.0, 1.5);
    assert_eq!(seen(&across_north, 5.0), (Some(1.5), Some(Way::Inbound)));
    assert_eq!(seen(&across_north, 170.0), (Some(-1.5), Some(Way::Against)));
}

/// The deflection runs on without a jump where the way changes, so it is far beyond a full scale of
/// ten degrees there and stays on its side.
#[test]
fn a_course_across_the_radial_leads_neither_way() {
    for (radial, by, way) in [
        (84.0, -84.0, Way::From),
        (85.0, -85.0, Way::Neither),
        (89.0, -89.0, Way::Neither),
        (90.0, -90.0, Way::Neither),
        (91.0, -89.0, Way::Neither),
        (95.0, -85.0, Way::Neither),
        (96.0, -84.0, Way::To),
        (264.0, 84.0, Way::To),
        (269.0, 89.0, Way::Neither),
        (270.0, 90.0, Way::Neither),
        (276.0, 84.0, Way::From),
    ] {
        let expected = (Some(by), Some(way));
        assert_eq!(seen(&on_radial(radial), 0.0), expected, "{radial}");
    }
}

#[test]
fn a_receiver_that_finds_neither_is_believed() {
    let over = NavSignal {
        is_ambiguous: Reading::told(true),
        ..on_radial(10.0)
    };
    assert_eq!(seen(&over, 0.0), (Some(-10.0), Some(Way::Neither)));
    let failed = NavSignal {
        is_ambiguous: Reading::failed(Failure::Told),
        ..over
    };
    assert_eq!(seen(&failed, 0.0).1, Some(Way::From), "it says nothing");
}

#[test]
fn a_localizer_is_flown_in_against_and_across() {
    let signal = on_localizer(90.0, 2.0);
    for (selected, by, way) in [
        (90.0, Some(2.0), Way::Inbound),
        (174.0, Some(2.0), Way::Inbound),
        (175.0, None, Way::Neither),
        (180.0, None, Way::Neither),
        (185.0, None, Way::Neither),
        (186.0, Some(-2.0), Way::Against),
        (270.0, Some(-2.0), Way::Against),
        (0.0, None, Way::Neither),
        (6.0, Some(2.0), Way::Inbound),
    ] {
        assert_eq!(seen(&signal, selected), (by, Some(way)), "{selected}");
    }
}

/// A needle at its stop is at least so far off, on the other side against the course.
#[test]
fn what_stands_at_the_stop_stays_there() {
    let mut signal = on_localizer(90.0, 2.5);
    signal.beam.is_least = true;
    for (selected, by) in [(90.0, 2.5), (270.0, -2.5)] {
        let deflection = along(&signal, Degrees(selected), RULE).deflection;
        assert!(deflection.is_least, "{selected}");
        assert_eq!(deflection.by, scales(by), "{selected}");
    }
}

#[test]
fn a_deflection_along_a_radial_is_a_part_of_the_scale_and_not_cut_off() {
    let of = |radial, full| {
        let rule = Rule {
            full: Degrees(full),
            ..RULE
        };
        let along = along(&on_radial(radial), Degrees(90.0), rule);
        along.deflection.by.valid().map(|by| by.0)
    };
    assert_eq!(of(85.0, 10.0), Some(0.5));
    assert_eq!(of(120.0, 10.0), Some(-3.0));
    assert_eq!(of(120.0, 5.0), Some(-6.0));
}

#[test]
fn what_is_no_number_gives_no_deflection() {
    for signal in [on_radial(10.0), on_localizer(90.0, 2.0)] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                along(&signal, Degrees(bad), RULE),
                Along::default(),
                "{bad}"
            );
        }
        for (full, across) in [
            (0.0, 5.0),
            (-10.0, 5.0),
            (f64::NAN, 5.0),
            (f64::INFINITY, 5.0),
            (10.0, -1.0),
            (10.0, 91.0),
            (10.0, f64::NAN),
        ] {
            let rule = Rule {
                full: Degrees(full),
                across: Degrees(across),
            };
            let none = along(&signal, Degrees(90.0), rule);
            assert_eq!(none, Along::default(), "{full}, {across}");
        }
    }
}

/// Why there is no deflection is told on, and nobody is told a way that rests on nothing.
#[test]
fn no_station_and_a_failure_stay_apart() {
    let state = |signal: &NavSignal| {
        let along = along(signal, Degrees(90.0), RULE);
        assert_eq!(along.way, None);
        along.deflection.by.state()
    };
    let nothing = NavSignal {
        heard: Reading::told(Heard::Nothing),
        ..on_radial(10.0)
    };
    assert_eq!(state(&nothing), State::NoData);
    assert_eq!(state(&NavSignal::default()), State::NoData);
    let failed = State::Failed(Failure::Told);
    let receiver = NavSignal {
        heard: Reading::failed(Failure::Told),
        ..on_radial(10.0)
    };
    assert_eq!(state(&receiver), failed);
    let radial = NavSignal {
        radial: Reading::failed(Failure::Told),
        ..on_radial(10.0)
    };
    assert_eq!(state(&radial), failed);
    let inbound = NavSignal {
        inbound: Reading::failed(Failure::Told),
        ..on_localizer(90.0, 2.0)
    };
    assert_eq!(state(&inbound), failed);
    let unknown = NavSignal {
        inbound: Reading::no_data(),
        ..inbound
    };
    assert_eq!(state(&unknown), State::NoData);
}

/// A signal that jumps is followed at once.
#[test]
fn nothing_is_smoothed() {
    let before = seen(&on_localizer(90.0, 0.1), 90.0);
    let after = seen(&on_localizer(90.0, -20.0), 90.0);
    assert_eq!((before.0, after.0), (Some(0.1), Some(-20.0)));
}
