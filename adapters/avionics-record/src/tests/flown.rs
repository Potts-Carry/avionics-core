// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Recordings that are flown again.

use super::*;
use crate::Difference;

/// Everything there is: events, commands, lists that grow and shrink, bytes and a rewind.
fn whole_flight() -> Vec<u8> {
    let mut flight = Flight::begin();
    let on = flight.event(Happening::PowerOn);
    flight.recorder.event(on).expect("written");
    flight.tank.event(&on);
    flight.flow(1.5);
    flight.doors(&[true, false, true]);
    flight.steps(60);
    flight.input(tank::NOTE, Body::Bytes(b"hello".to_vec()));
    flight.command("set 50.1");
    flight.doors(&[false]);
    flight.steps(30);
    flight.rewind(55);
    flight.flow(2.0);
    flight.steps(70);
    flight.rewind(0);
    flight.steps(3);
    flight.end()
}

#[test]
fn a_deck_that_answers_the_same_has_no_difference() {
    let report = again(&whole_flight()).expect("a sound recording");
    let steps = 60 + 30 + 70 + 3;
    let wanted = Report {
        head: Vec::new(),
        first: None,
        steps,
        is_finished: true,
    };
    assert_eq!(report, wanted);
}

/// Two runs give the same file, bit for bit.
#[test]
fn the_same_flight_gives_the_same_file() {
    assert_eq!(whole_flight(), whole_flight());
}

/// What the deck is given is changed in the file, and nothing else.
#[test]
fn the_first_difference_is_named() {
    let mut flight = Flight::begin();
    flight.steps(2);
    flight.flow(1.5);
    flight.steps(3);
    let mut file = flight.end();
    let flow = 1.5_f64.to_bits().to_le_bytes();
    let at = file.windows(8).position(|bytes| bytes == flow);
    let at = at.expect("the flow is in the file");
    file[at..at + 8].copy_from_slice(&2.5_f64.to_bits().to_le_bytes());

    let report = again(&file).expect("a sound recording");
    let first: Difference = report.first.expect("a difference");
    assert_eq!(
        (first.step, first.name.as_str(), report.steps),
        (3, "left_kg", 3)
    );
    let shown = "step 3 at 0.06 s, left_kg[0]: recorded 99.97 (Valid), today 99.95 (Valid)";
    assert_eq!(first.to_string(), shown);
}

/// The order in which things happened decides what comes out.
#[test]
fn a_command_and_an_input_keep_their_order() {
    let of = |is_command_first: bool| {
        let mut flight = Flight::begin();
        flight.steps(1);
        if is_command_first {
            flight.command("set 7");
        }
        flight.steps(1);
        flight.flow(1.0);
        flight.steps(1);
        if !is_command_first {
            flight.command("set 7");
        }
        flight.steps(1);
        let left = flight.tank.clone();
        (flight.end(), left)
    };
    let (first, second) = (of(true), of(false));
    assert_ne!(first.1, second.1);
    for (file, _) in [first, second] {
        assert_eq!(again(&file).expect("sound").first, None);
    }
}

#[test]
fn a_rewind_to_before_the_recording_ends_it() {
    let mut flight = Flight::begin();
    flight.steps(3);
    let event = flight.event(Happening::Rewind);
    let goes_on = flight.recorder.rewind(event, None).expect("written");
    assert!(!goes_on);
    assert!(matches!(flight.step(), Err(RecordError::Over)));
    let report = again(&flight.end()).expect("a sound recording");
    assert_eq!((report.steps, report.is_finished), (3, true));
}

#[test]
fn a_rewind_goes_to_a_step_that_was() {
    let mut flight = Flight::begin();
    flight.steps(3);
    let event = flight.event(Happening::Rewind);
    let late = flight.recorder.rewind(event, Some(4));
    assert!(matches!(late, Err(RecordError::Unfit(_))));
    assert!(matches!(
        flight.recorder.event(event),
        Err(RecordError::Unfit(_))
    ));
}

/// Both ends of the file are of one deck, and yet the names differ.
#[test]
fn a_name_that_was_changed_is_found_by_the_list() {
    let list = "left_l\tnumber\tleft_kg\nis_low\tflag\nopen\tflag\nheard\twhole\nleft_kg\tnumber\n";
    let mut old = head();
    old.outputs[0].name = "left_l".to_owned();
    let mut tank = Tank::start(&head()).expect("a deck");
    let mut recorder = Recorder::begin(Vec::new(), old).expect("a recording");
    let now = Time::START.after(STEP);
    tank.step(now).expect("a step");
    let mut outputs = Vec::new();
    tank.outputs(&mut |output| outputs.push(output));
    recorder.step(now, &outputs).expect("written");
    let file = recorder.finish().expect("written");

    assert!(matches!(again(&file), Err(RecordError::Deck(_))));
    let (inputs, outputs) = (Names::default(), Names::parse(list).expect("a list"));
    let report = replay::<Tank>(file.as_slice(), &head(), &inputs, &outputs);
    let report = report.expect("a sound recording");
    assert_eq!((report.head, report.first), (Vec::new(), None));
}

#[test]
fn a_head_that_differs_is_told_of() {
    let mut today = head();
    today.revision = "2".to_owned();
    today.data[0].1 = [8; 32];
    today
        .outputs
        .push(tank::names(&[("new", crate::Form::Flag)]).remove(0));
    let none = Names::default();
    let report = replay::<Tank>(whole_flight().as_slice(), &today, &none, &none);
    let head = report.expect("a sound recording").head;
    let whats: Vec<&str> = head.iter().map(|one| one.what.as_str()).collect();
    assert_eq!(whats, ["revision", "data doors", "output new"]);
    assert_eq!(
        (head[0].recorded.as_str(), head[0].today.as_str()),
        ("1", "2")
    );
    assert_eq!(
        (head[2].recorded.as_str(), head[2].today.as_str()),
        ("", "Flag")
    );
}
