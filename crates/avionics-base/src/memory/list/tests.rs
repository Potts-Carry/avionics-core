// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::hash::{DefaultHasher, Hash, Hasher};
use std::string::ToString;
use std::vec::Vec;

use super::*;

mod edits;
mod in_place;

type Three = List<u16, 3>;

fn list(items: &[u16]) -> Three {
    Three::try_from(items).expect("it fits")
}

#[test]
fn a_full_list_refuses_and_stays_as_it_is() {
    let mut full = list(&[1, 2, 3]);
    assert_eq!(full.push(4), Err(Full));
    assert_eq!(*full, [1, 2, 3]);
    assert_eq!(Three::try_from(&[1, 2, 3, 4][..]), Err(Full));
    assert_eq!(List::<u16, 0>::new().push(1), Err(Full));
}

#[test]
fn it_is_lent_as_far_as_it_is_filled() {
    let mut some = Three::new();
    assert_eq!((some.len(), some.is_empty(), &*some), (0, true, &[][..]));
    assert_eq!((some.pop(), some.first_mut()), (None, None));
    some.push(7).expect("it fits");
    some.push(8).expect("it fits");
    assert_eq!((some.len(), &*some, some.get(2)), (2, &[7, 8][..], None));
    some[1] = 9;
    assert_eq!(some.iter().copied().collect::<Vec<_>>(), [7, 9]);
    assert_eq!(some.clone().into_iter().collect::<Vec<_>>(), [7, 9]);
    assert_eq!(some.pop(), Some(9));
    assert_eq!(*some, [7]);
    some.truncate(2);
    assert_eq!(*some, [7], "it does not grow");
    some.clear();
    assert!(some.is_empty());
}

/// What was there before leaves copies behind the end.
#[test]
fn what_lies_behind_the_end_is_not_compared() {
    let mut cut = list(&[5, 6, 7]);
    cut.truncate(1);
    let fresh = list(&[5]);
    let hash = |list: &Three| {
        let mut state = DefaultHasher::new();
        list.hash(&mut state);
        state.finish()
    };
    assert_eq!(cut, fresh);
    assert_eq!(cut.cmp(&fresh), Ordering::Equal);
    assert_eq!(hash(&cut), hash(&fresh));
    assert_eq!(std::format!("{cut:?}"), "[5]");
    assert!(cut < list(&[5, 0]) && list(&[5, 0]) < list(&[6]));
}

#[test]
fn it_is_stored_as_a_vec_is_and_one_too_long_is_refused() {
    for items in [&[][..], &[1], &[1, 300, 3]] {
        let bytes = postcard::to_stdvec(items).expect("bytes");
        assert_eq!(postcard::to_stdvec(&list(items)).expect("bytes"), bytes);
        assert_eq!(postcard::from_bytes(&bytes), Ok(list(items)));
        let text = serde_json::to_string(items).expect("text");
        assert_eq!(serde_json::to_string(&list(items)).expect("text"), text);
        assert_eq!(
            serde_json::from_str::<Three>(&text).expect("a list"),
            list(items)
        );
    }
    let long = [1_u16, 2, 3, 4];
    let bytes = postcard::to_stdvec(&long[..]).expect("bytes");
    assert!(postcard::from_bytes::<Three>(&bytes).is_err());
    let error = serde_json::from_str::<Three>("[1, 2, 3, 4]").expect_err("too long");
    assert!(error.to_string().contains("no room left"), "{error}");
}
