// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is an ordinary flight along a leg, and what is not.

use crate::earth::LatLon;
use crate::legs::trial::{Tour, Trial};
use crate::legs::{Code, Flown, Given, Leg, Length, Moving, Pair, Side, Wind};

use super::{PLACES, SPEEDS_KT, TURNING, WINDS, fix};

const DT_S: f64 = 0.25;
/// As a display asks for it: a point is flown over within this.
const NEAR_NM: f64 = 1.0;
const STRONG: [Wind; 2] = [
    Wind {
        from_deg: 200.0,
        kt: 60.0,
    },
    Wind {
        from_deg: 320.0,
        kt: 60.0,
    },
];

/// Corners of 90, 60 and 120 degrees, a point that is flown over, a course that is to be joined,
/// a hold flown round once, and the way on.
fn tour(at: LatLon) -> std::vec::Vec<Leg> {
    let mut legs = std::vec::Vec::from([Leg::track(fix("A", at))]);
    let mut place = at;
    for (ident, course_deg) in [("B", 90.0), ("C", 30.0), ("D", 150.0), ("E", 240.0)] {
        place = place.moved(course_deg, 9.0);
        legs.push(Leg::track(fix(ident, place)));
    }
    legs[2].overfly = true;
    place = place.moved(200.0, 14.0);
    legs.push(Leg::course(fix("F", place), 170.0));
    legs.push(Leg::hold(
        fix("F", place),
        170.0,
        Side::Right,
        Length::Distance(4.0),
    ));
    legs.push(Leg::track(fix("G", place.moved(100.0, 12.0))));
    legs
}

fn moving(aircraft: &Trial) -> Moving {
    Moving {
        near_nm: NEAR_NM,
        ..aircraft.moving(TURNING)
    }
}

/// Flies the tour and looks at it every `gap` steps only. How often it was taken for an aircraft
/// that has been put elsewhere.
fn alarms(at: LatLon, airspeed_kt: f64, wind: Wind, gap: usize) -> usize {
    let legs = tour(at);
    let mut aircraft = Trial::new(at.moved(180.0, 9.0), 0.0, airspeed_kt, wind);
    let mut flown = Tour::from_here(&legs, 0, &moving(&aircraft)).expect("a leg");
    let mut alarms = 0;
    let mut looks_held = 0;
    for step in 0..60_000 {
        if step % gap == 0 {
            let pair = Pair {
                leg: &legs[flown.leg()],
                next: legs.get(flown.leg() + 1),
            };
            alarms += usize::from(flown.is_elsewhere(pair, &moving(&aircraft)));
            flown.step(&legs, &moving(&aircraft));
            looks_held += usize::from(flown.is_holding());
            // The crew leaves the hold after ten minutes.
            if looks_held * gap == 2_400 {
                assert!(flown.leave_hold(&legs, &moving(&aircraft)));
            }
        }
        if flown.leg() + 1 == legs.len() && flown.to_go_nm(aircraft.at) <= 0.0 {
            return alarms;
        }
        let steer = flown
            .steer(&legs, aircraft.at)
            .expect("something to follow");
        aircraft.steer(steer, DT_S);
    }
    panic!(
        "leg {} has no end at {airspeed_kt} knots: {flown:?} {aircraft:?}",
        flown.leg()
    );
}

#[test]
fn no_ordinary_flight_is_taken_for_one_that_was_put_elsewhere() {
    for at in PLACES {
        for airspeed_kt in SPEEDS_KT {
            for wind in WINDS.into_iter().chain(STRONG) {
                // At every step, and every five seconds.
                for gap in [1, 20] {
                    let alarms = alarms(at, airspeed_kt, wind, gap);
                    assert_eq!(alarms, 0, "{at:?} {airspeed_kt} {wind:?} {gap}");
                }
            }
        }
    }
}

/// Two navigators in one aircraft: the one that steers it looks at every step, and the other one
/// but once in `gap` steps. Neither loses a leg.
fn fly_with_gaps(legs: &[Leg], mut aircraft: Trial, gap: usize) {
    let start = moving(&aircraft);
    let mut seen = Tour::from_here(legs, 0, &start).expect("a leg");
    let mut unseen = seen.clone();
    let mut behind = 0;
    for step in 0..60_000 {
        let now = moving(&aircraft);
        seen.step(legs, &now);
        if step % gap == 0 {
            unseen.step(legs, &now);
            // Where one leg goes over into the next they may differ once.
            behind = if unseen.leg() == seen.leg() {
                0
            } else {
                behind + 1
            };
            assert!(
                behind < 2,
                "{gap} {} {}\n{unseen:?}\n{aircraft:?}",
                seen.leg(),
                unseen.leg()
            );
        }
        if seen.leg() + 1 == legs.len() && seen.row().open {
            // Nothing ends the last one, and both have come to it.
            if unseen.leg() == seen.leg() {
                return;
            }
        } else if seen.leg() + 1 == legs.len() && seen.to_go_nm(aircraft.at) <= 1.0 {
            assert_eq!(unseen.leg(), seen.leg());
            let off_nm = unseen.to_go_nm(aircraft.at) - seen.to_go_nm(aircraft.at);
            assert!(off_nm.abs() < 0.2, "{gap} {off_nm}");
            return;
        }
        let steer = seen.steer(legs, aircraft.at).expect("something to follow");
        aircraft.steer(steer, DT_S);
    }
    panic!("leg {} has no end", seen.leg());
}

#[test]
fn an_ordinary_flight_with_long_gaps_loses_no_leg_and_no_turn() {
    let given = Given {
        course_deg: Some(300.0),
        ..Given::default()
    };
    for at in PLACES {
        let whole = tour(at);
        let mut onto_heading = std::vec::Vec::from([whole[0].clone(), whole[1].clone()]);
        onto_heading.push(Leg::coded(Code::Vm, &given).expect("a leg"));
        // A point on a straight line, where nothing turns.
        let along = [6.0, 12.0, 20.0, 30.0].map(|nm| Leg::track(fix("S", at.moved(0.0, nm))));
        for airspeed_kt in SPEEDS_KT {
            for wind in WINDS.into_iter().chain(STRONG) {
                let aircraft = Trial::new(at.moved(180.0, 9.0), 0.0, airspeed_kt, wind);
                // Ten seconds, half a minute, one minute and a minute and a half.
                for gap in [40, 120, 240, 360] {
                    fly_with_gaps(&whole[..6], aircraft, gap);
                    fly_with_gaps(&onto_heading, aircraft, gap);
                    fly_with_gaps(&along, aircraft, gap);
                }
            }
        }
    }
}

/// At `at` in calm air, for a flight at `airspeed_kt`.
fn there(at: LatLon, track_deg: f64, airspeed_kt: f64) -> Moving {
    moving(&Trial::new(at, track_deg, airspeed_kt, WINDS[0]))
}

#[test]
fn on_a_turn_and_little_beside_it_an_aircraft_is_not_elsewhere() {
    let at = PLACES[0];
    // Fast, on a heading that is turned to the long way round: the turn leads back behind the
    // place where it began.
    let given = Given {
        course_deg: Some(270.0),
        turn: Some(Side::Right),
        ..Given::default()
    };
    let leg = Leg::coded(Code::Vm, &given).expect("a leg");
    let pair = Pair {
        leg: &leg,
        next: None,
    };
    let start = there(at, 0.0, 250.0);
    let flown = Flown::from_here(pair, &start)
        .expect("room")
        .expect("a turn");
    let turn = *flown.piece().expect("a turn");
    let radius_nm = start.pace.radius_nm();
    assert!(radius_nm > 1.5 && turn.length_nm() > 4.0 * radius_nm);
    let south = turn.place(turn.length_nm() * 0.75);
    assert!(south.about(at, 0.0).along_nm < -NEAR_NM);
    assert!(!flown.is_elsewhere(pair, &there(south, 200.0, 250.0)));
    // One that has not turned with it is not elsewhere yet, and then it is.
    for (ahead_nm, is_elsewhere) in [(radius_nm + 1.5, false), (6.0 * radius_nm, true)] {
        let ahead = there(at.moved(0.0, ahead_nm), 0.0, 250.0);
        assert_eq!(flown.is_elsewhere(pair, &ahead), is_elsewhere, "{ahead_nm}");
    }
}

#[test]
fn beside_no_piece_it_follows_the_line_of_the_leg() {
    let at = PLACES[0];
    let leg = Leg::course(fix("TO", at), 45.0);
    let pair = Pair {
        leg: &leg,
        next: None,
    };
    let start = there(at.moved(200.0, 14.0), 0.0, 120.0);
    let mut flown = Flown::from_here(pair, &start)
        .expect("room")
        .expect("a line");
    let last = flown.row().segments.len() - 1;
    assert!(last > 1);
    flown.find(&leg, &there(at.moved(90.0, 20.0), 0.0, 120.0));
    assert_eq!(flown.piece, last);
    // Beside one it is that one.
    let on_its_way = flown.row().segments[1].place(1.0);
    flown.find(&leg, &there(on_its_way, 0.0, 120.0));
    assert_eq!(flown.piece, 1);
}
