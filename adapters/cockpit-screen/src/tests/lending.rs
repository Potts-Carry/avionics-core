// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Textures are agreed on and passed to and fro. The numbers stand for no real ones.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use cockpit_link::{Device, FromCockpit, Offer, Power, Texture};

use super::*;
use crate::{Came, Ready, STALE, Turn};

const DEVICE: Device = [7; 16];
const LEFT: Place = Place::LEFT;

fn offer() -> Offer {
    let texture = |number| Texture {
        bytes: 32,
        memory: number,
        semaphore: number + 100,
    };
    Offer {
        process: 4_711,
        textures: list(&[1, 2, 3].map(texture)),
    }
}

/// Waits until the server asks for textures, and says in which link.
fn asked(server: &Server) -> u32 {
    let mut asked = None;
    wait("the wish for textures", || {
        if let Turn::Offer { link, size } = server.turn(LEFT, Some(DEVICE)) {
            assert_eq!(size, SIZE);
            asked = Some(link);
        }
        asked.is_some()
    });
    asked.unwrap()
}

/// Waits for textures, and says in which link of the screen they came.
fn offered(screen: &Screen) -> u32 {
    let mut found = None;
    wait("the offer", || {
        found = found.take().or(screen.came().offer);
        found.is_some()
    });
    let offered = found.unwrap();
    assert_eq!(offered.offer, offer());
    offered.link
}

/// Both ends with the textures open, and the link of the screen.
fn lending() -> (Server, Screen, u32) {
    let server = server();
    let screen = screen(&server, LEFT, 7);
    screen.tell(FromCockpit::Device(DEVICE));
    server.offer(LEFT, asked(&server), Some(offer()));
    assert_eq!(server.turn(LEFT, Some(DEVICE)), Turn::Memory, "no answer");
    let link = offered(&screen);
    screen.answer(link, true);
    (server, screen, link)
}

/// Waits until it is the turn of `texture`, and shows the picture `number` in it.
fn lend(server: &mut Server, texture: u8, number: u64) {
    wait("the texture", || {
        server.turn(LEFT, Some(DEVICE)) == Turn::Into(texture)
    });
    server.show_lent(LEFT, texture, number, number);
}

/// All pictures in textures until there are `count`: the textures, and the number of the last.
fn ready(screen: &Screen, count: usize) -> (Vec<u8>, NonZeroU64) {
    let mut all: Vec<Ready> = Vec::new();
    wait("the pictures", || {
        all.extend(screen.came().ready);
        all.len() >= count
    });
    let last = all.last().unwrap().number;
    assert!(all.is_sorted_by(|one, next| one.number < next.number));
    (all.iter().map(|ready| ready.texture).collect(), last)
}

#[test]
fn every_finished_picture_arrives_and_the_textures_come_back() {
    let (mut server, screen, link) = lending();
    assert_eq!(screen.look(), Glass::Dark);
    assert_eq!(server.sent(), []);
    // The cockpit has to wait on each, so none may be left out for a newer one.
    for texture in 0..3 {
        lend(&mut server, texture, 11 + u64::from(texture));
    }
    let (textures, last) = ready(&screen, 3);
    assert_eq!(textures, [0, 1, 2]);
    wait("the vouching", || screen.look() == Glass::Same);
    screen.tell(FromCockpit::Shown(last));
    wait("word of the picture", || {
        server.cockpit(LEFT).unwrap().shown == Some(13)
    });
    // The one that is shown stays, and the deck has the others in the order they came back.
    assert_ne!(server.turn(LEFT, Some(DEVICE)), Turn::Into(2));
    screen.free(link, 1);
    screen.free(link, 0);
    lend(&mut server, 1, 14);
    lend(&mut server, 0, 15);
    assert_eq!(ready(&screen, 2).0, [1, 0]);
    let mut sent = Vec::new();
    wait("word that all were sent", || {
        sent.extend(server.sent().iter().map(|sent| sent.deck));
        sent.len() >= 5
    });
    assert_eq!(sent, [11, 12, 13, 14, 15]);
    // One that the cockpit has is not the deck's to draw into.
    server.show_lent(LEFT, 2, 16, 16);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(screen.came(), Came::default());
    server.show(LEFT, None);
    wait("the dark", || screen.look() == Glass::Dark);
}

#[test]
fn a_picture_in_a_texture_grows_old_like_any_other() {
    let (mut server, screen, _) = lending();
    lend(&mut server, 0, 1);
    ready(&screen, 1);
    wait("the picture", || screen.look() == Glass::Same);
    // It stays for as long as the unit is stepped, or the simulator is paused.
    for steps in 2..=22 {
        std::thread::sleep(STALE / 10);
        server.stay(LEFT, steps, false);
        assert_eq!(screen.look(), Glass::Same);
    }
    for _ in 0..20 {
        std::thread::sleep(STALE / 10);
        server.stay(LEFT, 22, true);
        assert_eq!(screen.look(), Glass::Same);
    }
    for _ in 0..12 {
        std::thread::sleep(STALE / 10);
        server.stay(LEFT, 22, false);
    }
    assert_eq!(screen.look(), Glass::Dark);
}

#[test]
fn pictures_through_main_memory_and_in_textures_follow_each_other() {
    let (mut server, screen, _) = lending();
    server.show(LEFT, shows(1, &[1; BYTES], 1));
    // The simulator has not looked before a newer one is in a texture.
    wait("the picture", || screen.is_live());
    lend(&mut server, 0, 2);
    assert_eq!(ready(&screen, 1).0, [0]);
    wait("the newer one", || screen.look() == Glass::Same);
    let image = next_picture(&screen, || server.show(LEFT, shows(3, &[3; BYTES], 3)));
    assert_eq!(image.rgba(), [3; BYTES]);
    assert_eq!(screen.came(), Came::default());
    // Now that one is vouched for.
    for steps in 4..=24 {
        std::thread::sleep(STALE / 10);
        server.show(LEFT, shows(3, &[3; BYTES], steps));
        assert_eq!(screen.look(), Glass::Same);
    }
}

#[test]
fn textures_that_are_not_opened_are_not_drawn_into() {
    let mut server = server();
    let screen = screen(&server, LEFT, 7);
    // It cannot open any, and is not asked to.
    wait("the link", || screen.is_linked());
    assert_eq!(server.turn(LEFT, Some(DEVICE)), Turn::Memory);
    assert_eq!(server.turn(Place::RIGHT, Some(DEVICE)), Turn::Memory);
    screen.tell(FromCockpit::Device(DEVICE));
    let link = asked(&server);
    assert_eq!(server.turn(LEFT, None), Turn::Memory);
    assert_eq!(server.turn(LEFT, Some([8; 16])), Turn::Memory);
    // What was made for another link is offered to nobody.
    server.offer(LEFT, link + 1, Some(offer()));
    assert_eq!(asked(&server), link);
    server.offer(LEFT, link, Some(offer()));
    let theirs = offered(&screen);
    screen.answer(theirs, false);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(server.turn(LEFT, Some(DEVICE)), Turn::Memory);
    server.show_lent(LEFT, 0, 1, 1);
    let image = next_picture(&screen, || server.show(LEFT, shows(2, &[2; BYTES], 2)));
    assert_eq!(image.rgba(), [2; BYTES]);
    assert_eq!(screen.came(), Came::default());
}

#[test]
fn a_deck_that_cannot_draw_into_them_goes_back_to_main_memory() {
    let (mut server, screen, _) = lending();
    lend(&mut server, 0, 1);
    ready(&screen, 1);
    server.give_up(LEFT);
    assert_eq!(server.turn(LEFT, Some(DEVICE)), Turn::Memory);
    let image = next_picture(&screen, || server.show(LEFT, shows(2, &[2; BYTES], 2)));
    assert_eq!(image.rgba(), [2; BYTES]);
}

#[test]
fn the_bell_rings_for_a_texture_only_if_a_picture_waits_for_it() {
    let rung = Arc::new(AtomicU32::new(0));
    let ring = Arc::clone(&rung);
    let bell = move || {
        ring.fetch_add(1, Ordering::Relaxed);
    };
    // It rings a moment after there is something to see, so each is waited for.
    let rings = |count: u32| wait("the bell", || rung.load(Ordering::Relaxed) == count);
    let address = "127.0.0.1:0".parse().unwrap();
    let mut server = Server::listen(address, deck(&[LEFT]), bell).unwrap();
    let screen = screen(&server, LEFT, 7);
    rings(1);
    screen.tell(FromCockpit::Device(DEVICE));
    rings(2);
    server.offer(LEFT, asked(&server), Some(offer()));
    let link = offered(&screen);
    screen.answer(link, true);
    rings(3);
    lend(&mut server, 0, 1);
    // Only one that has arrived can be given back.
    ready(&screen, 1);
    screen.free(link, 0);
    // The word after it rings, so by then the texture is back, and without a bell.
    screen.tell(FromCockpit::Power(Power::Share(1.0)));
    rings(4);
    lend(&mut server, 1, 2);
    lend(&mut server, 2, 3);
    lend(&mut server, 0, 4);
    ready(&screen, 3);
    assert_eq!(server.turn(LEFT, Some(DEVICE)), Turn::Wait);
    assert_eq!(rung.load(Ordering::Relaxed), 4);
    screen.free(link, 1);
    rings(5);
    lend(&mut server, 1, 5);
}

#[test]
fn a_picture_of_the_link_before_is_not_left_on_the_screen_but_sent() {
    let mut server = server();
    let before = screen(&server, LEFT, 7);
    next_picture(&before, || server.show(LEFT, shows(1, &[1; BYTES], 1)));
    drop(before);
    heard_until(&server, |heard| matches!(heard, Heard::Left(_)));
    let screen = screen(&server, LEFT, 7);
    heard_until(&server, |heard| matches!(heard, Heard::Arrived(_)));
    std::thread::sleep(STALE / 2);
    server.stay(LEFT, 2, false);
    let image = next_picture(&screen, || server.show(LEFT, shows(1, &[1; BYTES], 3)));
    assert_eq!(image.rgba(), [1; BYTES]);
    // It came in this link, and not in one after it.
    assert!(!server.heard().contains(&Heard::Left(LEFT)));
}

#[test]
fn a_new_link_begins_anew() {
    let (mut server, screen, link) = lending();
    let address = server.address();
    lend(&mut server, 0, 1);
    drop(server);
    let mut came = Came::default();
    wait("the end", || {
        came = screen.came();
        came.ended
    });
    // Nobody has to wait on a picture whose texture is gone.
    assert_eq!((came.offer, came.ready), (None, Vec::new()));
    let mut server = None;
    wait("the port", || {
        server = Server::listen(address, deck(&[LEFT]), || {}).ok();
        server.is_some()
    });
    let server = server.unwrap();
    // The graphics processor is told again.
    let ours = asked(&server);
    // What is said of the textures before means nothing to the new link.
    screen.answer(link, true);
    server.offer(LEFT, ours, Some(offer()));
    let newer = offered(&screen);
    assert_ne!(newer, link);
    screen.answer(link, true);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(server.turn(LEFT, Some(DEVICE)), Turn::Memory);
    screen.answer(newer, true);
    wait("the texture", || {
        server.turn(LEFT, Some(DEVICE)) == Turn::Into(0)
    });
}
