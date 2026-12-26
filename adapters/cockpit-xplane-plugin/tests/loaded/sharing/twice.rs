// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A deck of the test's own, which speaks to the plugin without a server.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use cockpit_link::{CockpitGreeting, FromDeck, OPENING, Opening, Versions};

use super::*;

/// The place that calls at the other end of `link`.
fn calling(link: &mut TcpStream) -> Place {
    let mut opening = [0; OPENING];
    link.read_exact(&mut opening).unwrap();
    let mut body = vec![0; Opening::read(opening).unwrap().length()];
    link.read_exact(&mut body).unwrap();
    CockpitGreeting::read(&body).unwrap().place
}

/// A deck that says of the texture on the screen that it has a new picture. To wait a second time on
/// a semaphore that was signalled once could hold the graphics processor for good.
pub(super) fn told(xplane: &XPlane, port: u16, real: Texture) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
    xplane.enable();
    // Both displays call, and are told the same. The yoke calls too, and has no answer.
    let mut links = Vec::new();
    let mut yoke = None;
    for _ in 0..3 {
        let (mut link, _) = listener.accept().unwrap();
        if calling(&mut link) == Place::YOKE {
            yoke = Some(link);
        } else {
            links.push(link);
        }
    }
    assert!(yoke.is_some() && links.len() == 2);
    let mut say = |packet: &[u8]| {
        for link in &mut links {
            link.write_all(packet).unwrap();
        }
    };
    let mut places = List::new();
    for bezel in Bezel::ALL {
        places.push(bezel.place()).unwrap();
    }
    let greeting = DeckGreeting {
        player: Player::Elsewhere,
        deck: Name::new("a deck").unwrap(),
        places,
    };
    say(greeting.packet(Versions::OURS).as_bytes());
    // It says that it can open textures in its first frame, and is offered none before.
    xplane.frame();
    let textures = [Texture {
        bytes: 1_024 * 768 * 4,
        ..real
    }; 3];
    xplane.events();
    say(FromDeck::Offer(offer(textures)).packet().as_bytes());
    let mut events = String::new();
    let mut seen = |what: &str, count: usize| {
        until(what, || {
            xplane.frame();
            events.push_str(&xplane.events());
            events.matches(what).count() == count
        });
    };
    seen("storage", 6);
    let ready = |number| FromDeck::Ready {
        texture: 0,
        number: NonZeroU64::new(number).unwrap(),
    };
    say(ready(1).packet().as_bytes());
    seen("wait", 2);
    say(ready(2).packet().as_bytes());
    for _ in 0..40 {
        xplane.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!xplane.events().contains("wait"), "it waits twice");
    assert_eq!(xplane.frame(), [false; 2], "the old one passes for the new");
    xplane.disable();
}
