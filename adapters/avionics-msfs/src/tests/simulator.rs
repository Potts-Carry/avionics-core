// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is asked for, and that nobody sees what was told.

use std::collections::BTreeSet;

use super::*;
use crate::simulator::{Event, NotSent};

fn names(fitted: &Installation) -> Vec<String> {
    let variables = fitted.wanted().variables;
    variables.into_iter().map(|asked| asked.name).collect()
}

#[test]
fn each_variable_is_asked_for_once_and_only_when_it_is_fitted() {
    let bare = Installation {
        attitude: AttitudeUnit {
            buses: None,
            ..installation().attitude
        },
        coms: 0,
        navs: 0,
        buses: &[],
        pitch_trim: false,
        ..installation()
    };
    let asked = names(&bare);
    for part in ["COM ", "NAV ", "ELECTRICAL", "ENG ", "FUEL", "TRIM"] {
        assert!(!asked.iter().any(|name| name.starts_with(part)), "{part}");
        assert!(!asked.iter().any(|name| name.contains("TRIM")));
    }
    let full = Installation {
        // The unit hangs on one of them, which is not asked for twice.
        buses: &[1, 2, 1],
        powerplant: powerplant(),
        ..installation()
    };
    let asked = names(&full);
    let each: BTreeSet<_> = asked.iter().collect();
    assert_eq!(each.len(), asked.len());
    for name in [
        "COM ACTIVE FREQUENCY:2",
        "NAV AVAILABLE:1",
        "ELECTRICAL BUS VOLTAGE:2",
        "ENG CYLINDER HEAD TEMPERATURE:1",
        "FUEL RIGHT QUANTITY",
        "ELEVATOR TRIM DOWN LIMIT",
    ] {
        assert!(asked.iter().any(|asked| asked == name), "{name}");
    }
    assert!(!asked.iter().any(|name| name == "TURB ENG N1:1"));
}

/// The stand-in has a unit of its own for every variable, and refuses any other.
#[test]
fn the_simulator_knows_all_that_is_asked_for() {
    let fitted = Installation {
        powerplant: powerplant(),
        ..installation()
    };
    let (mut stand_in, mut way) = started(&fitted);
    let told = frame(&mut stand_in, &mut way);
    let asked = names(&fitted);
    assert_eq!(told.values().len(), asked.len());
    let unknown = asked.iter().zip(told.values());
    let unknown = unknown.filter_map(|(name, value)| value.is_none().then_some(name));
    assert_eq!(unknown.collect::<Vec<_>>(), Vec::<&String>::new());
}

#[test]
fn a_frame_that_is_too_short_lacks_the_rest() {
    let sensed = Sensors::new(installation()).sense_at(
        &Record::read(&Frame::new(vec![Some(1.0)]), &installation()),
        AT,
    );
    let readings = sensed.readings();
    let speed = readings.air[0].read_at(AT).airspeed;
    assert_eq!(speed.state(), State::NoData);
}

#[test]
fn nothing_prints_what_was_told() {
    let (mut stand_in, mut way) = started(&installation());
    stand_in.lie(12.345, 0.0);
    let told = frame(&mut stand_in, &mut way);
    let printed = format!("{told:?} {:?}", Record::read(&told, &installation()));
    assert!(!printed.contains("12.3"), "{printed}");
    let count = installation().wanted().variables.len();
    assert!(printed.contains(&format!("values: {count}")), "{printed}");
}

#[test]
fn an_event_that_was_not_asked_for_is_not_sent() {
    let (stand_in, mut way) = started(&installation());
    let event = Event {
        name: "AUTOPILOT_ON",
        value: 1,
    };
    assert_eq!(way.send(event), Err(NotSent));
    assert_eq!(stand_in.events(), []);
}
