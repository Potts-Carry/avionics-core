// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is read of the values on a list.

use crate::{Kind, List};

fn list() -> List {
    let numbers = [("A", "feet"), ("B", "bool")];
    let numbers = numbers.map(|(name, unit)| (name.to_owned(), unit));
    List::of(numbers).with("TITLE", "", Kind::Text)
}

/// A value of the list as the simulator sends it.
fn number(datum: u32, value: f64) -> Vec<u8> {
    let mut bytes = datum.to_le_bytes().to_vec();
    bytes.extend(value.to_le_bytes());
    bytes
}

fn word(datum: u32, text: &[u8]) -> Vec<u8> {
    let mut bytes = datum.to_le_bytes().to_vec();
    bytes.extend(text);
    bytes.resize(4 + 32, 0);
    bytes
}

#[test]
fn values_are_found_by_their_numbers_and_one_left_out_is_missing() {
    let bytes = [word(2, b" A light single "), number(1, 1.0)].concat();
    let values = list().read(2, &bytes);
    assert_eq!(values.word("TITLE"), Some("A light single"));
    assert!(values.flag("B"));
    assert_eq!(values.number("A"), None);
    assert!(!values.flag("A"));
    assert_eq!(list().read(1, &word(2, b"")).word("TITLE"), None);
}

#[test]
fn nothing_is_read_behind_what_cannot_be_read() {
    let unknown = [number(0, 5.0), number(9, 6.0), number(1, 1.0)].concat();
    let values = list().read(3, &unknown);
    assert_eq!((values.number("A"), values.number("B")), (Some(5.0), None));
    let cut_off = [number(0, 5.0), number(1, 1.0)].concat();
    let values = list().read(2, &cut_off[..20]);
    assert_eq!((values.number("A"), values.number("B")), (Some(5.0), None));
    // More are told of than came.
    assert_eq!(list().read(u32::MAX, &[]).number("A"), None);
}

#[test]
fn values_without_numbers_are_read_in_the_order_of_the_list_or_not_at_all() {
    // As the simulator tells of an aircraft around: no number stands before a value.
    let bytes = [
        &number(0, 5.0)[4..],
        &number(0, 1.0)[4..],
        &word(0, b"N1")[4..],
    ]
    .concat();
    let values = list().read_in_order(3, &bytes);
    assert_eq!(values.number("A"), Some(5.0));
    assert!(values.flag("B"));
    assert_eq!(values.word("TITLE"), Some("N1"));
    for count in [2, 4] {
        let values = list().read_in_order(count, &bytes);
        assert_eq!(values.number("A"), None, "{count} of 3");
    }
    // What was cut off is missing.
    let values = list().read_in_order(3, &bytes[..12]);
    assert_eq!((values.number("A"), values.number("B")), (Some(5.0), None));
}
