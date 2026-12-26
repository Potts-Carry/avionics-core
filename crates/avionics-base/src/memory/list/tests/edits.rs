// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Edits in the middle of a list, beside the same ones on a `Vec`.

use std::format;
use std::string::String;

use super::*;

const ROOM: usize = 8;
const STEPS: usize = 200_000;

type Words = List<String, ROOM>;

/// Which items are kept.
type Keeps = fn(&u16) -> bool;

/// Numbers that are the same in every run.
struct Dice(u64);

impl Dice {
    /// A number from 0 to `most`.
    fn upto(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % (most + 1)
    }

    fn word(&mut self) -> String {
        format!("{}", self.upto(999))
    }
}

#[test]
fn an_item_goes_in_at_the_start_the_middle_and_the_end() {
    for (at, whole) in [(0, [9, 1, 2]), (1, [1, 9, 2]), (2, [1, 2, 9])] {
        let mut some = list(&[1, 2]);
        assert_eq!(some.insert(at, 9), Ok(()));
        assert_eq!(*some, whole);
    }
    let mut empty = Three::new();
    assert_eq!(empty.insert(0, 4), Ok(()));
    assert_eq!(*empty, [4]);
}

#[test]
fn an_item_is_taken_from_the_start_the_middle_and_the_end() {
    for (at, left) in [(0, [2, 3]), (1, [1, 3]), (2, [1, 2])] {
        let mut full = list(&[1, 2, 3]);
        assert_eq!(full.remove(at), Some(at as u16 + 1));
        assert_eq!(*full, left);
        assert_eq!(full.remove(2), None, "there is none behind the end");
        assert_eq!(*full, left);
    }
    assert_eq!(Three::new().remove(0), None);
}

#[test]
fn a_range_gives_way_to_more_to_as_many_and_to_fewer() {
    let ways: [(Range<usize>, &[u16], &[u16]); 7] = [
        (0..0, &[8], &[8, 1, 2]),
        (1..1, &[8], &[1, 8, 2]),
        (2..2, &[8], &[1, 2, 8]),
        (0..1, &[8, 9], &[8, 9, 2]),
        (1..2, &[8], &[1, 8]),
        (0..2, &[], &[]),
        (0..2, &[7, 8, 9], &[7, 8, 9]),
    ];
    for (range, items, whole) in ways {
        let mut some = list(&[1, 2]);
        assert_eq!(some.splice(range.clone(), items), Ok(()), "{range:?}");
        assert_eq!(&*some, whole, "{range:?}");
    }
    let mut empty = Three::new();
    assert_eq!(empty.splice(0..0, &[]), Ok(()));
    assert_eq!(empty.splice(0..0, &[1, 2, 3]), Ok(()));
    assert_eq!(*empty, [1, 2, 3]);
}

#[test]
fn what_does_not_fit_and_what_has_no_place_are_told_apart() {
    use EditRefused::{Full, NoSuchPlace};
    let mut full = list(&[1, 2, 3]);
    assert_eq!(full.insert(1, 9), Err(Full));
    assert_eq!(full.insert(4, 9), Err(NoSuchPlace), "before it is full");
    assert_eq!(full.splice(1..2, &[8, 9]), Err(Full));
    assert_eq!(full.splice(2..4, &[]), Err(NoSuchPlace));
    assert_eq!(full.splice(4..4, &[]), Err(NoSuchPlace));
    let turned = Range { start: 2, end: 1 };
    assert_eq!(full.splice(turned, &[]), Err(NoSuchPlace));
    assert_eq!(full.splice(0..usize::MAX, &[]), Err(NoSuchPlace));
    assert_eq!(*full, [1, 2, 3]);
    let mut none = List::<u16, 0>::new();
    assert_eq!(none.insert(0, 1), Err(Full));
    assert_eq!(none.splice(0..0, &[1]), Err(Full));
    assert_eq!(none.splice(0..0, &[]), Ok(()));
    assert_eq!(format!("{Full}"), format!("{}", super::Full));
}

#[test]
fn what_is_kept_keeps_its_order() {
    let ways: [(Keeps, &[u16]); 5] = [
        (|_| true, &[1, 2, 3]),
        (|_| false, &[]),
        (|item| *item != 1, &[2, 3]),
        (|item| *item != 2, &[1, 3]),
        (|item| *item != 3, &[1, 2]),
    ];
    for (keeps, left) in ways {
        let mut full = list(&[1, 2, 3]);
        full.retain(keeps);
        assert_eq!(&*full, left);
        let mut empty = Three::new();
        empty.retain(keeps);
        assert!(empty.is_empty());
    }
}

/// Does one edit to both. A refused one leaves the list as it was.
fn edit(dice: &mut Dice, list: &mut Words, vec: &mut Vec<String>) {
    let at = dice.upto(vec.len() + 1);
    match dice.upto(9) {
        0..=2 => {
            let word = dice.word();
            let wanted = if at > vec.len() {
                Err(EditRefused::NoSuchPlace)
            } else if vec.len() == ROOM {
                Err(EditRefused::Full)
            } else {
                vec.insert(at, word.clone());
                Ok(())
            };
            assert_eq!(list.insert(at, word), wanted);
        }
        3..=5 => {
            let end = dice.upto(vec.len() + 1);
            let items: Vec<String> = (0..dice.upto(ROOM / 2)).map(|_| dice.word()).collect();
            let wanted = if at > end || end > vec.len() {
                Err(EditRefused::NoSuchPlace)
            } else if vec.len() - (end - at) + items.len() > ROOM {
                Err(EditRefused::Full)
            } else {
                vec.splice(at..end, items.iter().cloned());
                Ok(())
            };
            assert_eq!(list.splice(Range { start: at, end }, &items), wanted);
        }
        6 => {
            let wanted = (at < vec.len()).then(|| vec.remove(at));
            assert_eq!(list.remove(at), wanted);
        }
        7 => {
            let digit = format!("{}", dice.upto(9));
            vec.retain(|word| !word.contains(&digit));
            list.retain(|word| !word.contains(&digit));
        }
        8 => {
            let word = dice.word();
            let wanted = if vec.len() == ROOM {
                Err(Full)
            } else {
                vec.push(word.clone());
                Ok(())
            };
            assert_eq!(list.push(word), wanted);
        }
        _ if dice.upto(9) == 0 => {
            vec.clear();
            list.clear();
        }
        _ => assert_eq!(list.pop(), vec.pop()),
    }
}

#[test]
fn many_edits_leave_what_they_leave_in_a_vec() {
    let mut dice = Dice(0x5EED_0F11_57ED_1757);
    let (mut list, mut vec) = (Words::new(), Vec::new());
    let mut beside = Words::new();
    let mut lengths = [0_usize; ROOM + 1];
    for step in 0..STEPS {
        edit(&mut dice, &mut list, &mut vec);
        assert_eq!(*list, *vec, "step {step}");
        beside.clone_from(&list);
        assert_eq!(beside, list, "step {step}");
        lengths[list.len()] += 1;
    }
    let least = lengths.into_iter().min();
    assert!(
        least > Some(STEPS / 100),
        "every length is met: {lengths:?}"
    );
}
