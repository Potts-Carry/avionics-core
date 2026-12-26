// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The connection with a stand-in for X-Plane.

use super::*;
use crate::stand_in::StandIn;

/// Turns until a record comes, each a second after the one before.
fn first(link: &mut Link, xplane: &mut StandIn) -> Record {
    let start = Instant::now();
    for second in 0..20 {
        let heard = link.next_blocking(start + Duration::from_secs(second), true);
        if let Heard::Record(record) = heard.unwrap() {
            return record;
        }
        xplane.take();
        xplane.fly(0.02);
        xplane.send();
    }
    panic!("no record came: {xplane:?}")
}

#[test]
fn requests_that_were_lost_are_sent_again() {
    let mut xplane = StandIn::start();
    xplane.loses = 5;
    let mut link = Link::open(xplane.address()).unwrap();
    let record = first(&mut link, &mut xplane);
    assert_eq!(xplane.loses, 0);
    assert!(record.clock_s().unwrap() > 40.0);
}

#[test]
fn an_xplane_that_is_started_again_is_asked_again() {
    let mut xplane = StandIn::start();
    let mut link = Link::open(xplane.address()).unwrap();
    first(&mut link, &mut xplane);
    xplane.start_again();
    assert!(!xplane.is_asked());
    let record = first(&mut link, &mut xplane);
    assert!(record.clock_s().unwrap() < 1.0, "it is another flight");
}

#[test]
fn a_pause_is_told_from_a_flight() {
    let mut xplane = StandIn::start();
    let mut link = Link::open(xplane.address()).unwrap();
    first(&mut link, &mut xplane);
    xplane.set("sim/time/paused", 1.0);
    xplane.send();
    let heard = link.next_blocking(Instant::now(), false).unwrap();
    assert_eq!(heard, Heard::Paused);
}

#[test]
fn xplane_is_told_when_nobody_listens_any_more() {
    let mut xplane = StandIn::start();
    let mut link = Link::open(xplane.address()).unwrap();
    first(&mut link, &mut xplane);
    assert!(xplane.is_asked());
    drop(link);
    xplane.take();
    assert!(!xplane.is_asked());
}
