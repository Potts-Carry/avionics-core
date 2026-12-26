// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use core::mem::size_of;

use super::*;

/// The three longest names of airports in the public data of the world.
#[test]
fn the_longest_names_of_airports_have_room() {
    for (name, bytes) in [
        (
            "Rio Grande do Norte/São Gonçalo do Amarante–Governador Aluízio Alves International \
             Airport",
            95,
        ),
        (
            "Commander in Chief of FALINTIL, Kay Rala Xanana Gusmão, International Airport",
            78,
        ),
        (
            "São Paulo/Guarulhos–Governor André Franco Montoro International Airport",
            75,
        ),
    ] {
        assert_eq!(name.len(), bytes);
        assert_eq!(PlaceName::new(name).as_deref(), Ok(name));
    }
}

/// They are handed over by value, also where the stack is small.
#[test]
fn a_point_and_a_leg_of_an_airway_stay_small() {
    assert!(size_of::<NavPoint>() <= 256);
    assert!(size_of::<AirwayLeg<'_>>() <= 544);
}

/// A kind is written as its number: one that is new comes last and leaves the others theirs.
#[test]
fn the_kinds_of_an_airports_ground_keep_their_numbers() {
    for (kind, number) in [
        (SurfaceKind::Taxiway, 0),
        (SurfaceKind::Ramp, 1),
        (SurfaceKind::DeicingPad, 2),
        (SurfaceKind::HotSpot, 3),
        (SurfaceKind::HoldLine, 4),
        (SurfaceKind::InstrumentHoldLine, 5),
        (SurfaceKind::TaxiwayName, 6),
        (SurfaceKind::Building, 7),
    ] {
        assert_eq!(postcard::to_stdvec(&kind).expect("bytes"), [number]);
    }
}
