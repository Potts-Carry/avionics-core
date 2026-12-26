// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The picture on the screen is the present one of its own display, or none.

use super::*;
use crate::{STALE, Stamp};

#[test]
fn a_picture_arrives_and_the_deck_hears_that_it_is_shown() {
    let mut server = server();
    let screen = screen(&server, Place::LEFT, 7);
    let rgba = [9; BYTES];
    let image = next_picture(&screen, || server.show(Place::LEFT, shows(5, &rgba, 1)));
    assert_eq!((image.size(), image.rgba()), (SIZE, rgba.as_slice()));
    let known = server.cockpit(Place::LEFT).unwrap();
    assert_eq!((known.wants, known.shown), (Some(SIZE), None));
    screen.give_back(image);
    wait("word that it is shown", || {
        server.cockpit(Place::LEFT).unwrap().shown == Some(5)
    });
    // A picture of another size is not sent. The one before is not vouched for, and goes dark.
    let mut steps = 1;
    wait("the dark", || {
        steps += 1;
        server.show(Place::LEFT, shows(6, &[1; BYTES * 2], steps));
        screen.look() == Glass::Dark
    });
    assert!(screen.is_linked() && screen.take_news().is_none());
    let image = next_picture(&screen, || {
        server.show(Place::LEFT, shows(8, &[2; BYTES], 2))
    });
    assert_eq!(image.rgba(), [2; BYTES]);
}

#[test]
fn each_place_has_its_own_picture_and_goes_dark_alone() {
    let mut server = server();
    let left = screen(&server, Place::LEFT, 7);
    let right = screen(&server, Place::RIGHT, 7);
    let mut steps = 0;
    let mut show = |left_is_on: bool| {
        steps += 1;
        let picture = shows(1, &[1; BYTES], steps);
        server.show(Place::LEFT, picture.filter(|_| left_is_on));
        server.show(Place::RIGHT, shows(1, &[2; BYTES], steps));
    };
    assert_eq!(next_picture(&left, || show(true)).rgba(), [1; BYTES]);
    assert_eq!(next_picture(&right, || show(true)).rgba(), [2; BYTES]);
    wait("the dark on the left", || {
        show(false);
        left.look() == Glass::Dark
    });
    let later = Instant::now() + STALE + Duration::from_millis(500);
    wait("the end of a while", || {
        show(false);
        assert_eq!(left.look(), Glass::Dark);
        assert!(right.is_live(), "the right one stays");
        Instant::now() > later
    });
}

#[test]
fn a_unit_that_is_not_stepped_goes_dark_unless_the_simulator_is_paused() {
    let mut server = server();
    let screen = screen(&server, Place::LEFT, 7);
    let mut show = |steps, paused| {
        let picture = shows(1, &[1; BYTES], steps);
        server.show(Place::LEFT, picture.map(|shows| Shows { paused, ..shows }));
    };
    next_picture(&screen, || show(1, false));
    let later = Instant::now() + STALE * 2;
    wait("the end of the pause", || {
        show(1, true);
        assert!(screen.is_live(), "a paused picture stays");
        Instant::now() > later
    });
    wait("the dark", || {
        show(1, false);
        screen.look() == Glass::Dark
    });
    // The same picture comes back with the steps.
    let mut steps = 1;
    wait("the picture", || {
        steps += 1;
        show(steps, false);
        screen.look() == Glass::Same
    });
}

#[test]
fn whoever_asks_is_told_when_each_picture_was_sent_and_when_it_came() {
    let mut server = server();
    let screen = screen(&server, Place::RIGHT, 7);
    let send = |server: &mut Server, number: u8| {
        let rgba = [number; BYTES];
        next_picture(&screen, || {
            server.show(Place::RIGHT, shows(number.into(), &rgba, 1));
        })
    };
    // Nobody has asked yet.
    send(&mut server, 40);
    // It is noted after it was sent, so one that follows shows that this has happened.
    send(&mut server, 41);
    assert_eq!(server.sent(), []);
    let before = Stamp::now();
    let images = [send(&mut server, 42), send(&mut server, 43)];
    let mut sent = Vec::new();
    wait("the instants", || {
        sent.extend(server.sent());
        sent.last()
            .is_some_and(|sent: &crate::Sent| sent.deck == 43)
    });
    // The one before may have been noted late.
    sent.retain(|sent| sent.deck > 41);
    assert_eq!(
        sent.iter().map(|sent| sent.deck).collect::<Vec<_>>(),
        [42, 43]
    );
    for (sent, image) in sent.iter().zip(&images) {
        assert_eq!(sent.place, Place::RIGHT);
        assert_eq!(Some(sent.link), image.number());
        assert!(before <= sent.began && sent.began <= sent.ended);
        assert!(image.came().is_some());
    }
}
