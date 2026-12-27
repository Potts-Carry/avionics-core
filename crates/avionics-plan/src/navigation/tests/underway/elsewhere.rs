// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! An aircraft that a simulator puts elsewhere, which no event tells of, and one that is not
//! looked at for a while.

use avionics_base::legs::Side;

use super::*;

/// In the turn at ONE from the leg north to the leg east: in its first half, which belongs to the
/// leg north, or in its second one.
fn in_the_turn(half: usize) -> Flight {
    let mut plan = corner();
    activate(&mut plan, 1, NOWHERE);
    let mut flight = Flight::new(plan, 0.0, 0.0, 0.0);
    flight.look();
    let to_go_nm = flight.plan.turn_ahead(&flight.moving()).unwrap().to_go_nm;
    assert!(flight.fly(to_go_nm + 0.1).is_empty());
    assert_eq!(
        flight.plan.turn_ahead(&flight.moving()),
        None,
        "in the turn"
    );
    if half == 2 {
        while flight.fly(STEP_NM).is_empty() {}
        assert!(flight.plan.flown().unwrap().is_turned_onto());
    }
    flight
}

impl Flight {
    /// Puts it there, and what it is guided along from then on.
    fn put(&mut self, lat_deg: f64, lon_deg: f64, track_deg: f64) -> crate::Guidance {
        self.at = LatLon::new(lat_deg, lon_deg);
        self.track_deg = track_deg;
        let _outcome = self.step();
        self.plan.guidance(self.at).unwrap()
    }
}

fn is_guided(guidance: &crate::Guidance, course_deg: f64, across_nm: f64) {
    let off_deg = wrap_180(guidance.shown_deg - course_deg);
    assert!(off_deg.abs() < 0.5, "{guidance:?}");
    let off_nm = guidance.across_nm.unwrap() - across_nm;
    assert!(off_nm.abs() < 0.05, "{guidance:?}");
    assert_eq!(guidance.needle.across_nm, guidance.across_nm);
}

#[test]
fn put_back_on_the_leg_it_is_guided_along_it_and_turns_again() {
    // By ten miles, and by little more than two.
    for lat_deg in [0.03, 0.15] {
        let mut flight = in_the_turn(1);
        is_guided(&flight.put(lat_deg, 0.0, 0.0), 0.0, 0.0);
        assert_eq!(flight.goal(), "ONE");
        let turn = flight.plan.turn_ahead(&flight.moving()).unwrap();
        assert!(turn.to_go_nm > 1.0 && turn.side == Side::Right, "{turn:?}");
        close(turn.change_deg / 90.0, 1.0);
        assert_eq!(flight.fly(turn.to_go_nm + 3.0), names(["EAST"]));
    }
}

#[test]
fn put_before_the_leg_it_is_guided_onto_it() {
    let mut flight = in_the_turn(1);
    let guidance = flight.put(-0.1, 0.05, 0.0);
    is_guided(&guidance, 0.0, 0.05 * degree_nm());
    assert!(guidance.is_to && guidance.to_go_nm > 17.0, "{guidance:?}");
    // Out of the second half of the turn the leg east is the one that is flown.
    let mut flight = in_the_turn(2);
    let guidance = flight.put(0.15, -0.1, 90.0);
    is_guided(&guidance, 90.0, 0.05 * degree_nm());
    assert_eq!(flight.goal(), "EAST");
    assert_eq!(flight.fly(20.0), names(["LAST"]));
}

#[test]
fn put_behind_the_leg_it_is_told_that_the_end_is_passed() {
    let mut flight = in_the_turn(1);
    let guidance = flight.put(0.35, 0.0, 0.0);
    is_guided(&guidance, 0.0, 0.0);
    assert!(!guidance.is_to && guidance.to_go_nm < -8.0, "{guidance:?}");
    assert_eq!(flight.goal(), "ONE");
    assert_eq!(flight.fly(1.0), names([]));
}

#[test]
fn put_onto_the_next_leg_it_goes_on_along_that() {
    for half in [1, 2] {
        let mut flight = in_the_turn(half);
        is_guided(&flight.put(0.2, 0.1, 90.0), 90.0, 0.0);
        assert_eq!(flight.goal(), "EAST");
        assert_eq!(flight.fly(7.0), names(["LAST"]));
    }
    // One that crosses the leg east does not fly along it.
    let mut flight = in_the_turn(1);
    flight.put(0.2, 0.1, 0.0);
    assert_eq!(flight.goal(), "ONE");
}

#[test]
fn a_long_gap_between_two_steps_loses_no_leg() {
    // From a few seconds to two minutes, begun shortly before the turn at ONE.
    for gap_nm in [0.3, 0.9, 1.3, 1.8, 2.4, 3.0, 4.0] {
        let mut seen = in_the_turn(1);
        let mut unseen = seen.clone();
        seen.fly(gap_nm);
        (unseen.at, unseen.track_deg) = (seen.at, seen.track_deg);
        let _outcome = seen.step();
        let _outcome = unseen.step();
        assert_eq!(unseen.goal(), seen.goal(), "{gap_nm}");
        let [seen, unseen] = [seen, unseen].map(|flight| flight.plan.guidance(flight.at).unwrap());
        assert!((seen.shown_deg - unseen.shown_deg).abs() < 0.1, "{gap_nm}");
        assert!(
            (seen.to_go_nm - unseen.to_go_nm).abs() < 0.1,
            "{gap_nm} {seen:?} {unseen:?}"
        );
    }
}

#[test]
fn a_gap_that_begins_before_the_turn_loses_no_leg() {
    for before_nm in [0.2, 1.0, 3.0] {
        for gap_nm in [1.5, 2.5, 4.0, 6.0, 9.0] {
            let mut plan = corner();
            activate(&mut plan, 1, NOWHERE);
            let mut seen = Flight::new(plan, 0.0, 0.0, 0.0);
            seen.look();
            let to_go_nm = seen.plan.turn_ahead(&seen.moving()).unwrap().to_go_nm;
            seen.fly(to_go_nm - before_nm);
            let mut unseen = seen.clone();
            seen.fly(gap_nm);
            (unseen.at, unseen.track_deg) = (seen.at, seen.track_deg);
            let _outcome = seen.step();
            let _outcome = unseen.step();
            assert_eq!(unseen.goal(), seen.goal(), "{before_nm} {gap_nm}");
            let [seen, unseen] =
                [seen, unseen].map(|flight| flight.plan.guidance(flight.at).unwrap());
            assert!(
                (seen.to_go_nm - unseen.to_go_nm).abs() < 0.1,
                "{before_nm} {gap_nm}"
            );
        }
    }
}

#[test]
fn put_elsewhere_on_the_way_onto_a_course_it_joins_from_there() {
    let mut flight = Flight::new(small(), 0.8, -0.1, 0.0);
    flight.command(&PlanCommand::DirectTo {
        leg: id(&flight.plan, 1),
        direct: Direct {
            course_deg: Some(45.0),
            altitude: None,
        },
    });
    flight.look();
    let guidance = flight.put(0.7, -0.6, 90.0);
    let about = flight.at.about(LatLon::new(1.0, 0.0), 45.0);
    assert!((guidance.needle.across_nm.unwrap() - about.across_nm).abs() < 0.01);
    // It leads on from where the aircraft is.
    assert!(guidance.across_nm.unwrap().abs() < 0.01, "{guidance:?}");
    assert_eq!(flight.fly(45.0), names(["TWO"]));
}

#[test]
fn a_leg_whose_end_was_behind_already_is_not_over_after_a_gap() {
    let mut plan = small();
    activate(&mut plan, 1, NOWHERE);
    // The crew has activated a leg that ends behind the aircraft.
    let mut flight = Flight::new(plan, 1.2, 0.0, 0.0);
    flight.look();
    assert!(!flight.put(1.4, 0.0, 0.0).is_to);
    assert_eq!(flight.goal(), "ONE");
}

#[test]
fn the_missed_approach_point_is_not_flown_past_unseen() {
    let mut plan = with_approach(RULES);
    activate(&mut plan, 5, NOWHERE);
    let mut flight = Flight::new(plan, 3.95, 0.0, 0.0);
    flight.look();
    let to_go_nm = flight.plan.guidance(flight.at).unwrap().to_go_nm;
    let beyond_deg = (to_go_nm + 2.0) / degree_nm();
    flight.put(3.95 + beyond_deg, 0.0, 0.0);
    assert_eq!(flight.plan.waits(), Some(Waits::AtMissedPoint));
}
