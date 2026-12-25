// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is in the file, and files that are damaged.

use super::*;
use crate::code::state_code;
use crate::{Cell, Cells, digest_of};

const STEP_BLOCK: u8 = 5;

/// Of each step: whether it is whole, and how many outputs it holds.
fn steps(file: &[u8]) -> Vec<(bool, u32)> {
    let steps = blocks(file)
        .into_iter()
        .filter(|(kind, _)| *kind == STEP_BLOCK);
    steps
        .map(|(_, body)| {
            let count = body[41..45].try_into().expect("four bytes");
            assert_eq!(body.len(), 45 + 13 * u32::from_le_bytes(count) as usize);
            (body[40] == 1, u32::from_le_bytes(count))
        })
        .collect()
}

#[test]
fn a_step_holds_what_has_changed_and_every_fiftieth_holds_all() {
    let mut flight = Flight::begin();
    flight.doors(&[true, false]);
    flight.flow(1.0);
    flight.steps(101);
    let steps = steps(&flight.end());
    for (step, holds) in (1..).zip(steps) {
        let wanted = match step {
            1 | 50 | 100 => (true, 5),
            _ => (false, 1),
        };
        assert_eq!(holds, wanted, "{step}");
    }
}

/// Entries that are gone are told of, and the first step after a rewind holds all.
#[test]
fn a_shorter_list_and_a_rewind_are_seen_in_the_steps() {
    let mut flight = Flight::begin();
    flight.doors(&[false; 4]);
    flight.steps(1);
    flight.doors(&[false]);
    flight.steps(2);
    flight.rewind(1);
    flight.steps(1);
    let file = flight.end();
    assert_eq!(steps(&file), [(true, 7), (false, 3), (false, 0), (true, 7)]);
    assert_eq!(again(&file).expect("sound").first, None);
}

#[test]
fn a_file_that_is_cut_is_damaged_or_not_finished() {
    let mut flight = Flight::begin();
    flight.flow(1.0);
    flight.steps(3);
    let file = flight.end();
    let mut unfinished = 0;
    for length in 0..file.len() {
        match again(&file[..length]) {
            Ok(report) => {
                assert!(!report.is_finished, "{length}");
                unfinished += 1;
            }
            Err(RecordError::Foreign) => assert!(length < 8),
            Err(RecordError::Damaged(_)) => assert!(length >= 8),
            Err(other) => panic!("{length}: {other}"),
        }
    }
    // Behind the head, the input and each step.
    assert_eq!(unfinished, 5);
    let longer = [file.as_slice(), &[7, 0, 0, 0, 0]].concat();
    assert!(matches!(again(&longer), Err(RecordError::Damaged(_))));
}

#[test]
fn a_bit_that_was_changed_in_the_outputs_is_found() {
    let mut flight = Flight::begin();
    flight.steps(1);
    let file = flight.end();
    // The last output stands before the block that ends the file.
    let last = file.len() - 5 - 1;
    for bit in 0..8 {
        let mut changed = file.clone();
        changed[last] ^= 1 << bit;
        assert!(matches!(again(&changed), Err(RecordError::Damaged(_))));
    }
}

#[test]
fn another_file_or_format_is_refused() {
    let mut file = Flight::begin().end();
    file[8] = 2;
    assert!(matches!(again(&file), Err(RecordError::Format(2))));
    file[0] = b'B';
    assert!(matches!(again(&file), Err(RecordError::Foreign)));
}

#[test]
fn a_valid_number_that_is_none_is_a_fault_of_the_part() {
    for flow in [f64::NAN, f64::INFINITY] {
        let mut flight = Flight::begin();
        flight.steps(1);
        flight.flow(flow);
        let failed = flight.step();
        assert!(
            matches!(&failed, Err(RecordError::NotFinite { name, index: 0 }) if name == "left_kg"),
            "{failed:?}"
        );
    }
    // One that is not valid may be anything.
    let none = Output::number(Place::of(0), State::NoData, f64::NAN);
    assert!(head().cells(&[none]).is_ok());
}

#[test]
fn what_the_head_does_not_have_is_refused() {
    let output = |name| Output::flag(Place::of(name), State::Valid, true);
    assert!(head().cells(&[output(1), output(4)]).is_err());
    assert!(head().cells(&[output(1), output(1)]).is_err(), "twice");
    let input = |place, body| Input {
        place,
        at: Time::START,
        under: Events::new().last(),
        state: State::Valid,
        body,
    };
    assert!(
        head()
            .check_input(&input(tank::NOTE, Body::Bits(1)))
            .is_err()
    );
    assert!(
        head()
            .check_input(&input(tank::FLOW, Body::Bytes(Vec::new())))
            .is_err()
    );
    assert!(
        head()
            .check_input(&input(Place::of(4), Body::Bits(1)))
            .is_err()
    );
}

#[test]
fn an_entry_beyond_two_bytes_is_an_error_and_not_cut() {
    let last = Place::entry(1, 65_535).expect("the last one");
    assert_eq!(last.index, 65_535);
    assert!(Place::entry(1, 65_536).is_err());

    let mut many = head();
    let name = |number: usize| format!("n{number}");
    let named = many.outputs[0].clone();
    many.outputs = (0..65_536)
        .map(|number| crate::Named {
            name: name(number),
            ..named.clone()
        })
        .collect();
    assert!(Recorder::begin(Vec::new(), many.clone()).is_err());
    many.outputs.pop();
    assert!(Recorder::begin(Vec::new(), many).is_ok());
}

/// Each state is read as what it was written as, and each changes the digest.
#[test]
fn every_state_has_a_number_of_its_own() {
    use avionics_base::readings::Failure;
    let failures = [
        Failure::Told,
        Failure::NotFinite,
        Failure::OutOfRange,
        Failure::Silent,
        Failure::Ahead,
    ];
    let states = [State::Valid, State::NoData, State::Test];
    let states = states.into_iter().chain(failures.map(State::Failed));
    let mut digests = Vec::new();
    for (number, state) in (0..).zip(states) {
        assert_eq!(state_code(state), number);
        let cell = Cell { state, bits: 1 };
        digests.push(digest_of(&Cells::from([(Place::of(3), cell)])));
        let mut recorder = Recorder::begin(Vec::new(), head()).expect("a recording");
        let output = Output::whole(Place::of(3), state, 1);
        recorder.step(Time::START, &[output]).expect("written");
        let file = recorder.finish().expect("written");
        let mut rows = &file[12..];
        let head = crate::code::read_row(&mut rows);
        assert!(head.is_err(), "a head is no row");
        let Ok(Some(crate::row::Row::Step(step))) = crate::code::read_row(&mut rows) else {
            panic!("no step");
        };
        assert_eq!(step.cells, [(Place::of(3), Some(cell))]);
    }
    digests.sort_unstable();
    digests.dedup();
    assert_eq!(digests.len(), 8);
}
