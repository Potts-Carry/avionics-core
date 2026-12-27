// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::ops::ControlFlow;

use avionics_base::earth::LatLon;
use avionics_base::navdata::{
    AirportCriteria, AirspaceId, AirwayLevel, Database, Ended, Found, NavDb, NavDbError, NavPoint,
    PlaceName, PointKind, ProcedureKind,
};

use super::Several;
use crate::{Airports, Listed, Waypoints};

mod made_up;

use made_up::{HERE, Made, point};

type Each<'a> = &'a mut dyn FnMut(&NavPoint) -> ControlFlow<()>;
type Search = Result<Found, NavDbError>;

const AROUND: [LatLon; 2] = [LatLon::new(9.0, -31.0), LatLon::new(11.0, -29.0)];
const WHOLE: Found = Found {
    ended: Ended::All,
    left_out: 0,
    covered: true,
};

/// The identifiers of the first `enough` points, and how the search went.
fn some(enough: usize, ask: impl FnOnce(Each<'_>) -> Search) -> (Vec<String>, Search) {
    let mut idents = Vec::new();
    let found = ask(&mut |point| {
        idents.push(point.ident.to_string());
        if idents.len() == enough {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    (idents, found)
}

fn all(ask: impl FnOnce(Each<'_>) -> Search) -> (Vec<String>, Search) {
    some(usize::MAX, ask)
}

/// Fixes at these distances.
fn fixes(all: &[(&str, f64)]) -> Made {
    let points = all.iter();
    let points = points.map(|(ident, nm)| point(ident, PointKind::Fix, *nm));
    Made {
        points: points.collect(),
        ..Made::default()
    }
}

fn failing(error: NavDbError) -> Made {
    Made {
        error: Some(error),
        ..Made::default()
    }
}

fn of(parts: impl IntoIterator<Item = Made>) -> Several {
    let parts = parts.into_iter();
    parts.fold(Several::new(), |all, part| all.with(Ok(part)))
}

#[test]
fn airports_and_waypoints_answer_as_one() {
    let both = Several::new()
        .with(Ok(crate::airports::tests::airports()))
        .with(Ok(crate::waypoints::tests::waypoints()));
    assert!(both.has(Database::Navigation) && !both.has(Database::Terrain));
    // The airport and the beacon of one name stand at the same place.
    let (idents, found) = all(|each| both.searching("meadow", false, HERE, 4, each));
    assert_eq!(idents, ["QQAA", "QAA", "QAC", "QAE"]);
    assert_eq!(found.unwrap().ended, Ended::Limit);
    let (idents, _) = all(|each| both.nearest(PointKind::Airport, HERE, 2, each));
    assert_eq!(idents, ["QQAA", "QQAB"]);
    let (idents, found) = all(|each| both.nearest(PointKind::Ndb, HERE, 2, each));
    assert_eq!(idents, ["QAE"]);
    // Of what it does not have the one of airports counts neither way.
    assert_eq!(found.unwrap().left_out, 0);
    let kinds = [PointKind::Vor, PointKind::Airport, PointKind::Fix];
    let (idents, _) = all(|each| both.within(AROUND, &kinds, 3, each));
    assert_eq!(idents[..2], ["QQAA", "QQAB"], "{idents:?}");
    assert_eq!(both.airport("QQAB", &mut |_| {}), Ok(true));
    let nowhere = both.airport("QQZZ", &mut |_| {});
    assert_eq!(nowhere, Err(NavDbError::NotCovered));
    let mut covered = Vec::new();
    let editions = both.editions(&mut |edition| {
        covered.push(edition.coverage.to_string());
        ControlFlow::Continue(())
    });
    assert_eq!(editions, Ok(WHOLE));
    assert_eq!(covered, ["Airports", "Navaids and fixes, US"]);
}

#[test]
fn the_nearest_of_all_come_first_and_no_more_than_asked_for() {
    let db = of([
        fixes(&[("PA", 1.0), ("PD", 7.0), ("PE", 9.0)]),
        fixes(&[]),
        fixes(&[("PB", 3.0), ("PC", 5.0), ("QX", 6.0)]),
    ]);
    let search = |most, enough| some(enough, |each| db.starting_with("P", HERE, most, each));
    let ended = |ended| Ok(Found { ended, ..WHOLE });
    let whole = ["PA", "PB", "PC", "PD", "PE"];
    for most in 0..5 {
        let (idents, found) = search(most, usize::MAX);
        assert_eq!(idents, whole[..most]);
        assert_eq!(found, ended(Ended::Limit), "{most}");
    }
    for most in [5, 6, usize::MAX] {
        let (idents, found) = search(most, usize::MAX);
        assert_eq!(idents, whole);
        assert_eq!(found, ended(Ended::All), "{most}");
    }
    let (idents, found) = search(5, 3);
    assert_eq!(idents, whole[..3]);
    assert_eq!(found, ended(Ended::Enough));
}

#[test]
fn a_point_that_two_have_comes_once_from_the_first() {
    let named = |mut made: Made, name: &str| {
        for point in &mut made.points {
            point.name = PlaceName::new(name).unwrap();
        }
        made
    };
    // One of them has PB twice, at two places, and puts PA half a mile farther south.
    let first = fixes(&[("PA", 4.0), ("PB", 5.0), ("PB", 5.5)]);
    let mut second = fixes(&[("PA", 3.5), ("PB", 5.2), ("PB", 30.0)]);
    second.points.push(point("PA", PointKind::Vor, 40.0));
    second.points.push(point("PC", PointKind::Fix, 50.0));
    let db = of([named(first, "first"), named(second, "second")]);
    let mut told = Vec::new();
    let search = |most, told: &mut Vec<_>| {
        told.clear();
        db.starting_with("P", HERE, most, &mut |point| {
            told.push((point.ident.to_string(), point.name.to_string()));
            ControlFlow::Continue(())
        })
    };
    let expected = [
        ("PA", "first"),
        ("PB", "first"),
        ("PB", "first"),
        ("PB", "second"),
        ("PA", "second"),
        ("PC", "second"),
    ];
    let expected = expected.map(|(ident, name)| (ident.to_string(), name.to_string()));
    assert_eq!(search(6, &mut told), Ok(WHOLE));
    assert_eq!(told, expected);
    // What comes twice does not count, so that there is still more behind the fourth.
    let limit = Ended::Limit;
    let found = search(4, &mut told);
    assert_eq!(told, expected[..4]);
    assert_eq!(
        found,
        Ok(Found {
            ended: limit,
            ..WHOLE
        })
    );
}

#[test]
fn one_that_fails_is_seen_and_does_not_silence_the_others() {
    let good = || fixes(&[("PA", 1.0)]);
    let search = |db: &Several| all(|each| db.starting_with("P", HERE, 9, each));
    for (error, covered, left_out) in [
        (NavDbError::Missing, true, 0),
        (NavDbError::NotCovered, false, 0),
        (NavDbError::Unreadable, false, 1),
    ] {
        let found = Found {
            covered,
            left_out,
            ..WHOLE
        };
        for db in [of([good(), failing(error)]), of([failing(error), good()])] {
            assert_eq!(search(&db), (vec!["PA".to_string()], Ok(found)), "{error}");
        }
        // One that should be there is missed, whatever became of it.
        let db = of([good()]).with(Err::<Made, _>(error));
        let found = Found {
            covered: false,
            ..found
        };
        assert_eq!(search(&db), (vec!["PA".to_string()], Ok(found)), "{error}");
        assert_eq!(db.failed().collect::<Vec<_>>(), [(1, error)]);
        // Nobody else: the error is the answer.
        assert_eq!(search(&of([failing(error)])).1, Err(error));
        let two = of([failing(NavDbError::Missing), failing(error)]);
        assert_eq!(search(&two).1, Err(error));
    }
    assert_eq!(search(&Several::new()).1, Err(NavDbError::Missing));
    let listed = Listed {
        sha256_hex: "",
        effective_ymd: None,
    };
    let none = Several::new()
        .with(Airports::read(b"no pack"))
        .with(Waypoints::read(b"no pack", &listed));
    let failed: Vec<_> = none.failed().collect();
    let bad = NavDbError::Unreadable;
    assert_eq!(failed, [(0, bad), (1, bad)]);
}

#[test]
fn that_there_is_no_airport_is_said_only_when_none_has_failed() {
    let has = || Made {
        points: vec![point("QQAA", PointKind::Airport, 1.0)],
        ..Made::default()
    };
    let none = Made::default;
    let ask = |db: &Several| {
        let mut taken = 0;
        let known = db.airport("QQAA", &mut |_| taken += 1);
        assert_eq!(taken, usize::from(known == Ok(true)), "it is given once");
        known
    };
    assert_eq!(ask(&of([none(), has(), has()])), Ok(true));
    assert_eq!(ask(&of([none(), none()])), Ok(false));
    assert_eq!(ask(&of([none(), failing(NavDbError::Missing)])), Ok(false));
    let bad = NavDbError::Unreadable;
    assert_eq!(ask(&of([failing(bad), has()])), Ok(true));
    assert_eq!(ask(&of([none(), failing(bad)])), Err(bad));
    assert_eq!(ask(&of([failing(bad), none()])), Err(bad));
    let missing = NavDbError::Missing;
    let absent = of([none()]).with(Err::<Made, _>(missing));
    assert_eq!(ask(&absent), Err(missing));
    assert_eq!(ask(&Several::new()), Err(missing));
}

#[test]
fn a_procedure_is_never_put_together_from_two() {
    let with = |legs, is_torn| Made {
        legs: Some((legs, is_torn)),
        ..Made::default()
    };
    let ask = |db: &Several| {
        let mut legs = 0;
        let known = db.procedure("QQAA", "A", None, &mut |_| legs += 1);
        (known, legs)
    };
    assert_eq!(
        ask(&of([Made::default(), with(3, false), with(5, false)])),
        (Ok(true), 3)
    );
    let bad = NavDbError::Unreadable;
    assert_eq!(ask(&of([with(2, true), with(5, false)])), (Err(bad), 2));
    // Nothing had been given yet.
    assert_eq!(ask(&of([with(0, true), with(5, false)])), (Ok(true), 5));
    let named = |names: &[&'static str]| Made {
        procedures: names.iter().map(|n| (*n, ProcedureKind::Arrival)).collect(),
        ..Made::default()
    };
    let db = of([named(&[]), named(&["A", "B"]), named(&["A", "C"])]);
    let mut keys = Vec::new();
    let found = db.procedures("QQAA", 9, &mut |head| {
        keys.push(head.key.to_string());
        ControlFlow::Continue(())
    });
    assert_eq!((keys.join(" ").as_str(), found), ("A B", Ok(WHOLE)));
}

#[test]
fn a_map_has_the_more_important_first_and_the_approaches_of_another() {
    let airport = |ident: &str, runway_ft: f64, towered: bool| NavPoint {
        longest_runway_ft: Some(runway_ft),
        towered,
        ..point(ident, PointKind::Airport, 5.0)
    };
    let points = |points: Vec<NavPoint>| Made {
        points,
        ..Made::default()
    };
    let vor = point("QA", PointKind::Vor, 0.0);
    let fix = point("QB", PointKind::Fix, 0.0);
    let one = points(vec![
        airport("QQAA", 9_000.0, true),
        airport("QQAC", 3_000.0, false),
        fix,
    ]);
    let mut other = points(vec![
        airport("QQAB", 5_000.0, true),
        airport("QQAD", 2_000.0, false),
        vor,
    ]);
    other.procedures = vec![("A", ProcedureKind::Approach)];
    let db = of([one, other]);
    let kinds = [PointKind::Fix, PointKind::Vor, PointKind::Airport];
    let (idents, _) = all(|each| db.within(AROUND, &kinds, 9, each));
    assert_eq!(idents, ["QQAA", "QQAB", "QQAC", "QQAD", "QA", "QB"]);
    let mut marks = Vec::new();
    let found = db.airport_marks(AROUND, 3, &mut |mark| {
        marks.push((mark.point.ident.to_string(), mark.instrument));
        ControlFlow::Continue(())
    });
    assert_eq!(found.unwrap().ended, Ended::Limit);
    let ident = |at: usize| marks[at].0.as_str();
    assert_eq!([ident(0), ident(1), ident(2)], ["QQAA", "QQAB", "QQAC"]);
    assert_eq!(marks[1].1, Some(true));
    let mut marks = Vec::new();
    let found = db.navaid_marks(AROUND, 9, &mut |mark| {
        marks.push(mark.point.ident.to_string());
        ControlFlow::Continue(())
    });
    assert_eq!((marks.join(" ").as_str(), found), ("QA", Ok(WHOLE)));
}

/// The one of airports does not know its procedures, and the other has no airports.
#[test]
fn approaches_come_from_another_database_than_the_airport() {
    let airports = crate::airports::tests::airports();
    let procedures = Made {
        procedures: vec![("A", ProcedureKind::Approach)],
        ..Made::default()
    };
    let instrument = |db: &Several| {
        let mut instrument = Vec::new();
        let found = db.airport_marks(AROUND, 9, &mut |mark| {
            instrument.push(mark.instrument);
            ControlFlow::Continue(())
        });
        assert!(found.is_ok());
        instrument
    };
    let alone = Several::new().with(Ok(airports.clone()));
    assert_eq!(instrument(&alone), [None, None]);
    let both = alone.with(Ok(procedures));
    assert_eq!(instrument(&both), [Some(true), Some(true)]);
}

#[test]
fn airports_near_by_are_those_of_all() {
    let airports = |all: &[(&str, f64)]| Made {
        points: all
            .iter()
            .map(|(ident, nm)| point(ident, PointKind::Airport, *nm))
            .collect(),
        ..Made::default()
    };
    let db = of([
        airports(&[("QQAA", 10.0), ("QQAC", 90.0), ("QQAE", 250.0)]),
        airports(&[("QQAB", 50.0), ("QQAC", 90.5), ("QQAD", 150.0)]),
    ]);
    let (idents, found) = all(|each| db.airports_within(HERE, 100.0, 9, each));
    assert_eq!(
        (idents.join(" ").as_str(), found),
        ("QQAA QQAB QQAC", Ok(WHOLE))
    );
    let (idents, found) = all(|each| db.landings_within(HERE, 100.0, 2, each));
    assert_eq!(idents, ["QQAA", "QQAB"]);
    assert_eq!(found.unwrap().ended, Ended::Limit);
    let mut idents = Vec::new();
    let any = AirportCriteria::default();
    let found = db.nearest_airports(HERE, &any, 9, &mut |airport| {
        idents.push(airport.point.ident.to_string());
        ControlFlow::Continue(())
    });
    assert_eq!(
        (idents.join(" ").as_str(), found),
        ("QQAA QQAB QQAC QQAD", Ok(WHOLE))
    );
}

#[test]
fn airspaces_airways_and_obstacles_share_one_limit() {
    let made = |edition, airspaces: &[(&'static str, f64)], airways: &[[&'static str; 3]]| Made {
        edition,
        airspaces: airspaces.to_vec(),
        airways: airways.to_vec(),
        obstacles: 3,
        ..Made::default()
    };
    let db = of([
        made(1, &[("REEF", 0.0), ("REEF", 0.0)], &[["Q1", "PA", "PB"]]),
        made(
            2,
            &[("REEF", 0.0), ("REEF", 900.0)],
            &[["Q1", "PB", "PA"], ["Q2", "PA", "PB"]],
        ),
    ]);
    let mut spaces = Vec::new();
    let found = db.airspaces(HERE, 9.0, 9, &mut |space| {
        spaces.push((space.id, space.floor_ft));
        ControlFlow::Continue(())
    });
    assert_eq!(found, Ok(WHOLE));
    let id = |edition, number| AirspaceId { edition, number };
    assert_eq!(
        spaces,
        [(id(1, 0), 0.0), (id(1, 1), 0.0), (id(2, 1), 900.0)]
    );
    let khz = |id| {
        let mut khz = 0;
        let found = db.airspace_frequencies(id, 9, &mut |frequency| {
            khz = frequency.khz;
            ControlFlow::Continue(())
        });
        (khz, found)
    };
    assert_eq!(khz(id(1, 0)), (120_001, Ok(WHOLE)));
    assert_eq!(khz(id(2, 1)), (120_002, Ok(WHOLE)));
    assert_eq!(khz(id(3, 1)), (0, Err(NavDbError::OtherEdition)));
    let mut routes = Vec::new();
    let found = db.airway_legs(HERE, 9.0, AirwayLevel::Low, 9, &mut |leg| {
        routes.push(leg.route.to_string());
        ControlFlow::Continue(())
    });
    assert_eq!((routes.join(" ").as_str(), found), ("Q1 Q2", Ok(WHOLE)));
    for (most, ended) in [(2, Ended::Limit), (4, Ended::Limit), (6, Ended::All)] {
        let mut given = 0;
        let found = db.obstacles(HERE, 9.0, most, &mut |_| {
            given += 1;
            ControlFlow::Continue(())
        });
        assert_eq!((given, found), (most, Ok(Found { ended, ..WHOLE })));
    }
}

#[test]
fn what_one_of_them_has_all_have() {
    let ground = Made {
        has_terrain: true,
        ..Made::default()
    };
    assert!(of([Made::default(), ground]).has(Database::Terrain));
    assert!(!of([Made::default()]).has(Database::Terrain));
}

#[test]
fn nobody_is_asked_once_the_deck_has_enough() {
    let made = || Made {
        obstacles: 2,
        ..Made::default()
    };
    let mut given = 0;
    let found = of([made(), made()]).obstacles(HERE, 9.0, 9, &mut |_| {
        given += 1;
        ControlFlow::Break(())
    });
    assert_eq!((given, found.unwrap().ended), (1, Ended::Enough));
}

#[test]
fn of_two_localizers_the_nearer_one_is_meant() {
    let with = |north_deg: Option<f64>| Made {
        localizer: north_deg.map(|deg| LatLon::new(HERE.lat_deg + deg, HERE.lon_deg)),
        ..Made::default()
    };
    let ask = |db: &Several| {
        let at = db.localizer("IQA", HERE);
        at.map(|at| at.map(|at| (at.lat_deg - HERE.lat_deg).round()))
    };
    for two in [[2.0, 1.0], [1.0, 2.0]] {
        let db = of([with(None), with(Some(two[0])), with(Some(two[1]))]);
        assert_eq!(ask(&db), Ok(Some(1.0)));
    }
    assert_eq!(ask(&of([with(None), with(None)])), Ok(None));
    let bad = NavDbError::Unreadable;
    assert_eq!(ask(&of([with(None), failing(bad)])), Err(bad));
    assert_eq!(ask(&of([failing(bad), with(Some(1.0))])), Ok(Some(1.0)));
}
