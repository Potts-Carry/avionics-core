// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// Level flight, turned by `yaw`, `pitch` and `bank` degrees, seen `millis` after the start.
fn turned(millis: u64, [yaw, pitch, bank]: [f64; 3]) -> Option<StampedReading<Turned>> {
    let about = |axis: DVec3, degrees: f64| DQuat::from_axis_angle(axis, degrees.to_radians());
    let level = about(DVec3::Z, yaw) * about(DVec3::Y, pitch) * about(DVec3::X, bank);
    at(
        millis,
        Turned {
            body_to_level: level,
            rates_body_rad_s: DVec3::new(0.0, 0.0, 3.0_f64.to_radians()),
            specific_force_m_s2: Some(DVec3::new(0.0, 0.980_665, -9.806_65)),
        },
    )
}

/// The air of the standard atmosphere at sea level, with `impact_pa` at the probe.
fn air(static_pa: Option<f64>, impact_pa: Option<f64>) -> Air {
    Air {
        static_pa,
        impact_pa,
        temperature_k: Some(288.15),
    }
}

#[test]
fn each_reference_says_how_the_aircraft_lies_when_it_measured_it() {
    let mut world = World::new();
    world.attitudes = vec![
        turned(980, [350.0, 5.0, 0.0]),
        turned(960, [90.0, 0.0, -30.0]),
    ];
    let said = world.said();
    let (lies, headings) = (said.attitude, said.heading);
    let wanted = [
        (1, 980, [350.0, 5.0, 0.0], 3.011),
        (2, 960, [90.0, 0.0, -30.0], 2.598),
    ];
    assert_eq!((lies.len(), headings.len()), (2, 2));
    for ((lie, heading), (number, millis, [yaw, pitch, bank], turn)) in
        lies.iter().zip(&headings).zip(wanted)
    {
        assert_eq!(lie.from().unit().number, number);
        assert_eq!((lie.at(), heading.at()), (ours(millis), ours(millis)));
        let (lie, heading) = (body(lie), body(heading));
        close(lie.pitch.valid().map(|it| it.0), pitch, 1e-6);
        close(lie.bank.valid().map(|it| it.0), bank, 1e-6);
        close(lie.turn.valid().map(|it| it.0), turn, 1e-3);
        close(lie.side_force.valid().map(|it| it.0), 0.1, 1e-6);
        close(lie.load_factor.valid().map(|it| it.0), 1.0, 1e-6);
        close(heading.magnetic.valid().map(|it| it.0), yaw, 1e-6);
    }
}

#[test]
fn what_is_no_rotation_has_failed_and_a_part_that_is_missing_has_no_data() {
    let mut world = World::new();
    let mut broken = turned(980, [0.0; 3]);
    let mut upright = turned(980, [0.0, 90.0, 0.0]);
    if let (Some(broken), Some(upright)) = (&mut broken, &mut upright) {
        broken.value.body_to_level = DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0);
        upright.value.specific_force_m_s2 = None;
    }
    world.attitudes = vec![broken, upright];
    let said = world.said();
    let lies: Vec<_> = said.attitude.iter().map(body).collect();
    let headings: Vec<_> = said.heading.iter().map(body).collect();
    let [broken, upright] = lies.as_slice() else {
        panic!("two references, not {lies:?}");
    };
    assert_eq!(broken.pitch.state(), BEYOND);
    assert_eq!(broken.bank.state(), BEYOND);
    assert_eq!(broken.turn.state(), BEYOND);
    assert_eq!(headings.first().map(|it| it.magnetic.state()), Some(BEYOND));
    assert_eq!(upright.pitch.state(), State::Valid);
    assert_eq!(upright.turn.state(), State::NoData, "near the vertical");
    assert_eq!(upright.side_force.state(), State::NoData);
    assert_eq!(upright.load_factor.state(), State::NoData, "never one");
}

#[test]
fn an_air_data_unit_says_what_its_pressures_mean() {
    let mut world = World::new();
    // 100 kt at sea level have 1630.3 Pa.
    world.air = vec![None, at(970, air(Some(101_325.0), Some(1_630.3)))];
    let said = world.said().air;
    let [said] = said.as_slice() else {
        panic!("one unit, not {said:?}");
    };
    assert_eq!((said.from().unit().number, said.at()), (2, ours(970)));
    let said = body(said);
    close(said.airspeed.valid().map(|it| it.0), 100.0, 0.05);
    close(said.mach.valid().map(|it| it.0), 0.151, 1e-3);
    close(said.pressure_altitude.valid().map(|it| it.0), 0.0, 1e-6);
    close(said.outside_temperature.valid().map(|it| it.0), 15.0, 1e-9);
    assert_eq!(said.vertical_speed.state(), State::NoData, "one pressure");
}

#[test]
fn a_pressure_that_is_missing_is_no_data_and_one_that_cannot_be_is_a_failure() {
    let states = |static_pa, impact_pa| {
        let mut world = World::new();
        world.air = vec![at(970, air(static_pa, impact_pa))];
        let said = world.said().air;
        let said = body(said.first().expect("one unit"));
        [
            said.airspeed.state(),
            said.mach.state(),
            said.pressure_altitude.state(),
            said.vertical_speed.state(),
        ]
    };
    let (valid, none) = (State::Valid, State::NoData);
    assert_eq!(states(None, Some(1_000.0)), [valid, none, none, none]);
    assert_eq!(states(Some(90_000.0), None), [none, none, valid, none]);
    let blocked = states(Some(1.0), Some(f64::NAN));
    assert_eq!(blocked, [BEYOND; 4]);
}

/// Flies up by about 1000 ft a minute from `from` to `to`, a pressure every 20 ms, each handed
/// over twice, and gives the last vertical speed.
fn climb(sensors: &mut Sensors, from: u64, to: u64) -> Option<f64> {
    let mut world = World::new();
    let mut last = None;
    for step in from / 20..to / 20 {
        let millis = step * 20;
        let feet = 1_000.0 * (millis as f64 / 60_000.0);
        let pascals = 101_325.0 * (1.0 - feet * 0.304_8 / 44_330.77).powf(5.255_88);
        world.now = millis;
        world.air = vec![at(millis, air(Some(pascals), None))];
        for _ in 0..2 {
            let said = world.step(sensors).air;
            last = said.first().map(body);
        }
    }
    last.and_then(|air| air.vertical_speed.valid())
        .map(|it| it.0)
}

#[test]
fn the_vertical_speed_goes_by_the_instants_of_the_pressures() {
    let mut sensors = World::new().sensors();
    close(climb(&mut sensors, 0, 60_000), 1_000.0, 5.0);
    // The flight is taken back by half a minute, which is no dive.
    assert_eq!(climb(&mut sensors, 30_000, 30_040), None);
    close(climb(&mut sensors, 30_040, 30_520), 1_000.0, 5.0);
    close(climb(&mut sensors, 30_520, 90_000), 1_000.0, 5.0);
    // A copy goes on by itself.
    let mut copy = sensors.clone();
    let on = climb(&mut sensors, 90_000, 91_000);
    assert_eq!(climb(&mut copy, 90_000, 91_000), on);
}

/// The states of altitude, airspeed and vertical speed with a new pressure at `millis`.
fn air_states(sensors: &mut Sensors, millis: u64) -> [State; 3] {
    let mut world = World::new();
    world.now = millis;
    world.air = vec![at(millis, air(Some(90_000.0), Some(1_630.3)))];
    let said = world.step(sensors).air;
    let said = body(said.first().expect("one unit"));
    [
        said.pressure_altitude.state(),
        said.airspeed.state(),
        said.vertical_speed.state(),
    ]
}

#[test]
fn only_the_vertical_speed_waits_for_the_start_and_a_short_gap_starts_nothing() {
    let (starts, runs) = (
        [State::Valid, State::Valid, State::NoData],
        [State::Valid; 3],
    );
    for (gap, after) in [(500, runs), (520, starts)] {
        let mut sensors = World::new().sensors();
        for millis in (0..500).step_by(20) {
            assert_eq!(air_states(&mut sensors, millis), starts, "{millis}");
        }
        assert_eq!(air_states(&mut sensors, 500), runs);
        assert_eq!(air_states(&mut sensors, 500 + gap), after, "{gap}");
        assert_eq!(air_states(&mut sensors, 1_000 + gap), runs);
    }
}

#[test]
fn the_vertical_speed_feels_the_accelerometers_of_the_reference_beside_it() {
    // The pressure stands still while the first reference is pushed up by 1 m/s².
    let mut world = World::new();
    let mut sensors = world.sensors();
    let mut said = Vec::new();
    for step in 0..=27 {
        let millis = 980 + step * 20;
        world.now = millis + 20;
        let pushes = step > 25;
        let mut pushed = turned(millis, [0.0; 3]);
        if let Some(pushed) = pushed.as_mut().filter(|_| pushes) {
            pushed.value.specific_force_m_s2 = Some(DVec3::new(0.0, 0.0, -10.806_65));
        }
        world.attitudes = vec![pushed, turned(millis, [0.0; 3])];
        world.air = vec![at(millis, air(Some(90_000.0), None)); 2];
        said = world.step(&mut sensors).air;
        if step == 2 {
            let climb = body(said.first().expect("two units")).vertical_speed;
            assert_eq!(climb.state(), State::NoData, "40 ms are no start");
        }
    }
    let climbs: Vec<_> = (said.iter().map(body))
        .map(|air| air.vertical_speed.valid().map(|it| it.0))
        .collect();
    let [pushed, still] = climbs.as_slice() else {
        panic!("two units, not {climbs:?}");
    };
    // 40 ms of it are 0.04 m/s.
    close(*pushed, 7.87, 0.5);
    close(*still, 0.0, 1e-6);
}

#[test]
fn the_load_factor_is_felt_along_the_axis_of_the_aircraft() {
    // Two g toward the floor in a level turn, at 60 degrees of bank, and then more than a unit
    // can measure.
    let factor = |down_m_s2| {
        let mut world = World::new();
        let mut banked = turned(980, [0.0, 0.0, 60.0]);
        if let Some(banked) = &mut banked {
            banked.value.specific_force_m_s2 = Some(DVec3::new(0.0, 0.0, down_m_s2));
        }
        world.attitudes = vec![banked];
        let said = world.said();
        body(said.attitude.first().expect("one reference")).load_factor
    };
    close(factor(-19.613_3).valid().map(|it| it.0), 2.0, 1e-9);
    close(factor(4.903_325).valid().map(|it| it.0), -0.5, 1e-9);
    assert_eq!(factor(-200.0).state(), BEYOND);
}

/// What is told of the vertical speed at the first pressure, with satellites that find a climb
/// of 1000 ft a minute, or that have lost it.
fn first_climb(sensors: &mut Sensors, has_fix: bool) -> Option<f64> {
    let bounds = Bounds {
        horizontal_m: 3.0,
        vertical_m: 5.0,
    };
    let mut world = World::new();
    world.air = vec![at(1_000, air(Some(90_000.0), None))];
    world.fixes = vec![
        None,
        has_fix.then_some(SatelliteFix {
            at: sim(900),
            utc: UtcTime::from_unix_seconds(0.0),
            position: Geodetic::from_degrees(60.0, -30.0, 1_000.0),
            velocity_ned_m_s: DVec3::new(0.0, 0.0, -5.08),
            accuracy: bounds,
            protection: None,
            corrected: false,
            height_held: false,
        }),
    ];
    let said = world.step(sensors).air;
    let told = body(said.first().expect("one unit")).vertical_speed;
    told.valid().map(|it| it.0)
}

#[test]
fn the_satellites_begin_the_vertical_speed_only_where_a_deck_asks_for_it() {
    let by_itself = World::new().sensors();
    let asked = by_itself.clone().beginning_by_satellites();
    assert_eq!(first_climb(&mut by_itself.clone(), true), None);
    close(first_climb(&mut asked.clone(), true), 1_000.0, 1e-6);
    assert_eq!(first_climb(&mut asked.clone(), false), None);

    // A fix that is lost begins nothing, though its last message is not too old.
    let mut world = World::new();
    let mut lost = asked;
    first_climb(&mut lost, true);
    world.now = 1_600;
    world.air = vec![at(1_600, air(Some(90_000.0), None))];
    world.fixes = vec![None, None];
    let said = world.step(&mut lost).air;
    let told = body(said.first().expect("one unit")).vertical_speed;
    assert_eq!(told.state(), State::NoData);
}

#[test]
fn with_satellites_a_rewind_begins_anew_and_nothing_broken_is_kept() {
    let start = World::new().sensors().beginning_by_satellites();
    let run = |sensors: &mut Sensors| first_climb(sensors, true);
    let (mut first, mut again) = (start.clone(), start);
    run(&mut first);
    let mut later = World::new();
    later.now = 9_000;
    later.air = vec![at(9_000, air(Some(80_000.0), None))];
    later.step(&mut again);
    assert_ne!(again, first);
    again.hear(&Events::new().happen(ours(1_000), Of::Deck, Happening::Rewind));
    run(&mut again);
    assert_eq!(again, first);
    for down in [f64::NAN, f64::INFINITY, f64::MAX] {
        let mut sensors = World::new().sensors().beginning_by_satellites();
        let mut world = World::new();
        world.air = vec![at(1_000, air(Some(90_000.0), None))];
        world.fixes = vec![Some(SatelliteFix {
            at: sim(900),
            utc: UtcTime::from_unix_seconds(0.0),
            position: Geodetic::from_degrees(60.0, -30.0, 1_000.0),
            velocity_ned_m_s: DVec3::new(0.0, 0.0, down),
            accuracy: Bounds {
                horizontal_m: 3.0,
                vertical_m: 5.0,
            },
            protection: None,
            corrected: false,
            height_held: false,
        })];
        world.step(&mut sensors);
        assert_eq!(sensors, sensors.clone(), "{down}");
        let kept = format!("{sensors:?}");
        assert!(!kept.contains("NaN"), "{kept}");
    }
}
