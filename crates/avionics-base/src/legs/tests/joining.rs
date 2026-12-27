// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The line of a leg while the aircraft is still on its way onto it.

use crate::earth::{LatLon, wrap_180};
use crate::legs::{Begin, Code, Flown, Given, Leg, Pair, Side};

use super::{PLACES, fix, pace};

const COURSE_DEG: f64 = 45.0;

fn taken_up(leg: &Leg, next: Option<&Leg>, begin: &Begin) -> Flown {
    let flown = Flown::take_up(Pair { leg, next }, begin, &pace(120.0));
    flown.expect("room for its pieces").expect("a line")
}

/// On every piece of the way: the place where it begins, and there the course of the line that
/// lies ahead and how far to its right that place is.
fn ahead(flown: &Flown) -> std::vec::Vec<(LatLon, Option<(f64, f64)>)> {
    let mut flown = flown.clone();
    let mut told = std::vec::Vec::new();
    for piece in 0..flown.row().segments.len() {
        flown.piece = piece;
        let at = flown.row().segments[piece].start();
        let line = flown.line_ahead(at);
        told.push((at, line.map(|line| (line.course_deg, line.across_nm))));
    }
    told
}

#[test]
fn a_course_is_ahead_until_it_is_met() {
    for at in PLACES {
        let leg = Leg::course(fix("TO", at), COURSE_DEG);
        // South of it on the way north: a line, and a turn onto the course.
        let begin = Begin::from(at.moved(200.0, 14.0), 0.0);
        let told = ahead(&taken_up(&leg, None, &begin));
        assert!(told.len() > 2, "{told:?}");
        let (last, before) = told.split_last().expect("pieces");
        assert_eq!(last.1, None);
        for (place, line) in before {
            let (course_deg, across_nm) = line.expect("a line ahead");
            let about = place.about(at, COURSE_DEG);
            assert!((across_nm - about.across_nm).abs() < 1e-9);
            // The course of a line changes along it, most of all far north.
            assert!(
                wrap_180(course_deg - COURSE_DEG).abs() < 1.0,
                "{course_deg}"
            );
        }
        let (_, first) = before[0];
        assert!(first.expect("a line ahead").1 > 5.0);
    }
}

#[test]
fn a_course_that_is_met_no_more_before_its_fix_stays_the_line() {
    let at = PLACES[0];
    let leg = Leg::course(fix("TO", at), COURSE_DEG);
    // Abeam of the fix and a mile off, on the way across: straight to the fix.
    let begin = Begin::from(at.moved(COURSE_DEG + 90.0, 2.0), COURSE_DEG - 90.0);
    let told = ahead(&taken_up(&leg, None, &begin));
    assert!(!told.is_empty());
    for (place, line) in told {
        let across_nm = place.about(at, COURSE_DEG).across_nm;
        assert!((line.expect("the line").1 - across_nm).abs() < 1e-9);
    }
    // The turn at the end leads onto the next leg, and does not belong to it.
    let next = Leg::track(fix("ON", at.moved(COURSE_DEG - 30.0, 9.0)));
    let told = ahead(&taken_up(&leg, Some(&next), &begin));
    let (corner, before) = told.split_last().expect("pieces");
    assert_eq!(corner.1, None);
    assert!(before.iter().all(|(_, line)| line.is_some()), "{before:?}");
}

#[test]
fn an_arc_is_ahead_until_it_is_met() {
    let station = PLACES[0];
    let given = Given {
        fix: Some(fix("END", station.moved(90.0, 10.0))),
        station: Some(station),
        centre: Some(station),
        turn: Some(Side::Right),
        ..Given::default()
    };
    let leg = Leg::coded(Code::Af, &given).expect("a leg");
    let begin = Begin::from(station.moved(0.0, 13.0), 180.0);
    let told = ahead(&taken_up(&leg, None, &begin));
    assert_eq!(told.last().expect("pieces").1, None);
    // Three miles outside an arc to the right is to its left, where it leads east.
    let (course_deg, across_nm) = told[0].1.expect("an arc ahead");
    assert!((across_nm + 3.0).abs() < 1e-6, "{across_nm}");
    assert!(wrap_180(course_deg - 90.0).abs() < 0.5, "{course_deg}");
}

#[test]
fn a_track_behind_a_point_that_was_flown_over_is_ahead() {
    let at = PLACES[0];
    let mut over = Leg::track(fix("OVER", at));
    over.overfly = true;
    let next = Leg::track(fix("NEXT", at.moved(90.0, 15.0)));
    let begin = Begin::from(at.moved(180.0, 8.0), 0.0);
    let first = taken_up(&over, Some(&next), &begin);
    assert!(ahead(&first).iter().all(|(_, line)| line.is_none()));
    let told = ahead(&taken_up(&next, None, &first.row().next));
    let (last, before) = told.split_last().expect("pieces");
    assert_eq!(last.1, None);
    assert!(before.iter().all(|(_, line)| line.is_some()) && !before.is_empty());
}

#[test]
fn no_line_is_ahead_where_the_leg_has_none_or_a_corner_leads_onto_it() {
    let at = PLACES[0];
    let begin = Begin::from(at.moved(180.0, 8.0), 90.0);
    let direct = Leg::direct(fix("TO", at));
    let given = Given {
        course_deg: Some(200.0),
        ..Given::default()
    };
    let heading = Leg::coded(Code::Vm, &given).expect("a leg");
    for leg in [&direct, &heading] {
        let told = ahead(&taken_up(leg, None, &begin));
        assert!(told.len() > 1 && told.iter().all(|(_, line)| line.is_none()));
    }
    let next = Leg::track(fix("NEXT", at.moved(90.0, 15.0)));
    let begin = Begin::from(at.moved(180.0, 8.0), 0.0);
    let first = taken_up(&Leg::track(fix("AT", at)), Some(&next), &begin);
    let begin = first.row().next;
    assert!(begin.turning.is_some());
    let told = ahead(&taken_up(&next, None, &begin));
    assert!(told.iter().all(|(_, line)| line.is_none()), "{told:?}");
}

#[test]
fn a_turn_planned_for_another_speed_keeps_the_line_ahead() {
    let at = PLACES[0];
    let leg = Leg::course(fix("TO", at), COURSE_DEG);
    let next = Leg::track(fix("NEXT", at.moved(COURSE_DEG - 60.0, 15.0)));
    let begin = Begin::from(at.moved(COURSE_DEG + 90.0, 2.0), COURSE_DEG - 90.0);
    let pair = Pair {
        leg: &leg,
        next: Some(&next),
    };
    let before = taken_up(&leg, Some(&next), &begin).row().clone();
    let straight = before.segments.len() - 2;
    let piece = before.segments[straight];
    let recut = before.recut(straight, piece.length_nm() * 0.1, pair, &pace(150.0));
    assert!(recut.is_some(), "{before:?}");
    let recut = recut
        .expect("room for the turn")
        .expect("room for its pieces");
    assert_ne!(recut.next, before.next);
    assert_eq!(recut.joining, before.joining);
    assert!(recut.joining.is_some());
}

#[test]
fn a_course_without_a_place_at_its_end_is_ahead_too() {
    let at = PLACES[0];
    let given = Given {
        fix: Some(fix("FROM", at)),
        course_deg: Some(COURSE_DEG),
        altitude_ft: Some(5_000.0),
        ..Given::default()
    };
    let leg = Leg::coded(Code::Fa, &given).expect("a leg");
    let begin = Begin::from(at.moved(COURSE_DEG + 90.0, 3.0), COURSE_DEG);
    let told = ahead(&taken_up(&leg, None, &begin));
    let (_, across_nm) = told[0].1.expect("a line ahead");
    assert!((across_nm - 3.0).abs() < 0.01, "{across_nm}");
    assert_eq!(told.last().expect("pieces").1, None);
}

#[test]
fn at_its_fix_a_course_is_the_line_although_nothing_is_flown() {
    let at = PLACES[0];
    let leg = Leg::course(fix("TO", at), COURSE_DEG);
    let flown = taken_up(&leg, None, &Begin::from(at.moved(180.0, 0.02), 0.0));
    assert!(flown.piece().is_none());
    let line = flown.line_ahead(at).expect("the line");
    assert!(wrap_180(line.course_deg - COURSE_DEG).abs() < 0.01);
}
