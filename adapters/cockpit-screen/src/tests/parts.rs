// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Pictures that are sent in parts, by the server and by a deck of the test.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use cockpit_link::{End, FromCockpit, FromDeck, LONGEST_BODY, Offer, Picture, Texture, Versions};

use super::*;
use crate::{Turn, message};

fn n(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Lets a screen in, and answers its greeting.
fn let_in(listener: &TcpListener) -> TcpStream {
    let_in_as(listener, &greeting(Place::LEFT, 7))
}

fn let_in_as(listener: &TcpListener, theirs: &CockpitGreeting) -> TcpStream {
    let (mut stream, _) = listener.accept().unwrap();
    let opening = message::opening(&mut stream).unwrap();
    let mut body = vec![0; opening.length()];
    stream.read_exact(&mut body).unwrap();
    assert_eq!(CockpitGreeting::read(&body).as_ref(), Ok(theirs));
    let ours = deck(&[theirs.place]).packet(Versions::OURS);
    stream.write_all(ours.as_bytes()).unwrap();
    // A screen that says nothing fails its test, and does not hold it.
    let patience = Duration::from_secs(20);
    stream.set_read_timeout(Some(patience)).unwrap();
    stream
}

/// Calls `server` as a screen does, and reads its greeting.
fn call(server: &Server) -> (TcpStream, DeckGreeting) {
    let mut stream = TcpStream::connect(server.address()).unwrap();
    let ours = greeting(Place::LEFT, 7).packet(Versions::OURS);
    stream.write_all(ours.as_bytes()).unwrap();
    let opening = message::opening(&mut stream).unwrap();
    let mut body = vec![0; opening.length()];
    stream.read_exact(&mut body).unwrap();
    heard_until(server, |heard| matches!(heard, Heard::Arrived(_)));
    (stream, DeckGreeting::read(&body).unwrap())
}

/// What the deck says next.
fn said(mut stream: &TcpStream) -> Option<FromDeck> {
    let mut body = [0; LONGEST_BODY];
    let (head, fields) = message::next(&mut stream, End::Deck, &mut body).unwrap();
    FromDeck::read(&head, fields).unwrap()
}

fn send(mut stream: &TcpStream, picture: Picture, shade: u8) {
    let head = FromDeck::Picture(picture).packet();
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(&vec![shade; picture.bytes()]).unwrap();
}

/// Waits until the screen says `what`.
fn hears(mut stream: &TcpStream, what: FromCockpit) {
    let mut body = [0; LONGEST_BODY];
    wait("a word of the screen", || {
        let (head, fields) = message::next(&mut stream, End::Cockpit, &mut body).unwrap();
        FromCockpit::read(&head, fields).unwrap() == Some(what)
    });
}

/// Offers a texture, and waits until the screen has not opened it.
fn offer_a_texture(mut stream: &TcpStream) {
    let texture = Texture {
        bytes: 1,
        memory: 2,
        semaphore: 3,
    };
    let offer = FromDeck::Offer(Offer {
        process: 1,
        textures: list(&[texture]),
    });
    stream.write_all(offer.packet().as_bytes()).unwrap();
    hears(stream, FromCockpit::Opened(false));
}

#[test]
fn a_changed_part_is_shown_and_a_whole_picture_wanted_where_it_does_not_fit() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let screen = Screen::open(address, greeting(Place::LEFT, 7)).unwrap();
    let stream = let_in(&listener);
    send(&stream, Picture::whole(n(1), SIZE).unwrap(), 1);
    screen.give_back(next_picture(&screen, || {}));
    hears(&stream, FromCockpit::Shown(n(1)));
    let place = ([0, 1], [4, 1]);
    let change = |number, builds_on| {
        Picture::part_of((n(number), Some(n(builds_on))), SIZE, place, 0).unwrap()
    };
    send(&stream, change(2, 1), 5);
    let image = next_picture(&screen, || {});
    assert_eq!(image.rgba(), [[1; 16], [5; 16]].concat());
    // This one builds on a picture that never came.
    send(&stream, change(4, 3), 6);
    hears(&stream, FromCockpit::WantsWhole);
    assert_eq!(screen.look(), Glass::Same);
    // It has no graphics processor to open a texture with.
    offer_a_texture(&stream);
}

#[test]
fn a_picture_that_is_wanted_once_more_is_sent_again() {
    let mut server = server();
    let (mut stream, deck) = call(&server);
    // The deck plays its sounds itself, whatever it was made with.
    assert_eq!(deck.player, Player::Elsewhere);
    server.show(Place::LEFT, shows(1, &[3; BYTES], 1));
    let mut picture = |number| {
        let whole = Picture::whole(n(number), SIZE).unwrap();
        assert_eq!(said(&stream), Some(FromDeck::Picture(whole)));
        let mut rgba = [0; BYTES];
        stream.read_exact(&mut rgba).unwrap();
        assert_eq!(rgba, [3; BYTES]);
        let wants = FromCockpit::WantsWhole.packet();
        stream.write_all(wants.as_bytes()).unwrap();
    };
    picture(1);
    picture(2);
}

#[test]
fn only_what_has_changed_is_sent_unless_the_cockpit_lacks_the_rest() {
    let mut server = server();
    let (mut stream, _) = call(&server);
    let mut comes = |picture: Option<Picture>, pixels: &[u8]| {
        assert_eq!(said(&stream), picture.map(FromDeck::Picture));
        let mut rgba = vec![0; pixels.len()];
        stream.read_exact(&mut rgba).unwrap();
        assert_eq!(rgba, pixels);
    };
    let mut rgba = [3; BYTES];
    server.show(Place::LEFT, shows(1, &rgba, 1));
    comes(Picture::whole(n(1), SIZE), &rgba);
    // The second pixel of the lower row.
    rgba[20..24].fill(8);
    server.show(Place::LEFT, shows(2, &rgba, 2));
    let place = ([1, 1], [1, 1]);
    comes(
        Picture::part_of((n(2), Some(n(1))), SIZE, place, 0),
        &[8; 4],
    );
    // After the dark nothing is there to build on.
    server.show(Place::LEFT, None);
    comes_dark(&stream);
    server.show(Place::LEFT, shows(3, &rgba, 3));
    let mut whole = vec![0; BYTES];
    let picture = Picture::whole(n(3), SIZE).unwrap();
    assert_eq!(said(&stream), Some(FromDeck::Picture(picture)));
    stream.read_exact(&mut whole).unwrap();
    assert_eq!(whole, rgba);
}

fn comes_dark(stream: &TcpStream) {
    assert_eq!(said(stream), Some(FromDeck::Dark));
}

#[test]
fn a_picture_put_together_from_changes_is_the_one_that_was_shown() {
    const LARGE: [u16; 2] = [320, 200];
    let mut server = server();
    let ours = CockpitGreeting {
        size: Some(LARGE),
        ..greeting(Place::LEFT, 7)
    };
    let screen = Screen::open(server.address(), ours).unwrap();
    let mut rgba = vec![0_u8; 320 * 200 * 4];
    let mut random = 1_u32;
    let mut next = |below: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as usize % below
    };
    for number in 1..60 {
        // Up to four rectangles, and sometimes none.
        for _ in 0..next(5) {
            let (left, top) = (next(320), next(200));
            let (width, height) = (next(320 - left) + 1, next(1 + (199 - top) / 4) + 1);
            let shade = next(256) as u8;
            for row in rgba
                .as_chunks_mut::<{ 320 * 4 }>()
                .0
                .iter_mut()
                .skip(top)
                .take(height)
            {
                row[left * 4..(left + width) * 4].fill(shade);
            }
        }
        let image = next_picture(&screen, || {
            server.show(Place::LEFT, shows(number, &rgba, number));
        });
        assert!(image.rgba() == rgba, "picture {number} is another");
        screen.give_back(image);
    }
}

#[test]
fn a_display_that_is_dark_is_said_to_be_and_shows_no_picture() {
    let mut server = server();
    let (mut stream, _) = call(&server);
    server.show(Place::LEFT, shows(5, &[3; BYTES], 1));
    let whole = Picture::whole(n(1), SIZE).unwrap();
    assert_eq!(said(&stream), Some(FromDeck::Picture(whole)));
    stream.read_exact(&mut [0; BYTES]).unwrap();
    let shown = FromCockpit::Shown(n(1)).packet();
    stream.write_all(shown.as_bytes()).unwrap();
    let on_screen = |server: &Server| server.cockpit(Place::LEFT).unwrap().shown;
    wait("the picture", || on_screen(&server) == Some(5));
    server.show(Place::LEFT, None);
    assert_eq!(said(&stream), Some(FromDeck::Dark));
    assert_eq!(on_screen(&server), None);
}

#[test]
fn a_screen_goes_dark_at_once_when_the_deck_says_so_or_is_gone() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let screen = Screen::open(address, greeting(Place::LEFT, 7)).unwrap();
    let stream = let_in(&listener);
    let whole = |number| Picture::whole(n(number), SIZE).unwrap();
    send(&stream, whole(1), 1);
    next_picture(&screen, || {});
    // The screen says by itself that it is there.
    hears(&stream, FromCockpit::Here);
    send(&stream, whole(2), 2);
    next_picture(&screen, || {});
    let dark = FromDeck::Dark.packet();
    (&stream).write_all(dark.as_bytes()).unwrap();
    // It has read that once it answers what comes after.
    offer_a_texture(&stream);
    assert_eq!(screen.look(), Glass::Dark);
    send(&stream, whole(3), 3);
    next_picture(&screen, || {});
    drop(stream);
    wait("word that the deck is gone", || {
        screen.take_news().is_some()
    });
    assert_eq!(screen.look(), Glass::Dark);
}

#[test]
fn a_picture_in_a_texture_that_cannot_be_used_ends_the_link() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let screen = Screen::open(address, greeting(Place::LEFT, 7)).unwrap();
    screen.tell(FromCockpit::Device([7; 16]));
    let texture = Texture {
        bytes: 32,
        memory: 2,
        semaphore: 3,
    };
    let offer = FromDeck::Offer(Offer {
        process: 1,
        textures: list(&[texture]),
    });
    let ready = |texture, number| FromDeck::Ready {
        texture,
        number: n(number),
    };
    // One that was not offered, and one that is not free yet.
    for messages in [[ready(1, 1), ready(0, 2)], [ready(0, 1), ready(0, 2)]] {
        let mut stream = let_in(&listener);
        hears(&stream, FromCockpit::Device([7; 16]));
        stream.write_all(offer.packet().as_bytes()).unwrap();
        for message in &messages {
            // The link may have ended by the second.
            stream.write_all(message.packet().as_bytes()).ok();
        }
        wait("the fault", || {
            matches!(screen.take_news(), Some(crate::CockpitError::Fault(_)))
        });
        assert_eq!(screen.look(), Glass::Dark);
    }
}

#[test]
fn a_place_without_a_screen_opens_no_textures() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let ours = CockpitGreeting {
        size: None,
        ..greeting(Place::AUDIO, 7)
    };
    let screen = Screen::open(address, ours.clone()).unwrap();
    screen.tell(FromCockpit::Device([7; 16]));
    let stream = let_in_as(&listener, &ours);
    hears(&stream, FromCockpit::Device([7; 16]));
    offer_a_texture(&stream);
    assert_eq!(screen.came(), crate::Came::default());
}

#[test]
fn a_texture_out_of_its_turn_changes_nothing() {
    let mut server = server();
    let (mut stream, _) = call(&server);
    let patience = Duration::from_secs(20);
    stream.set_read_timeout(Some(patience)).unwrap();
    let device = [7; 16];
    let mut tell = |message: FromCockpit| {
        stream.write_all(message.packet().as_bytes()).unwrap();
    };
    tell(FromCockpit::Device(device));
    let mut asked = None;
    wait("the wish for textures", || {
        if let Turn::Offer { link, .. } = server.turn(Place::LEFT, Some(device)) {
            asked = Some(link);
        }
        asked.is_some()
    });
    let texture = Texture {
        bytes: 32,
        memory: 2,
        semaphore: 3,
    };
    let offer = Offer {
        process: 1,
        textures: list(&[texture; 2]),
    };
    server.offer(Place::LEFT, asked.unwrap(), Some(offer));
    tell(FromCockpit::Opened(true));
    wait("the texture", || {
        server.turn(Place::LEFT, Some(device)) == Turn::Into(0)
    });
    server.show_lent(Place::LEFT, 0, 5, 1);
    server.show_lent(Place::LEFT, 1, 6, 50);
    std::thread::sleep(crate::STALE / 2);
    server.stay(Place::LEFT, 50, false);
    assert!(matches!(said(&stream), Some(FromDeck::Offer(_))));
    let ready = FromDeck::Ready {
        texture: 0,
        number: n(1),
    };
    assert_eq!(said(&stream), Some(ready));
    assert_eq!(said(&stream), Some(FromDeck::Same(n(1))));
}
