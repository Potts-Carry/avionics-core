// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use avionics_base::readings::{Part, Source, UnitKind, Variation};

use super::*;

fn fix_at(millis: u64, lat_deg: f64, lon_deg: f64) -> SatelliteFix {
    let bounds = Bounds {
        horizontal_m: 3.0,
        vertical_m: 5.0,
    };
    SatelliteFix {
        at: sim(millis),
        utc: UtcTime::from_unix_seconds(0.0),
        position: Geodetic::from_degrees(lat_deg, lon_deg, 500.0),
        velocity_ned_m_s: DVec3::ZERO,
        accuracy: bounds,
        protection: None,
        corrected: false,
        height_held: false,
    }
}

fn variation(world: &World) -> Message<Variation> {
    let said = world.said();
    said.readings().variation.expect("a receiver has a fix")
}

#[test]
fn it_is_the_one_by_which_the_simulator_turns_its_headings() {
    let mut told = 0;
    for lat_deg in (-90..=90).step_by(5).map(f64::from) {
        for lon_deg in (-180..180).step_by(15).map(f64::from) {
            let fix = fix_at(800, lat_deg, lon_deg);
            let mut world = World::new();
            world.fixes = vec![Some(fix)];
            let ours = body(&variation(&world)).east;
            match sim_indicate::magnetic_variation_rad(fix.position) {
                Some(east_rad) => {
                    close(ours.valid().map(|it| it.0), east_rad.to_degrees(), 1e-9);
                    told += 1;
                }
                None => assert_eq!(ours.state(), State::NoData, "{lat_deg} {lon_deg}"),
            }
        }
    }
    assert!(told > 500, "only {told} places have one");
}

#[test]
fn it_lies_to_the_west_on_the_east_coast_of_america() {
    let mut world = World::new();
    world.fixes = vec![Some(fix_at(800, 39.1, -75.5))];
    close(
        body(&variation(&world)).east.valid().map(|it| it.0),
        -12.0,
        0.6,
    );
}

#[test]
fn it_rests_on_the_first_receiver_with_a_fix() {
    let mut world = World::new();
    world.fixes = vec![
        None,
        Some(fix_at(800, 39.1, -75.5)),
        Some(fix_at(900, 47.0, 8.0)),
    ];
    let message = variation(&world);
    assert_eq!(message.at(), ours(800));
    let Source::Part { part, unit } = message.from() else {
        panic!("no unit measures it: {message:?}");
    };
    assert_eq!(part, Part::FieldModel);
    assert_eq!((unit.kind, unit.number), (UnitKind::SatelliteReceiver, 2));
}

#[test]
fn without_a_fix_it_grows_old() {
    let mut world = World::new();
    let mut sensors = world.sensors();
    world.fixes = vec![Some(fix_at(800, 39.1, -75.5))];
    let before = world.step(&mut sensors).variation;
    world.now = 9_000;
    world.fixes = vec![None];
    assert_eq!(world.step(&mut sensors).variation, before);
    let message = before.expect("there was a fix");
    assert_eq!(message.read_at(ours(800)).east.state(), State::Valid);
    assert_ne!(message.read_at(ours(9_000)).east.state(), State::Valid);
}
