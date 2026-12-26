// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use avionics_base::readings::{Position, Track};

use super::*;

fn fix() -> SatelliteFix {
    let bounds = Bounds {
        horizontal_m: 3.048,
        vertical_m: 5.0,
    };
    SatelliteFix {
        at: sim(800),
        utc: UtcTime::from_unix_seconds(0.0),
        // 60 m of it are the sea over the ellipsoid.
        position: Geodetic::from_degrees(60.0, -30.0, 60.0 + 304.8),
        velocity_ned_m_s: DVec3::new(0.0, -100.0, -5.08),
        accuracy: bounds,
        protection: Some(bounds),
        corrected: true,
        height_held: false,
    }
}

fn said(fix: SatelliteFix) -> (Position, Track) {
    let mut world = World::new();
    world.fixes = vec![None, Some(fix)];
    let said = world.said();
    let (places, tracks) = (&said.position, &said.track);
    let ([place], [track]) = (places.as_slice(), tracks.as_slice()) else {
        panic!("one receiver has a fix, not {said:?}");
    };
    assert_eq!((place.at(), track.at()), (ours(800), ours(800)));
    assert_eq!(place.from().unit().number, 2);
    (body(place), body(track))
}

#[test]
fn a_fix_says_where_the_aircraft_is_and_goes() {
    let (place, track) = said(fix());
    close(place.latitude.valid().map(|it| it.0), 60.0, 1e-9);
    close(place.longitude.valid().map(|it| it.0), -30.0, 1e-9);
    close(place.height_above_sea.valid().map(|it| it.0), 1_000.0, 1e-6);
    close(place.vertical_speed.valid().map(|it| it.0), 1_000.0, 1e-6);
    close(place.accuracy.valid().map(|it| it.0), 10.0, 1e-9);
    assert_eq!(place.is_corrected.known(), Some(true));
    assert_eq!(place.is_vouched_for.known(), Some(true));
    close(track.true_track.valid().map(|it| it.0), 270.0, 1e-9);
    close(track.ground_speed.valid().map(|it| it.0), 194.384, 1e-3);
}

#[test]
fn a_fix_without_a_height_of_its_own_has_none() {
    let (place, _) = said(SatelliteFix {
        height_held: true,
        protection: None,
        ..fix()
    });
    assert_eq!(place.height_above_sea.state(), State::NoData);
    assert_eq!(place.vertical_speed.state(), State::NoData);
    assert_eq!(place.latitude.state(), State::Valid);
    assert_eq!(place.is_vouched_for.known(), Some(false));
}

#[test]
fn an_aircraft_that_stands_has_a_speed_and_no_track() {
    let (_, track) = said(SatelliteFix {
        velocity_ned_m_s: DVec3::new(0.3, 0.3, 0.0),
        ..fix()
    });
    assert_eq!(track.true_track.state(), State::NoData);
    assert_eq!(track.ground_speed.state(), State::Valid);
    // A little to the west of north is no 360.
    let (_, track) = said(SatelliteFix {
        velocity_ned_m_s: DVec3::new(100.0, -1e-17, 0.0),
        ..fix()
    });
    close(track.true_track.valid().map(|it| it.0), 0.0, 0.0);
}

/// 31 December 2026, half a second before midnight.
const LAST_HALF_S: f64 = 1_798_761_599.5;

fn at_utc(at_ms: u64, unix_s: f64) -> SatelliteFix {
    SatelliteFix {
        at: sim(at_ms),
        utc: UtcTime::from_unix_seconds(unix_s),
        ..fix()
    }
}

fn unix_s(said: &Sensed) -> Vec<(Time, Option<f64>)> {
    let messages = said.readings().utc.iter();
    messages.map(|it| (it.at(), body(it).unix_s())).collect()
}

#[test]
fn each_receiver_gives_the_time_of_its_own_fix() {
    let mut world = World::new();
    world.fixes = vec![
        Some(at_utc(800, LAST_HALF_S)),
        None,
        Some(at_utc(900, LAST_HALF_S + 1.0)),
    ];
    let said = world.said();
    let wanted = [
        (ours(800), Some(LAST_HALF_S)),
        (ours(900), Some(LAST_HALF_S + 1.0)),
    ];
    assert_eq!(unix_s(&said), wanted, "none from the one without a fix");
    let numbers = said.readings().utc.iter().map(|it| it.from().unit().number);
    assert!(numbers.eq([1, 3]));
}

#[test]
fn the_time_stands_while_there_is_no_new_fix_and_goes_back_with_a_rewind() {
    let mut world = World::new();
    let mut sensors = world.sensors();
    world.fixes = vec![Some(at_utc(800, LAST_HALF_S))];
    let first = unix_s(&world.step(&mut sensors));
    world.fixes = vec![None];
    assert_eq!(unix_s(&world.step(&mut sensors)), first, "it grows old");
    sensors.hear(&Events::new().happen(ours(100), Of::Deck, Happening::Rewind));
    assert_eq!(unix_s(&world.step(&mut sensors)), []);
    world.fixes = vec![Some(at_utc(100, LAST_HALF_S - 0.7))];
    let again = [(ours(100), Some(LAST_HALF_S - 0.7))];
    assert_eq!(unix_s(&world.step(&mut sensors)), again);
}
