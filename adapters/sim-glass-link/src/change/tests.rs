// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! States made again from their changes.

use super::{BLOCK, apply, between};
use crate::error::LinkError;

const LONGEST: usize = 1 << 20;

/// Bytes with no pattern in them.
fn noise(long: usize, seed: u64) -> Vec<u8> {
    let next = |number: &u64| Some(number.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(11));
    let numbers = std::iter::successors(Some(seed), next).skip(4);
    numbers
        .map(|number| (number >> 56) as u8)
        .take(long)
        .collect()
}

/// The change from one to the other, which must lead there.
fn change(before: &[u8], now: &[u8]) -> Vec<u8> {
    let change = between(before, now);
    assert_eq!(apply(before, &change, LONGEST).unwrap(), now);
    change
}

#[test]
fn what_stood_still_is_not_sent_again() {
    let weather = noise(200_000, 1);
    let state = |clock: u8, plan: &[u8]| {
        let live = [clock; 200];
        [&live[..], plan, &weather, &live[..]].concat()
    };
    // The plan grows, so that all behind it moves.
    let (before, now) = (state(1, b"KTST"), state(2, b"KTST KABL"));
    assert!(change(&before, &now).len() < 1_000);
    assert_eq!(change(&now, &now).len(), 8, "one step");
}

#[test]
fn a_field_of_zeros_is_found_where_it_was() {
    let mut before = [noise(500, 2), vec![0; 100_000], noise(500, 3)].concat();
    let now = {
        let mut now = before.clone();
        now[40_000] = 9;
        now[200] ^= 1;
        now
    };
    assert!(change(&before, &now).len() < 300);
    before.truncate(60_000);
    assert!(change(&before, &now).len() < 1_500);
}

#[test]
fn states_with_nothing_in_common_are_sent_whole() {
    let (one, other) = (noise(5_000, 4), noise(7_000, 5));
    assert_eq!(change(&one, &other).len(), other.len() + 8);
    assert_eq!(change(&[], &one).len(), one.len() + 8);
    assert!(change(&one, &[]).is_empty());
    for long in [1, BLOCK - 1, BLOCK, BLOCK + 1] {
        change(&one[..long], &one[..long]);
        change(&one[..long], &one[..BLOCK]);
        change(&one, &one[one.len() - long..]);
    }
}

#[test]
fn every_kind_of_edit_leads_to_the_new_state() {
    let mut state = noise(3_000, 6);
    for round in 0..200_u64 {
        let mut now = state.clone();
        let dice = noise(6, round + 100);
        let at = usize::from(dice[0]) * now.len() / 256;
        let to = (at + usize::from(dice[1])).min(now.len());
        match dice[2] % 3 {
            0 => drop(now.drain(at..to)),
            1 => drop(now.splice(at..at, noise(usize::from(dice[3]), round))),
            _ => now[at..to].reverse(),
        }
        change(&state, &now);
        state = now;
    }
}

#[test]
fn a_change_that_is_damaged_or_of_another_state_is_refused() {
    let (before, now) = (noise(1_000, 7), noise(900, 8));
    let good = [between(&before, &before), between(&before, &now)].concat();
    let refused = |before: &[u8], change: &[u8], longest| {
        matches!(apply(before, change, longest), Err(LinkError::Foreign(_)))
    };
    assert!(!refused(&before, &good, LONGEST));
    assert!(refused(&before[..999], &good, LONGEST));
    assert!(refused(&before, &good, 1_899), "too long");
    for cut in [1, 4, 7, 9, 15, good.len() - 1] {
        assert!(refused(&before, &good[..cut], LONGEST), "{cut}");
    }
}
