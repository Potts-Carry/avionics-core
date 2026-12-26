// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

const OWN: Option<Device> = Some([1; 16]);

/// One whose cockpit has taken three textures.
fn taken(now: Instant) -> Lending {
    let mut lending = Lending::default();
    lending.named([1; 16]);
    assert_eq!(lending.turn(OWN, now), None);
    lending.offered(3);
    // The picture goes on as before until there is an answer.
    assert_eq!(lending.turn(OWN, now), Some(Turn::Memory));
    lending.answered(true);
    lending
}

/// The next turn, and the picture in the texture is finished at once.
fn next(lending: &mut Lending, freed: &[u8], now: Instant) -> Turn {
    for texture in freed {
        lending.freed(*texture);
    }
    let turn = lending.turn(OWN, now).unwrap();
    if let Turn::Into(texture) = turn {
        assert!(lending.finished(texture));
    }
    turn
}

#[test]
fn each_texture_is_drawn_into_once_until_it_is_back() {
    let now = Instant::now();
    let mut lending = taken(now);
    let mut turn = |freed: &[u8]| next(&mut lending, freed, now);
    assert_eq!([turn(&[]), turn(&[]), turn(&[])], [0, 1, 2].map(Turn::Into));
    assert_eq!(turn(&[]), Turn::Wait);
    // One that is not ours, and one that comes back twice.
    assert_eq!(turn(&[7, 1, 1]), Turn::Into(1));
    assert_eq!(turn(&[]), Turn::Wait);
    // The one that was away longest is next.
    assert_eq!(turn(&[2, 0]), Turn::Into(2));
}

#[test]
fn a_texture_that_is_drawn_into_is_neither_given_twice_nor_taken_back() {
    let now = Instant::now();
    let mut lending = taken(now);
    assert!(!lending.finished(0), "it was not its turn yet");
    for _ in 0..2 {
        assert_eq!(lending.turn(OWN, now), Some(Turn::Into(0)));
    }
    assert!(!lending.freed(0));
    assert!(!lending.finished(1));
    assert!(lending.finished(0));
    assert!(!lending.finished(0), "the cockpit has it");
    assert_eq!(next(&mut lending, &[], now), Turn::Into(1));
    assert_eq!(next(&mut lending, &[], now), Turn::Into(2));
    assert_eq!(next(&mut lending, &[], now), Turn::Wait);
}

#[test]
fn only_a_deck_that_waits_is_told_of_a_texture() {
    let now = Instant::now();
    let mut lending = taken(now);
    for texture in 0..3 {
        assert_eq!(next(&mut lending, &[], now), Turn::Into(texture));
    }
    assert!(!lending.freed(0));
    assert_eq!(next(&mut lending, &[], now), Turn::Into(0));
    assert_eq!(next(&mut lending, &[], now), Turn::Wait);
    assert!(!lending.freed(3), "there is none");
    assert!(lending.freed(1));
    assert_eq!(next(&mut lending, &[], now), Turn::Into(1));
    assert!(!lending.freed(2), "it waits no longer");
}

#[test]
fn while_the_cockpit_draws_nothing_pictures_go_through_main_memory() {
    let now = Instant::now();
    let mut lending = taken(now);
    let mut turn =
        |freed: &[u8], after: u64| next(&mut lending, freed, now + Duration::from_millis(after));
    assert_eq!([0; 3].map(|at| turn(&[], at)), [0, 1, 2].map(Turn::Into));
    assert_eq!(turn(&[], 40), Turn::Wait);
    assert_eq!(turn(&[], 280), Turn::Wait);
    assert_eq!(turn(&[], 300), Turn::Memory);
    assert_eq!(turn(&[], 60_000), Turn::Memory);
    // It draws again, and the next one stays with the graphics processor.
    assert_eq!(turn(&[0, 1], 60_040), Turn::Into(0));
    assert_eq!(turn(&[], 60_080), Turn::Into(1));
    assert_eq!(turn(&[], 60_120), Turn::Wait);
}

#[test]
fn it_stays_with_main_memory_where_nothing_can_be_shared() {
    let now = Instant::now();
    let turn = |lending: &mut Lending| lending.turn(OWN, now).unwrap();
    // The cockpit has named no graphics processor, or another one, or ours cannot lend.
    assert_eq!(turn(&mut Lending::default()), Turn::Memory);
    assert_eq!(Lending::default().turn(None, now), Some(Turn::Memory));
    let mut lending = Lending::default();
    lending.named([2; 16]);
    assert_eq!(turn(&mut lending), Turn::Memory);
    assert_eq!(lending.turn(None, now), Some(Turn::Memory));
    // An answer to an offer that was never made.
    lending.answered(true);
    assert_eq!(turn(&mut lending), Turn::Memory);
    // None could be made, or the cockpit opened none, or drawing into one has failed.
    let mut none = Lending::default();
    none.named([1; 16]);
    none.offered(0);
    none.answered(true);
    let mut refused = Lending::default();
    refused.named([1; 16]);
    refused.offered(3);
    refused.answered(false);
    refused.answered(true);
    let mut failed = taken(now);
    assert_eq!(turn(&mut failed), Turn::Into(0));
    failed.offered(0);
    for mut lending in [none, refused, failed] {
        assert!(!lending.finished(0));
        assert!(!lending.freed(0));
        assert_eq!(turn(&mut lending), Turn::Memory);
    }
}
