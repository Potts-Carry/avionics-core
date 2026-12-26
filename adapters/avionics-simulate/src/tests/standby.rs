// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use avionics_base::laws;
use avionics_base::readings::{Degrees, UnitKind};
use sim_avionics_bay::StandbyReadings;
use sim_core::VehicleState;

use super::*;

/// East over the east coast of America, where magnetic north lies 12 degrees to the west.
const COAST: [f64; 2] = [39.1, -75.5];
const LEVEL: DVec3 = DVec3::new(0.0, 0.0, -9.806_65);

const ERRORS: StandbyErrors = StandbyErrors {
    pitch: Degrees(0.3),
    bank: Degrees(-0.4),
    heading: Degrees(1.5),
    static_pa: -50.0,
    impact_pa: -40.0,
};

/// Level flight to the east, with 2,000 pascals at the probe.
fn level([lat_deg, lon_deg]: [f64; 2]) -> StandbyReadings {
    let place = Geodetic::from_degrees(lat_deg, lon_deg, 1_000.0);
    StandbyReadings {
        motion: VehicleState::level_flight(&place, 90_f64.to_radians(), 60.0),
        specific_force_m_s2: Some(LEVEL),
        air: Some(Air {
            static_pa: Some(90_000.0),
            impact_pa: Some(2_000.0),
            temperature_k: Some(280.0),
        }),
    }
}

fn standby(errors: StandbyErrors) -> Standby {
    Standby::new(1, ranges(), errors)
}

/// What an instrument with `errors` says of `reading`.
fn said(errors: StandbyErrors, reading: StandbyReadings) -> Standby {
    let mut standby = standby(errors);
    standby.sense(sim(1_000), at(980, reading).as_ref());
    standby
}

/// Pitch, bank and heading.
fn lies(standby: &Standby) -> [f64; 3] {
    let attitude = body(&standby.attitude().expect("an attitude"));
    let heading = body(&standby.heading().expect("a heading"));
    let angles = (attitude.pitch.valid(), attitude.bank.valid());
    let (Some(pitch), Some(bank)) = angles else {
        panic!("no attitude: {attitude:?}");
    };
    [
        pitch.0,
        bank.0,
        heading.magnetic.valid().expect("a heading").0,
    ]
}

fn states(standby: &Standby) -> [State; 3] {
    [
        body(&standby.attitude().expect("an attitude"))
            .pitch
            .state(),
        body(&standby.heading().expect("a heading"))
            .magnetic
            .state(),
        body(&standby.air().expect("the air")).airspeed.state(),
    ]
}

#[test]
fn without_errors_it_says_how_the_aircraft_moves() {
    let standby = said(StandbyErrors::NONE, level(COAST));
    let [pitch, bank, heading] = lies(&standby);
    assert!(pitch.abs() < 1e-3 && bank.abs() < 1e-3, "{pitch} {bank}");
    assert!((heading - 102.0).abs() < 0.6, "{heading}");
    let messages = [
        standby.attitude().map(|it| (it.at(), it.from().unit())),
        standby.heading().map(|it| (it.at(), it.from().unit())),
        standby.air().map(|it| (it.at(), it.from().unit())),
    ];
    for message in messages {
        let (at, unit) = message.expect("a message");
        assert_eq!(
            (at, unit.kind, unit.number),
            (ours(980), UnitKind::Standby, 1)
        );
    }
    let attitude = body(&standby.attitude().expect("an attitude"));
    close(attitude.load_factor.valid().map(|it| it.0), 1.0, 1e-6);
    close(attitude.side_force.valid().map(|it| it.0), 0.0, 1e-6);
    let air = body(&standby.air().expect("the air"));
    let speed = laws::airspeed(2_000.0).expect("a speed").0;
    close(air.airspeed.valid().map(|it| it.0), speed, 1e-9);
    assert_eq!(air.vertical_speed.state(), State::NoData, "one measurement");
    assert_eq!(air.outside_temperature.state(), State::NoData, "no probe");
}

#[test]
fn each_error_shows_where_it_belongs() {
    let [pitch, bank, heading] = lies(&said(StandbyErrors::NONE, level(COAST)));
    let standby = said(ERRORS, level(COAST));
    let [wrong_pitch, wrong_bank, wrong_heading] = lies(&standby);
    close(Some(wrong_pitch - pitch), 0.3, 1e-3);
    close(Some(wrong_bank - bank), -0.4, 1e-3);
    close(Some(wrong_heading - heading), 1.5, 1e-3);
    // Its left side is low, and so is its ball.
    let attitude = body(&standby.attitude().expect("an attitude"));
    let askew = 0.4_f64.to_radians().sin();
    close(attitude.side_force.valid().map(|it| it.0), askew, 1e-4);
    let air = body(&standby.air().expect("the air"));
    let speed = laws::airspeed(1_960.0).expect("a speed").0;
    close(air.airspeed.valid().map(|it| it.0), speed, 1e-9);
    let altitude = laws::pressure_altitude(89_950.0).expect("an altitude").0;
    close(air.pressure_altitude.valid().map(|it| it.0), altitude, 1e-6);
}

#[test]
fn being_askew_makes_no_climb() {
    let mut standby = standby(ERRORS);
    for millis in (0..=5_000).step_by(20) {
        standby.sense(sim(millis), at(millis, level(COAST)).as_ref());
    }
    let air = body(&standby.air().expect("the air"));
    close(air.vertical_speed.valid().map(|it| it.0), 0.0, 1.0);
}

#[test]
fn where_the_field_has_no_north_it_has_an_attitude_and_no_heading() {
    let states = states(&said(ERRORS, level([-75.0, 10.0])));
    assert_eq!(states, [State::Valid, State::NoData, State::Valid]);
}

#[test]
fn a_blocked_port_takes_the_air_and_leaves_the_attitude() {
    let standby = said(
        ERRORS,
        StandbyReadings {
            air: None,
            specific_force_m_s2: None,
            ..level(COAST)
        },
    );
    assert_eq!(
        states(&standby),
        [State::Valid, State::Valid, State::NoData]
    );
    let attitude = body(&standby.attitude().expect("an attitude"));
    assert_eq!(attitude.load_factor.state(), State::NoData);
}

#[test]
fn what_its_state_says_holds_for_all_of_it() {
    for (validity, state) in [
        (SourceValidity::Missing, State::NoData),
        (SourceValidity::Failed, State::Failed(Failure::Told)),
    ] {
        let mut standby = said(ERRORS, level(COAST));
        let reading = StampedReading::new(level(COAST), sim(500), validity);
        standby.sense(sim(1_020), Some(&reading));
        assert_eq!(states(&standby), [state; 3]);
        assert_eq!(standby.air().map(|it| it.at()), Some(ours(1_020)));
    }
}

#[test]
fn a_stale_reading_or_none_leaves_what_it_said_last() {
    let first = said(ERRORS, level(COAST));
    let mut standby = first.clone();
    let stale = StampedReading::new(level([47.0, 8.0]), sim(1_010), SourceValidity::Stale);
    standby.sense(sim(1_010), Some(&stale));
    standby.sense(sim(1_020), None);
    assert_eq!(standby, first);
}

#[test]
fn a_rewind_makes_it_new_with_its_errors() {
    let mut standby = said(ERRORS, level(COAST));
    standby.hear(&Events::new().happen(ours(100), Of::Deck, Happening::Rewind));
    assert_eq!(standby, self::standby(ERRORS));
    assert_eq!(standby.attitude(), None);
}
