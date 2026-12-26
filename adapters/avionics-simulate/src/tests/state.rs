// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

const TOLD: State = State::Failed(Failure::Told);
const SILENT: State = State::Failed(Failure::Silent);
/// When a stale value says it was measured at each step: always at the old instant, or anew.
const STAMPS: [fn(u64) -> u64; 2] = [|_| 1_000, |now| now];

/// An aircraft with one unit of each kind at `now`, whose value is of `measured` and which
/// says that it is in `state`.
fn units(now: u64, measured: u64, state: SourceValidity) -> World {
    let mut world = sound(measured, [true, false]);
    world.now = now;
    for reading in world.attitudes.iter_mut().flatten() {
        reading.value.specific_force_m_s2 = Some(DVec3::new(0.0, 0.0, -9.806_65));
        reading.validity = state;
    }
    for reading in world.air.iter_mut().flatten() {
        reading.value.temperature_k = Some(288.15);
        reading.validity = state;
    }
    world
}

/// The states of all that the reference says, read `millis` after the start.
fn reference(said: &Sensed, millis: u64) -> [State; 6] {
    let lie = said.attitude.first().expect("a reference");
    let heading = said.heading.first().expect("a heading");
    let (lie, heading) = (lie.read_at(ours(millis)), heading.read_at(ours(millis)));
    [
        lie.pitch.state(),
        lie.bank.state(),
        lie.side_force.state(),
        lie.turn.state(),
        heading.magnetic.state(),
        heading.magnetometer,
    ]
}

/// The same of the air data unit.
fn air_data(said: &Sensed, millis: u64) -> [State; 5] {
    let air = said.air.first().expect("an air data unit");
    let air = air.read_at(ours(millis));
    [
        air.airspeed.state(),
        air.mach.state(),
        air.pressure_altitude.state(),
        air.vertical_speed.state(),
        air.outside_temperature.state(),
    ]
}

/// Sensors that have measured at 980 and 1 000 milliseconds, so there is a vertical speed.
fn after_two() -> (Sensors, Sensed) {
    let mut sensors = World::new().sensors();
    units(980, 980, SourceValidity::Valid).step(&mut sensors);
    let said = units(1_000, 1_000, SourceValidity::Valid).step(&mut sensors);
    (sensors, said)
}

/// The value that comes with the state is one that could be true, and of this instant.
#[test]
fn a_reference_without_a_value_says_so_and_gives_none() {
    for (state, wanted) in [
        (SourceValidity::Failed, TOLD),
        (SourceValidity::Missing, State::NoData),
    ] {
        let (mut sensors, before) = after_two();
        assert_eq!(reference(&before, 1_000), [State::Valid; 6]);
        let said = units(1_020, 1_020, state).step(&mut sensors);
        assert_eq!(reference(&said, 1_020), [wanted; 6], "{state:?}");
    }
}

#[test]
fn an_air_data_unit_without_a_value_says_so_and_gives_none() {
    for (state, wanted) in [
        (SourceValidity::Failed, TOLD),
        (SourceValidity::Missing, State::NoData),
    ] {
        let (mut sensors, before) = after_two();
        assert_eq!(air_data(&before, 1_000), [State::Valid; 5]);
        let said = units(1_020, 1_020, state).step(&mut sensors);
        assert_eq!(air_data(&said, 1_020), [wanted; 5], "{state:?}");
        // The vertical speed begins anew with the unit.
        let again = units(1_040, 1_040, SourceValidity::Valid).step(&mut sensors);
        let [.., climb, _] = air_data(&again, 1_040);
        assert_eq!(climb, State::NoData, "{state:?}");
    }
}

/// What the unit says of itself is of now, however old the value beside it is.
#[test]
fn a_unit_that_goes_on_having_no_value_has_not_failed() {
    let said = units(9_000, 1_000, SourceValidity::Missing).said();
    assert_eq!(reference(&said, 9_000), [State::NoData; 6]);
    assert_eq!(air_data(&said, 9_000), [State::NoData; 5]);
}

#[test]
fn a_stale_reference_grows_old() {
    for stamp in STAMPS {
        let (mut sensors, before) = after_two();
        let mut said = before.clone();
        for now in (1_020..=1_600).step_by(20) {
            said = units(now, stamp(now), SourceValidity::Stale).step(&mut sensors);
        }
        assert_eq!(said.attitude, before.attitude);
        assert_eq!(said.heading, before.heading);
        assert_eq!(reference(&said, 1_250), [State::Valid; 6]);
        assert_eq!(reference(&said, 1_251), [State::NoData; 6]);
        assert_eq!(reference(&said, 1_600), [SILENT; 6]);
    }
}

#[test]
fn a_stale_air_data_unit_grows_old() {
    for stamp in STAMPS {
        let (mut sensors, before) = after_two();
        let mut said = before.clone();
        for now in (1_020..=2_100).step_by(20) {
            said = units(now, stamp(now), SourceValidity::Stale).step(&mut sensors);
        }
        assert_eq!(said.air, before.air);
        assert_eq!(air_data(&said, 1_500), [State::Valid; 5]);
        assert_eq!(air_data(&said, 1_501), [State::NoData; 5]);
        assert_eq!(air_data(&said, 2_100), [SILENT; 5]);
    }
}

#[test]
fn a_stale_value_that_is_the_first_is_not_taken_at_all() {
    let said = units(1_000, 1_000, SourceValidity::Stale).said();
    assert!(said.attitude.is_empty() && said.heading.is_empty() && said.air.is_empty());
}

#[test]
fn the_value_of_a_degraded_unit_is_valid() {
    let (mut sensors, _) = after_two();
    let said = units(1_020, 1_020, SourceValidity::Degraded).step(&mut sensors);
    assert_eq!(reference(&said, 1_020), [State::Valid; 6]);
    assert_eq!(air_data(&said, 1_020), [State::Valid; 5]);
}

/// The accelerometers of a reference that has failed feel anything at all.
#[test]
fn the_vertical_speed_does_not_feel_a_reference_that_is_not_to_be_used() {
    let climb = |state| {
        let (mut sensors, _) = after_two();
        let mut world = units(1_020, 1_020, SourceValidity::Valid);
        for reading in world.attitudes.iter_mut().flatten() {
            reading.value.specific_force_m_s2 = Some(DVec3::new(0.0, 0.0, -30.0));
            reading.validity = state;
        }
        let said = world.step(&mut sensors);
        body(said.air.first().expect("a unit"))
            .vertical_speed
            .valid()
    };
    let felt = climb(SourceValidity::Valid).expect("a climb").0;
    assert!(felt > 50.0, "{felt}");
    for state in [
        SourceValidity::Failed,
        SourceValidity::Missing,
        SourceValidity::Stale,
    ] {
        close(climb(state).map(|it| it.0), 0.0, 1e-6);
    }
}
