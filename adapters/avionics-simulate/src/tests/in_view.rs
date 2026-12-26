// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use avionics_base::readings::{Reception, UnitKind};
use sim_gnss::Stage;

use super::*;

/// One in the west, in use.
fn satellite(prn: u8) -> SatelliteInView {
    SatelliteInView {
        prn,
        elevation_rad: 30_f64.to_radians(),
        azimuth_rad: (-90_f64).to_radians(),
        cn0_db_hz: Some(41.5),
        stage: Stage::Used,
        corrected: true,
    }
}

/// Of each satellite its receiver, its number and when that was so.
fn told(said: &Sensed) -> Vec<(u8, u8, Time)> {
    let messages = said.readings().satellites.iter();
    messages
        .map(|it| (it.from().unit().number, body(it).satellite, it.at()))
        .collect()
}

#[test]
fn a_receiver_tells_where_a_satellite_stands_and_how_strong_it_is() {
    let mut world = World::new();
    world.fixes = vec![None];
    world.in_view = vec![vec![satellite(7)]];
    let said = world.said();
    assert_eq!(told(&said), [(1, 7, ours(1_000))], "without a fix too");
    let [message] = said.readings().satellites else {
        panic!("one satellite, not {said:?}");
    };
    assert_eq!(message.from().unit().kind, UnitKind::SatelliteReceiver);
    let it = body(message);
    close(it.elevation.valid().map(|it| it.0), 30.0, 1e-9);
    close(it.azimuth.valid().map(|it| it.0), 270.0, 1e-9);
    close(it.signal.valid().map(|it| it.0), 41.5, 0.0);
    assert_eq!(it.is_corrected.known(), Some(true));
}

#[test]
fn a_satellite_that_is_not_heard_has_a_place_and_no_signal() {
    for (stage, reception) in [
        (Stage::Sought, Reception::Sought),
        (Stage::Collecting, Reception::Collecting),
        (Stage::Ready, Reception::Ready),
        (Stage::Used, Reception::Used),
        (Stage::Excluded, Reception::Excluded),
    ] {
        let mut world = World::new();
        world.fixes = vec![None];
        world.in_view = vec![vec![SatelliteInView {
            cn0_db_hz: None,
            stage,
            corrected: false,
            ..satellite(7)
        }]];
        let said = world.said();
        let it = body(said.readings().satellites.first().expect("a satellite"));
        assert_eq!(it.reception.known(), Some(reception));
        assert_eq!(it.signal.state(), State::NoData);
        assert_eq!(it.elevation.state(), State::Valid);
        assert_eq!(it.is_corrected.known(), Some(false));
    }
}

#[test]
fn what_cannot_be_true_has_failed() {
    let mut world = World::new();
    world.fixes = vec![None];
    world.in_view = vec![vec![SatelliteInView {
        elevation_rad: 2.0,
        azimuth_rad: f64::NAN,
        cn0_db_hz: Some(-1.0),
        ..satellite(7)
    }]];
    let said = world.said();
    let it = body(said.readings().satellites.first().expect("a satellite"));
    assert_eq!((it.elevation.state(), it.signal.state()), (BEYOND, BEYOND));
    assert!(matches!(it.azimuth.state(), State::Failed(_)));
}

#[test]
fn a_satellite_that_has_set_is_gone_and_those_of_a_silent_receiver_grow_old() {
    let mut world = World::new();
    let mut sensors = world.sensors();
    world.fixes = vec![None, None];
    world.in_view = vec![vec![satellite(3), satellite(7)], vec![satellite(7)]];
    let at = ours(1_000);
    assert_eq!(
        told(&world.step(&mut sensors)),
        [(1, 3, at), (1, 7, at), (2, 7, at)]
    );
    // One has set for the first, and a new one has risen.
    world.now = 1_010;
    world.in_view = vec![vec![satellite(7), satellite(9)], vec![satellite(7)]];
    let at = ours(1_010);
    assert_eq!(
        told(&world.step(&mut sensors)),
        [(1, 7, at), (1, 9, at), (2, 7, at)]
    );
    // The second is there no more.
    world.now = 1_020;
    world.fixes = vec![None];
    world.in_view = vec![Vec::new()];
    assert_eq!(told(&world.step(&mut sensors)), [(2, 7, at)]);
    sensors.hear(&Events::new().happen(ours(100), Of::Deck, Happening::Rewind));
    assert_eq!(told(&world.step(&mut sensors)), []);
}
