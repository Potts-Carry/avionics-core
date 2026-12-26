// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A list larger than the stack of the thread that works on it.

use std::sync::Mutex;
use std::thread;

use super::*;

const LEGS: usize = 300;
/// The stack of the thread, bytes: less than half of the list.
const STACK: usize = 128 * 1024;

/// An item of a kilobyte.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Large([u64; 128]);

type Long = List<Large, LEGS>;

static LONG: Mutex<Long> = Mutex::new(List::with_room(Large([0; 128])));
static BESIDE: Mutex<Long> = Mutex::new(List::with_room(Large([0; 128])));

fn numbered(number: u64) -> Large {
    Large([number; 128])
}

/// The numbers of the items stand in this order.
fn assert_numbers(list: &Long, numbers: impl IntoIterator<Item = u64>) {
    assert!(list.iter().map(|item| item.0[127]).eq(numbers));
}

fn fill(list: &mut Long) {
    assert!(list.is_empty());
    for number in 0..LEGS as u64 {
        assert_eq!(list.push(numbered(number)), Ok(()));
    }
    assert_eq!(list.push(numbered(0)), Err(Full));
    assert_numbers(list, 0..300);
}

fn work() {
    let mut long = LONG.lock().expect("a list");
    let long = &mut *long;
    fill(long);
    assert_eq!(long.insert(1, numbered(0)), Err(EditRefused::Full));
    assert_eq!(long.remove(10), Some(numbered(10)));
    assert_eq!(long.insert(0, numbered(10)), Ok(()));
    assert_numbers(long, [10].into_iter().chain(0..10).chain(11..300));
    assert_eq!(long.splice(0..11, &[numbered(7)]), Ok(()));
    long.retain(|item| item.0[0] % 2 == 1);
    assert_numbers(long, (7..300).step_by(2).filter(|n| *n == 7 || *n > 10));

    let mut beside = BESIDE.lock().expect("a list");
    beside.clone_from(long);
    assert!(*beside == *long);
    beside.clear();
    fill(&mut beside);
    long.clone_from(&beside);
    assert_numbers(long, 0..300);
    long.clear();
    fill(long);
}

#[test]
fn a_long_list_is_worked_on_with_a_stack_smaller_than_itself() {
    assert!(size_of::<Long>() > 2 * STACK);
    let thread = thread::Builder::new().stack_size(STACK).spawn(work);
    thread.expect("a thread").join().expect("no fault");
}

#[test]
fn spare_items_are_not_shown_compared_or_stored() {
    const EMPTY: Three = List::with_room(9);
    let mut some = EMPTY;
    assert!(some.is_empty() && some == Three::new());
    assert_eq!(some.pop(), None);
    assert_eq!(postcard::to_stdvec(&some).expect("bytes"), [0]);
    some.push(4).expect("it fits");
    assert_eq!(some, list(&[4]));
    assert!(List::<u16, 0>::with_room(1).is_empty());
}

#[test]
fn items_that_cannot_be_copied_get_their_places_from_a_constant() {
    #[derive(Debug, Clone, PartialEq)]
    struct NoCopy(u16);
    static LIST: Mutex<List<NoCopy, 2>> = Mutex::new(List::with_places([const { NoCopy(9) }; 2]));
    let mut list = LIST.lock().expect("a list");
    assert!(list.is_empty() && list.pop().is_none());
    list.push(NoCopy(1)).expect("it fits");
    list.push(NoCopy(2)).expect("it fits");
    assert_eq!(list.push(NoCopy(3)), Err(Full));
    assert_eq!(list.items(), [NoCopy(1), NoCopy(2)]);
}
