// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What an approach is flown on.

use std::string::{String, ToString};
use std::vec::Vec;

use super::{
    Aid, ApproachGuidance, FixRole, ProcedureHead, ProcedureKind, ProcedureLeg, final_course,
};
use crate::demo::{World, field, point};
use crate::navdata::{NavDb, PointKind};

const fn head<'a>(
    title: &'a str,
    runway: Option<&'a str>,
    guidance: ApproachGuidance,
) -> ProcedureHead<'a> {
    ProcedureHead {
        key: "",
        title,
        kind: ProcedureKind::Approach,
        runway,
        guidance,
        transitions: &[],
    }
}

fn over(kind: PointKind, khz: Option<u32>, role: FixRole) -> ProcedureLeg {
    let mut point = point("AID", kind, 270.0, 6.0);
    point.khz = khz;
    ProcedureLeg::to(point, role)
}

/// What the approach `head` over `legs` to the made-up airport is flown on, as it is written.
fn aid(head: &ProcedureHead<'_>, legs: &[ProcedureLeg]) -> Option<(String, u32)> {
    let mut found = None;
    field(&mut |airport| {
        let written = |aid: Aid<'_>| (aid.to_string(), aid.khz());
        found = head.aid(airport, legs).map(written);
    });
    found
}

#[test]
fn an_approach_names_the_aid_it_is_flown_on() {
    use ApproachGuidance::{Ils, Lnav, Localizer, Ndb, Vor};
    let vor = [over(PointKind::Vor, Some(113_400), FixRole::Final)];
    let ndb = [over(PointKind::Ndb, Some(344), FixRole::Final)];
    let localizer = Some(("ILS 09", 110_300));
    let cases: [(_, &[ProcedureLeg], _); 9] = [
        (head("ILS 09", Some("09"), Ils), &[], localizer),
        (head("LOC 09", Some("09"), Localizer), &[], localizer),
        // On the back of the localizer of the other direction.
        (head("LOC BC 27", Some("27"), Localizer), &[], localizer),
        // The localizer of the other direction is none for a straight course.
        (head("LDA 27", Some("27"), Localizer), &[], None),
        (head("LOC-A", None, Localizer), &[], None),
        (head("VOR-A", None, Vor), &vor, Some(("VOR AID", 113_400))),
        (head("VOR 09", Some("09"), Vor), &[], None),
        (head("NDB 09", Some("09"), Ndb), &ndb, None),
        (head("RNAV 09", Some("09"), Lnav), &vor, None),
    ];
    for (head, legs, wanted) in cases {
        let found = aid(&head, legs);
        let found = found.as_ref().map(|(name, khz)| (name.as_str(), *khz));
        assert_eq!(found, wanted, "{}", head.title);
    }
}

#[test]
fn the_final_course_is_from_its_fix_to_the_missed_approach_point() {
    let ends = |legs: &[ProcedureLeg]| -> Vec<FixRole> {
        final_course(legs).iter().map(|leg| leg.leg.role).collect()
    };
    for transition in [None, Some("ALPHA")] {
        let mut whole = Vec::new();
        let found = World::country().procedure("KTST", "I09", transition, &mut |leg| {
            whole.push(leg.clone());
        });
        assert_eq!(found, Ok(true));
        assert_eq!(ends(&whole), [FixRole::Final, FixRole::MissedApproachPoint]);
    }
    // One that steps down on the way is flown over its steps too.
    let steps = [
        FixRole::Final,
        FixRole::Enroute,
        FixRole::MissedApproachPoint,
    ];
    let stepped = steps.map(|role| over(PointKind::Fix, None, role));
    assert_eq!(ends(&stepped), steps);
    assert!(ends(&[over(PointKind::Fix, None, FixRole::Enroute)]).is_empty());
    // A missed approach may be its hold alone.
    let held = [
        FixRole::Final,
        FixRole::MissedApproachPoint,
        FixRole::MissedHold,
    ];
    let held = held.map(|role| over(PointKind::Fix, None, role));
    assert_eq!(ends(&held), [FixRole::Final, FixRole::MissedApproachPoint]);
}
