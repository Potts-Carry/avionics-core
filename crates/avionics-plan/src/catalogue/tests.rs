// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::string::String;
use std::vec::Vec;

use avionics_base::memory::Ident;
use avionics_base::navdata::{NavPoint, PlaceName, PointKind, ProcedureKind, Region};

use avionics_base::earth::LatLon;

use super::{Catalogue, CatalogueRefusal, MemoryShelf, Shelf};
use crate::plan::tests::{RULES, airport, fix, idents, leg, numbers, procedure};
use crate::{Numbers, Plan, PlanRefusal, StoredPlan};

type Three = MemoryShelf<3, 12>;
type Refusal = CatalogueRefusal<super::NoSuchPlace>;

fn name(text: &str) -> PlaceName {
    PlaceName::new(text).unwrap()
}

fn plan(ident: &str, numbers: &mut Numbers) -> Plan<12> {
    let mut plan = Plan::new(RULES);
    let ident = Ident::new(ident).unwrap();
    let point = NavPoint::new(ident, PointKind::Fix, LatLon::new(1.0, 0.0));
    plan.add(point, numbers).unwrap();
    plan
}

/// The names of the plans at all places.
fn names(shelf: &mut Three) -> Vec<Option<String>> {
    let mut lent = StoredPlan::new();
    let mut catalogue = Catalogue::on(shelf, &mut lent);
    let named = |place| {
        let plan = catalogue.plan(place).ok()?;
        Some(plan.name.as_str().into())
    };
    (0..3).map(named).collect()
}

fn some(names: [&str; 3]) -> Vec<Option<String>> {
    let named = |name: &str| (!name.is_empty()).then(|| name.into());
    names.into_iter().map(named).collect()
}

#[test]
fn plans_are_kept_copied_named_and_taken_out() {
    let numbers = &mut numbers();
    let (mut shelf, mut lent) = (Three::new(), StoredPlan::new());
    let mut catalogue = Catalogue::on(&mut shelf, &mut lent);
    assert_eq!(catalogue.store(&plan("A", numbers), name("first")), Ok(0));
    assert_eq!(catalogue.store(&plan("B", numbers), name("second")), Ok(1));
    assert_eq!(catalogue.copy(0), Ok(2));
    let more = catalogue.store(&plan("C", numbers), name("more"));
    assert_eq!(more, Err(Refusal::Full));
    assert_eq!(catalogue.copy(0), Err(Refusal::Full));
    assert_eq!(catalogue.rename(2, name("third")), Ok(()));
    assert_eq!(names(&mut shelf), some(["first", "second", "third"]));
    let mut catalogue = Catalogue::on(&mut shelf, &mut lent);
    assert_eq!(catalogue.remove(1), Ok(()));
    assert_eq!(catalogue.remove(1), Err(Refusal::NothingThere));
    assert_eq!(names(&mut shelf), some(["first", "", "third"]));
    // The free place is the first to be filled again.
    let mut catalogue = Catalogue::on(&mut shelf, &mut lent);
    assert_eq!(catalogue.store(&plan("D", numbers), name("new")), Ok(1));
    let mut opened = Plan::new(RULES);
    catalogue.open(2, &mut opened, numbers).unwrap();
    assert_eq!(idents(&opened), ["A"]);
}

#[test]
fn a_plan_is_opened_changed_and_put_back() {
    let numbers = &mut numbers();
    let (mut shelf, mut lent) = (Three::new(), StoredPlan::new());
    let mut catalogue = Catalogue::on(&mut shelf, &mut lent);
    catalogue.store(&plan("A", numbers), name("first")).unwrap();
    let mut opened = plan("X", numbers);
    catalogue.open(0, &mut opened, numbers).unwrap();
    let more = NavPoint::new(
        Ident::new("B").unwrap(),
        PointKind::Fix,
        LatLon::new(2.0, 0.0),
    );
    opened.add(more, numbers).unwrap();
    catalogue.exchange(0, &opened).unwrap();
    let kept = catalogue.plan(0).unwrap();
    assert_eq!((kept.legs.len(), kept.name.as_str()), (2, "first"));
    let few = &mut Numbers::nearly_given(1);
    let done = catalogue.open(0, &mut opened, few);
    assert_eq!(done, Err(Refusal::Plan(PlanRefusal::NoNumber)));
}

#[test]
fn an_empty_plan_and_an_empty_place_are_refused() {
    let numbers = &mut numbers();
    let (mut shelf, mut lent) = (Three::new(), StoredPlan::new());
    let mut catalogue = Catalogue::on(&mut shelf, &mut lent);
    let mut empty = Plan::new(RULES);
    let nothing = Err(Refusal::Plan(PlanRefusal::NothingThere));
    assert_eq!(catalogue.store(&empty, name("any")).map(drop), nothing);
    catalogue.store(&plan("A", numbers), name("first")).unwrap();
    assert_eq!(catalogue.exchange(0, &empty), nothing);
    for place in [1, 3] {
        let there = Err(Refusal::NothingThere);
        assert_eq!(catalogue.exchange(place, &plan("B", numbers)), there);
        assert_eq!(catalogue.rename(place, name("any")), there);
        assert_eq!(catalogue.copy(place).map(drop), there);
        assert_eq!(catalogue.open(place, &mut empty, numbers), there);
    }
    assert_eq!(names(&mut shelf), some(["first", "", ""]));
}

/// From AAAA over a point to BBBB, with a procedure of each kind.
fn whole(numbers: &mut Numbers) -> Plan<12> {
    let mut plan = Plan::new(RULES);
    let ends = [airport("AAAA", 0.0), airport("BBBB", 4.0)].map(Some);
    let [origin, destination] = ends;
    plan.set_origin(origin, numbers).unwrap();
    plan.set_destination(destination, numbers).unwrap();
    let mut point = fix("ONE", 1.0);
    point.region = Region::new("K6").unwrap();
    plan.add(point, numbers).unwrap();
    for (kind, at, ident, lat_deg) in [
        (ProcedureKind::Departure, "AAAA", "OUT", 0.5),
        (ProcedureKind::Arrival, "BBBB", "IN", 3.0),
        (ProcedureKind::Approach, "BBBB", "IAF", 3.5),
    ] {
        let legs = [leg(ident, lat_deg)];
        plan.load(procedure(kind, at, ident), &legs, numbers)
            .unwrap();
    }
    plan
}

#[test]
fn a_plan_is_kept_with_everything_and_taken_out_with_everything() {
    let numbers = &mut numbers();
    let plan = whole(numbers);
    let mut wanted = StoredPlan::new();
    plan.store(&mut wanted);
    wanted.name = name("whole");
    let (mut shelf, mut lent) = (Three::new(), StoredPlan::new());
    let mut catalogue = Catalogue::on(&mut shelf, &mut lent);
    catalogue.store(&plan, name("whole")).unwrap();
    // In room that has never held it.
    let mut other = StoredPlan::new();
    let mut catalogue = Catalogue::on(&mut shelf, &mut other);
    assert_eq!(catalogue.plan(0), Ok(&wanted));
    let mut opened = Plan::new(RULES);
    catalogue.open(0, &mut opened, numbers).unwrap();
    let points = opened.legs().iter().filter_map(|leg| leg.point());
    let regions: Vec<_> = points.map(|point| point.region.as_str().len()).collect();
    // The approach has no legs yet, so the destination is still shown.
    assert_eq!(idents(&opened), ["AAAA", "ONE", "BBBB"]);
    assert_eq!(regions, [0, 2, 0]);
    catalogue.remove(0).unwrap();
    assert_eq!(shelf, Three::new());
}

#[test]
fn an_end_or_a_procedure_alone_is_a_plan() {
    let mut stored = StoredPlan::<12>::new();
    assert!(stored.is_empty());
    stored.set_procedure(procedure(ProcedureKind::Arrival, "BBBB", "IN"));
    assert!(!stored.is_empty());
    let numbers = &mut numbers();
    let mut plan = Plan::new(RULES);
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    plan.store(&mut stored);
    assert!(stored.legs.is_empty() && !stored.is_empty());
}

/// A shelf whose place 1 cannot be read, and that cannot be written.
struct Broken(Three);

impl Shelf<12> for Broken {
    type Fault = &'static str;

    fn places(&self) -> usize {
        self.0.places()
    }

    fn read(&self, place: usize, plan: &mut StoredPlan<12>) -> Result<(), Self::Fault> {
        if place == 1 {
            return Err("read");
        }
        self.0.read(place, plan).map_err(|_| "place")
    }

    fn write(&mut self, _place: usize, _plan: &StoredPlan<12>) -> Result<(), Self::Fault> {
        Err("write")
    }
}

#[test]
fn a_fault_of_the_shelf_is_told() {
    let numbers = &mut numbers();
    let mut lent = StoredPlan::new();
    let mut broken = Broken(Three::new());
    let mut catalogue = Catalogue::on(&mut broken, &mut lent);
    let done = catalogue.store(&plan("A", numbers), name("any"));
    assert_eq!(done, Err(CatalogueRefusal::Fault("write")));
    assert_eq!(catalogue.remove(1), Err(CatalogueRefusal::Fault("read")));
}
