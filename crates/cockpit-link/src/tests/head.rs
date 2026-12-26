// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Lengths and unknown kinds.

use super::*;
use crate::LONGEST_BODY;

/// All pixels of the largest picture, and the 31 bytes before them.
const LONGEST: u32 = 4_096 * 4_096 * 4 + 31;

fn head(kind: u8, mark: u8, length: u32, from: End) -> Result<Head, Fault> {
    let [a, b, c, d] = length.to_le_bytes();
    Head::read([kind, mark, a, b, c, d], from)
}

#[test]
fn an_unknown_kind_that_matters_ends_the_link_and_another_is_passed_over() {
    // Those that are kept free are among them, and each end has its own.
    for (from, kinds) in [
        (End::Deck, [0, 7, 9, 10, 11, 65, 255]),
        (End::Cockpit, [0, 1, 64, 77, 78, 126, 255]),
    ] {
        for kind in kinds {
            assert_eq!(head(kind, 1, 9, from), Err(Fault::Unknown { kind }));
            // Other bits of the mark mean nothing.
            for mark in [0, 2, 254] {
                let head = head(kind, mark, 9_999, from).unwrap();
                assert_eq!((head.fields(), head.rest()), (0, 9_999));
                let read = match from {
                    End::Deck => FromDeck::read(&head, &[]).map(|read| read.is_none()),
                    End::Cockpit => FromCockpit::read(&head, &[]).map(|read| read.is_none()),
                };
                assert_eq!(read, Ok(true));
            }
        }
    }
}

#[test]
fn a_length_is_refused_before_there_is_room_for_it() {
    let longest = u32::try_from(LONGEST_BODY).unwrap();
    for (from, kind, mark, most) in [
        (End::Deck, 1, 1, LONGEST),
        (End::Deck, 2, 1, longest),
        (End::Deck, 200, 0, LONGEST),
        (End::Cockpit, 71, 1, longest),
        (End::Cockpit, 200, 0, LONGEST),
    ] {
        let taken = head(kind, mark, most, from).unwrap();
        assert!(taken.fields() <= LONGEST_BODY);
        assert_eq!(
            taken.fields() + taken.rest(),
            usize::try_from(most).unwrap()
        );
        for length in [most + 1, u32::MAX] {
            let refused = head(kind, mark, length, from);
            assert_eq!(refused, Err(Fault::TooLong { kind, length }));
        }
    }
}

#[test]
fn fields_of_a_later_version_are_left_out() {
    let mut later = message(66, &[1]);
    later[2] = 4;
    later.extend([7, 7, 7]);
    assert_eq!(from_cockpit(&later), Ok(Some(FromCockpit::Paused(true))));
}

#[test]
fn a_fault_says_what_is_wrong() {
    let said = |fault: Fault| std::format!("{fault}");
    assert_eq!(
        said(Fault::Unknown { kind: 9 }),
        "a message of kind 9 matters and is not known here"
    );
    assert_eq!(
        said(Fault::TooLong {
            kind: 2,
            length: 300
        }),
        "a message of kind 2 cannot have 300 bytes"
    );
}
