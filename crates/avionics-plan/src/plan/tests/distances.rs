// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Courses, distances and gaps.

use avionics_base::legs::{Code, Given};

use super::*;

fn close(one: Option<f64>, other: f64) {
    assert!(
        one.is_some_and(|one| (one - other).abs() < 0.01),
        "{one:?} is not {other}"
    );
}

fn coded(code: Code, given: &Given) -> ProcedureLeg {
    ProcedureLeg {
        leg: Leg::coded(code, given).unwrap(),
        point: None,
    }
}

fn place(ident: &str, lat_deg: f64) -> Option<Fix> {
    let NavPoint { ident, at, .. } = fix(ident, lat_deg);
    Some(Fix { ident, at })
}

#[test]
fn each_leg_has_its_course_and_distance() {
    let plan = small(&mut numbers());
    let figures: Vec<_> = plan.figures().collect();
    let degree_nm = LatLon::new(0.0, 0.0).distance_nm(LatLon::new(1.0, 0.0));
    assert_eq!((figures[0].course_deg, figures[0].nm), (None, None));
    assert!(!figures[0].is_gap, "the plan begins there");
    close(figures[1].course_deg, 0.0);
    close(figures[1].nm, degree_nm);
    close(figures[3].nm, 2.0 * degree_nm);
    let all = plan.distance(0..4);
    assert!(all.is_whole);
    close(Some(all.nm), 4.0 * degree_nm);
    close(Some(plan.distance(2..3).nm), degree_nm);
    assert_eq!(plan.distance(9..12).nm, 0.0);
}

#[test]
fn a_leg_without_a_known_end_leaves_a_gap() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let climb = coded(
        Code::Va,
        &Given {
            course_deg: Some(30.0),
            altitude_ft: Some(800.0),
            ..Given::default()
        },
    );
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    let direct = ProcedureLeg {
        leg: Leg::direct(place("OUTA", 0.5).unwrap()),
        point: None,
    };
    plan.load(departure, &[climb, direct], numbers).unwrap();
    let figures: Vec<_> = plan.figures().collect();
    assert_eq!(figures[1].course_deg, Some(30.0));
    assert!(figures[1].nm.is_none() && figures[1].is_gap);
    // Neither course nor distance over the gap, though both places beside it are known.
    assert!(figures[2].course_deg.is_none() && figures[2].nm.is_none() && figures[2].is_gap);
    assert!(!figures[3].is_gap);
    let all = plan.distance(0..plan.legs().len());
    assert!(!all.is_whole);
    let degree_nm = LatLon::new(0.0, 0.0).distance_nm(LatLon::new(1.0, 0.0));
    close(Some(all.nm), 3.5 * degree_nm);
    assert!(plan.distance(3..6).is_whole, "the gap lies before it");
}

#[test]
fn the_missed_approach_is_not_on_the_way_to_the_landing() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(approach, &approach_legs(), numbers).unwrap();
    assert_eq!(plan.to_landing(), 0..6);
    let way = plan.distance(plan.to_landing());
    let degree_nm = LatLon::new(0.0, 0.0).distance_nm(LatLon::new(1.0, 0.0));
    assert!(way.is_whole);
    close(Some(way.nm), 4.0 * degree_nm);
    // The hold begins at its fix. It has a course and no length, and is no gap.
    let hold = plan.figures().last().unwrap();
    assert_eq!(
        (hold.course_deg, hold.nm, hold.is_gap),
        (Some(0.0), None, false)
    );
    assert!(plan.distance(0..plan.legs().len()).is_whole);
}

#[test]
fn a_hold_that_begins_elsewhere_is_a_gap() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let hold = Leg::hold(
        place("OUTA", 0.5).unwrap(),
        0.0,
        Side::Left,
        Length::Time(60.0),
    );
    let hold = ProcedureLeg {
        leg: hold,
        point: None,
    };
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(departure, &[hold], numbers).unwrap();
    assert!(plan.figures().nth(1).unwrap().is_gap);
}

#[test]
fn a_length_from_a_fix_leads_to_a_known_place() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let along = coded(
        Code::Fc,
        &Given {
            fix: place("AAAA", 0.0),
            course_deg: Some(0.0),
            length: Some(Length::Distance(12.0)),
            ..Given::default()
        },
    );
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(departure, &[along], numbers).unwrap();
    let way = plan.distance(0..3);
    let degree_nm = LatLon::new(0.0, 0.0).distance_nm(LatLon::new(1.0, 0.0));
    assert!(way.is_whole);
    close(Some(way.nm), degree_nm);
    close(plan.figures().nth(1).unwrap().nm, 12.0);
}

#[test]
fn an_arc_is_as_long_as_its_bend_and_begins_along_it() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    let centre = LatLon::new(0.0, 0.0);
    let from = centre.moved(0.0, 10.0);
    let to = centre.moved(90.0, 10.0);
    let start = NavPoint::new(Ident::new("AAAA").unwrap(), PointKind::Airport, from);
    plan.set_origin(Some(PlanEnd::at(start)), numbers).unwrap();
    let arc = coded(
        Code::Rf,
        &Given {
            fix: Some(Fix {
                ident: Ident::new("ENDS").unwrap(),
                at: to,
            }),
            centre: Some(centre),
            turn: Some(Side::Right),
            ..Given::default()
        },
    );
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(departure, &[arc], numbers).unwrap();
    let figures = plan.figures().nth(1).unwrap();
    close(figures.course_deg, 90.0);
    close(figures.nm, 10.0 * core::f64::consts::FRAC_PI_2);
}

#[test]
fn there_is_no_course_to_the_place_one_is_at() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(departure, &[leg("START", 0.0)], numbers).unwrap();
    let figures = plan.figures().nth(1).unwrap();
    assert_eq!((figures.course_deg, figures.nm), (None, Some(0.0)));
    assert!(!figures.is_gap);
}

#[test]
fn an_arc_that_ends_where_it_begins_is_no_circle() {
    let mut raised = 0;
    for at in 0..2_000 {
        let at = f64::from(at);
        let centre = LatLon::new(at.mul_add(0.07, -70.0), at.mul_add(0.17, -170.0));
        let on = centre.moved(at * 0.7, 12.0);
        // The same place but for the last digits, as two sources of data give it.
        let beside = LatLon::new(on.lat_deg + 1e-13, on.lon_deg - 1e-13);
        for turn in [Side::Left, Side::Right] {
            for (from, to) in [(on, on), (on, beside), (beside, on)] {
                let figures = arc(centre, turn, from, to);
                assert_eq!(figures.course_deg, None);
                assert!(figures.nm.is_some_and(|nm| nm < 1e-9), "{figures:?}");
                let turned = turn.sign() * (centre.course_deg(to) - centre.course_deg(from));
                raised += i32::from(turned < 0.0);
            }
        }
    }
    assert!(raised > 1_000, "the error below zero is met: {raised}");
}

#[test]
fn an_arc_most_of_the_way_round_stays_as_long_as_it_is() {
    let centre = LatLon::new(0.0, 0.0);
    let from = centre.moved(10.0, 12.0);
    let figures = arc(centre, Side::Right, from, centre.moved(9.0, 12.0));
    close(figures.nm, 12.0 * 359.0_f64.to_radians());
}

/// The figures of an arc behind a plan's first place.
fn arc(centre: LatLon, turn: Side, from: LatLon, to: LatLon) -> crate::LegFigures {
    let numbers = &mut numbers();
    let mut plan = Plan::<2>::new(RULES);
    let ident = Ident::new("AAAA").unwrap();
    let end = PlanEnd::at(NavPoint::new(ident, PointKind::Airport, from));
    let given = Given {
        fix: Some(Fix { ident, at: to }),
        centre: Some(centre),
        turn: Some(turn),
        ..Given::default()
    };
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load_at(end, departure, &[coded(Code::Rf, &given)], numbers)
        .unwrap();
    plan.figures().nth(1).unwrap()
}
