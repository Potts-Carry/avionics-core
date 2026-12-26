// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::{Due, Offer, Turns, WaitingScreen};

/// What a unit has to show after so many steps. Two frames are told apart by their brightness.
fn offer(brightness: f32, steps: u64) -> Option<Offer> {
    Some(Offer {
        frame: frame(brightness),
        steps,
        is_flown_by: true,
    })
}

/// The same without all that one flies by.
fn poor(brightness: f32, steps: u64) -> Option<Offer> {
    offer(brightness, steps).map(|offer| Offer {
        is_flown_by: false,
        ..offer
    })
}

/// The steps of the picture, if there is one.
fn steps(screen: &WaitingScreen<Broken>) -> Option<u64> {
    match screen.shown() {
        Shown::Dark => None,
        Shown::Picture { steps, .. } => Some(steps),
    }
}

#[test]
fn a_picture_stands_until_its_turn_comes_but_not_for_long() {
    let (mut screen, mut camera) = (WaitingScreen::new(), Stand::default());
    assert_eq!(screen.look(offer(0.1, 1), SIZE, START), Due::Now);
    assert_eq!(screen.draw(&mut camera), Some(Went::Drawn));
    assert_eq!(screen.draw(&mut camera), None, "nothing is drawn twice");
    assert_eq!(screen.look(offer(0.1, 2), SIZE, START), Due::Nothing);
    assert_eq!(steps(&screen), Some(2), "it is still what there is to show");
    assert_eq!(screen.look(offer(0.2, 11), SIZE, START), Due::Soon);
    assert_eq!(steps(&screen), Some(2), "it is the old one");
    assert_eq!(screen.look(offer(0.2, 12), SIZE, START), Due::Now);
    // One of another size cannot stand.
    assert_eq!(screen.look(offer(0.2, 3), [1, 1], START), Due::Now);
}

#[test]
fn the_next_look_finds_what_is_new_then() {
    let (mut screen, mut camera) = (WaitingScreen::new(), Stand::default());
    screen.look(offer(0.1, 1), SIZE, START);
    screen.draw(&mut camera);
    screen.look(offer(0.2, 2), SIZE, START);
    // It is again as the picture has it.
    assert_eq!(screen.look(offer(0.1, 3), SIZE, START), Due::Nothing);
    assert_eq!(screen.draw(&mut camera), None);
    assert_eq!(camera.asked, 1);
}

#[test]
fn without_an_offer_the_screen_is_dark_and_nothing_waits() {
    let (mut screen, mut camera) = (WaitingScreen::new(), Stand::default());
    screen.look(offer(0.1, 1), SIZE, START);
    screen.draw(&mut camera);
    screen.look(offer(0.2, 2), SIZE, START);
    assert_eq!(screen.look(None, SIZE, START), Due::Nothing);
    assert_eq!((steps(&screen), screen.is_flown_by()), (None, false));
    assert_eq!(screen.draw(&mut camera), None);
}

#[test]
fn what_cannot_be_drawn_leaves_no_old_picture_and_comes_back_a_while_later() {
    let (mut screen, mut camera) = (WaitingScreen::new(), Stand::default());
    screen.look(offer(0.1, 1), SIZE, START);
    screen.draw(&mut camera);
    camera.broken = Some("broken");
    screen.look(offer(0.2, 2), SIZE, START);
    let went = screen.draw(&mut camera);
    assert_eq!(went, Some(Went::Failed { news: true }));
    assert!(screen.failure().is_some());
    assert_eq!((steps(&screen), screen.is_flown_by()), (None, false));
    camera.broken = None;
    assert_eq!(screen.look(offer(0.2, 3), SIZE, START), Due::Nothing);
    assert_eq!(screen.look(offer(0.2, 4), SIZE, START + RETRY), Due::Now);
    assert_eq!(screen.draw(&mut camera), Some(Went::Drawn));
}

#[test]
fn a_picture_that_waits_is_flown_by_only_if_the_old_and_the_new_one_are() {
    for (old, new, meanwhile) in [
        (offer(0.1, 1), offer(0.2, 2), true),
        (offer(0.1, 1), poor(0.2, 2), false),
        (poor(0.1, 1), offer(0.2, 2), false),
        (poor(0.1, 1), poor(0.2, 2), false),
    ] {
        let (mut screen, mut camera) = (WaitingScreen::new(), Stand::default());
        let then = new.as_ref().is_some_and(|new| new.is_flown_by);
        screen.look(old, SIZE, START);
        assert!(!screen.is_flown_by(), "it is dark");
        screen.draw(&mut camera);
        assert_eq!(screen.look(new, SIZE, START), Due::Soon);
        assert_eq!(screen.is_flown_by(), meanwhile);
        screen.draw(&mut camera);
        assert_eq!(screen.is_flown_by(), then);
    }
}

#[test]
fn two_screens_with_something_new_in_every_frame_are_drawn_in_turn() {
    let mut screens = [WaitingScreen::new(), WaitingScreen::new()];
    let mut cameras = [Stand::default(), Stand::default()];
    let mut turns = Turns::new();
    let mut show = |step: u8| {
        let new = || offer(f32::from(step) / 100.0, u64::from(step));
        let due = screens.each_mut().map(|one| one.look(new(), SIZE, START));
        let all = screens.iter_mut().zip(&mut cameras);
        for ((screen, camera), is_drawn) in all.zip(turns.take(due)) {
            if is_drawn {
                screen.draw(camera);
            }
        }
        cameras.each_ref().map(|camera| camera.asked)
    };
    let drawn: Vec<[u8; 2]> = (1..=5).map(&mut show).collect();
    assert_eq!(drawn, [[1, 1], [2, 1], [2, 2], [3, 2], [3, 3]]);
    // Those that are too old do not wait.
    assert_eq!(show(30), [4, 4]);
}
