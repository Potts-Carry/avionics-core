// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn heard() -> Satellite {
    Satellite {
        elevation: Reading::measured(45.0, range((-90.0, 90.0))),
        azimuth: Reading::measured(270.0, range(ALL_ROUND)),
        signal: Reading::measured(41.5, range((0.0, 100.0))),
        reception: Reading::told(Reception::Used),
        is_corrected: Reading::told(true),
        ..Satellite::of(7)
    }
}

fn states(told: Satellite) -> [State; 5] {
    [
        told.elevation.state(),
        told.azimuth.state(),
        told.signal.state(),
        told.reception.state(),
        told.is_corrected.state(),
    ]
}

#[test]
fn a_satellite_grows_old_like_a_place_and_keeps_its_number() {
    grows_old(heard(), states);
    let late = after(Duration::from_secs(60));
    assert_eq!(message(heard()).read_at(late).satellite, 7);
}

#[test]
fn of_a_satellite_that_is_only_named_nothing_is_known() {
    assert_eq!(states(Satellite::of(7)), [State::NoData; 5]);
    assert_eq!(Readings::NONE.satellites, []);
}
