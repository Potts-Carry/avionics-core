// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// A receiver that is tuned to one of the stations it is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Receiver {
    tuned: &'static str,
    is_locked: bool,
}

enum Asked {
    Tune(&'static str),
    Lock(bool),
}

/// Borrows the station that was found, so nothing is searched for twice.
enum Done<'a> {
    Tune(&'a &'static str),
    Lock(bool),
}

#[derive(Debug, PartialEq, Eq)]
enum Refused {
    Locked,
    NoStation,
}

/// Whether another station is received: others have to hear it.
#[derive(Debug, PartialEq, Eq)]
#[must_use]
struct IsNew(bool);

impl Decide for Receiver {
    type Command = Asked;
    type Given<'g> = &'g [&'static str];
    type Change<'a> = Done<'a>;
    type Outcome = IsNew;
    type Refusal = Refused;

    fn decide<'a>(
        &self,
        command: &'a Asked,
        given: &'a &[&'static str],
    ) -> Result<Done<'a>, Refused> {
        match command {
            Asked::Tune(_) if self.is_locked => Err(Refused::Locked),
            Asked::Tune(name) => {
                let found = given.iter().find(|station| *station == name);
                found.map(Done::Tune).ok_or(Refused::NoStation)
            }
            Asked::Lock(on) => Ok(Done::Lock(*on)),
        }
    }

    fn make(&mut self, change: Decided<Done<'_>>) -> IsNew {
        match change.into_change() {
            Done::Tune(station) => {
                let is_new = self.tuned != *station;
                self.tuned = station;
                IsNew(is_new)
            }
            Done::Lock(on) => {
                self.is_locked = on;
                IsNew(false)
            }
        }
    }
}

const STATIONS: &[&str] = &["ALFA", "BRAVO"];

const fn receiver(is_locked: bool) -> Receiver {
    Receiver {
        tuned: "ALFA",
        is_locked,
    }
}

#[test]
fn what_can_be_done_is_done_and_says_what_it_causes() {
    for (asked, is_new, after) in [
        (Asked::Tune("BRAVO"), true, ("BRAVO", false)),
        (Asked::Tune("ALFA"), false, ("ALFA", false)),
        (Asked::Lock(true), false, ("ALFA", true)),
    ] {
        let mut part = receiver(false);
        assert_eq!(can(&part, &asked, &STATIONS), Ok(()));
        assert_eq!(part, receiver(false), "asking changes nothing");
        assert_eq!(carry_out(&mut part, &asked, &STATIONS), Ok(IsNew(is_new)));
        assert_eq!((part.tuned, part.is_locked), after);
    }
}

#[test]
fn what_is_refused_is_refused_for_the_same_reason_and_changes_nothing() {
    for (is_locked, name, why) in [
        (true, "BRAVO", Refused::Locked),
        (false, "CHARLIE", Refused::NoStation),
    ] {
        let mut part = receiver(is_locked);
        let asked = Asked::Tune(name);
        assert_eq!(can(&part, &asked, &STATIONS).as_ref(), Err(&why));
        assert_eq!(carry_out(&mut part, &asked, &STATIONS), Err(why));
        assert_eq!(part, receiver(is_locked));
    }
}

/// Two receivers that are tuned together or not at all.
struct Both([Receiver; 2]);

impl Decide for Both {
    type Command = Asked;
    type Given<'g> = &'g [&'static str];
    type Change<'a> = [Done<'a>; 2];
    type Outcome = [IsNew; 2];
    type Refusal = Refused;

    fn decide<'a>(
        &self,
        command: &'a Asked,
        given: &'a &[&'static str],
    ) -> Result<[Done<'a>; 2], Refused> {
        let [one, two] = &self.0;
        Ok([one.decide(command, given)?, two.decide(command, given)?])
    }

    fn make(&mut self, change: Decided<[Done<'_>; 2]>) -> [IsNew; 2] {
        let ([first, second], pass) = change.open();
        let [one, two] = &mut self.0;
        [
            one.make(pass.hand_on(first)),
            two.make(pass.hand_on(second)),
        ]
    }
}

#[test]
fn a_command_for_two_parts_is_done_by_both_or_by_none() {
    let asked = Asked::Tune("BRAVO");
    let mut both = Both([receiver(false), receiver(true)]);
    assert_eq!(can(&both, &asked, &STATIONS), Err(Refused::Locked));
    let refused = carry_out(&mut both, &asked, &STATIONS);
    assert_eq!(refused, Err(Refused::Locked));
    assert_eq!(both.0, [receiver(false), receiver(true)]);
    let mut both = Both([receiver(false); 2]);
    let done = carry_out(&mut both, &asked, &STATIONS);
    assert_eq!(done, Ok([IsNew(true), IsNew(true)]));
    assert_eq!(both.0.map(|part| part.tuned), ["BRAVO"; 2]);
}
