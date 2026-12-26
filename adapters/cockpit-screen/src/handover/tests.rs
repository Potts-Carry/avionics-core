// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The simulator's side sees the newest picture once, and never an old one.

use super::*;

fn image(shade: u8) -> Image {
    let mut image = Image::default();
    image.become_copy(NonZeroU64::MIN, [2, 1], &[shade; 8]);
    image
}

#[test]
fn the_newest_picture_is_taken_once() {
    let (handover, now) = (Handover::default(), Instant::now());
    assert_eq!(handover.look(now), Glass::Dark);
    handover.put(image(1), now);
    // One that was never looked at gives its memory for the next.
    assert_eq!(handover.put(image(2), now), image(1));
    assert_eq!(handover.look(now), Glass::New(image(2)));
    assert_eq!(handover.look(now), Glass::Same);
}

#[test]
fn a_picture_nobody_vouches_for_goes_dark_and_comes_back() {
    let (handover, now) = (Handover::default(), Instant::now());
    handover.put(image(1), now);
    assert_eq!(handover.look(now), Glass::New(image(1)));
    let late = now + STALE + Duration::from_millis(1);
    assert_eq!(handover.look(now + STALE), Glass::Same);
    assert!(!handover.is_live(late));
    assert_eq!(handover.look(late), Glass::Dark);
    handover.vouch(late);
    assert!(handover.is_live(late));
    assert_eq!(handover.look(late), Glass::Same);
}

#[test]
fn a_picture_taken_away_cannot_be_vouched_for() {
    let (handover, now) = (Handover::default(), Instant::now());
    handover.put(image(1), now);
    handover.darken();
    handover.vouch(now);
    assert_eq!(handover.look(now), Glass::Dark);
    handover.put(image(3), now);
    assert_eq!(handover.look(now), Glass::New(image(3)));
}

#[test]
fn looking_does_not_wait() {
    let (handover, now) = (Handover::default(), Instant::now());
    handover.put(image(1), now);
    handover.with(|_| assert_eq!(handover.look(now), Glass::Busy));
}

#[test]
fn memory_goes_round() {
    let (handover, now) = (Handover::default(), Instant::now());
    handover.put(image(1), now);
    let Glass::New(taken) = handover.look(now) else {
        panic!("a picture waits");
    };
    let place = taken.rgba().as_ptr();
    handover.give_back(taken);
    assert_eq!(handover.put(image(2), now).rgba().as_ptr(), place);
}

#[test]
fn a_picture_that_waits_is_passed_over_for_a_newer_one_in_a_texture() {
    let (handover, now) = (Handover::default(), Instant::now());
    handover.put(image(1), now);
    let later = now + STALE;
    handover.lend(later);
    assert_eq!(handover.look(later + STALE), Glass::Same);
    // Its memory is used again.
    assert_eq!(handover.put(image(2), later), image(1));
}
