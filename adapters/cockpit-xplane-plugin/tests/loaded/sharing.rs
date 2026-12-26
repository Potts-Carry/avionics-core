// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Textures of the deck. OpenGL is a stand-in, so this shows what it is asked and in which order,
//! not that a picture arrives.

use std::ffi::{c_int, c_void};
use std::os::windows::io::AsRawHandle;

use cockpit_link::{Device, Offer, Texture};
use cockpit_screen::{STALE, Turn};

use super::*;

/// The graphics processor of the stand-in.
const DEVICE: Device = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
/// The bytes of a picture of the left display.
const BYTES: u64 = 512 * 384 * 4;

/// One of the right size that is not there.
const NONE: Texture = Texture {
    bytes: BYTES,
    memory: 0,
    semaphore: 0,
};

fn offer(textures: [Texture; 3]) -> Offer {
    let mut list = List::new();
    for texture in textures {
        list.push(texture).unwrap();
    }
    Offer {
        process: std::process::id(),
        textures: list,
    }
}

/// Draws frames in which the left display keeps what it has, until `done`.
fn frames(
    xplane: &XPlane,
    deck: &mut Deck,
    what: &str,
    mut done: impl FnMut(&Deck, [bool; 2]) -> bool,
) {
    until(what, || {
        deck.steps += 1;
        deck.server.stay(Place::LEFT, deck.steps, false);
        done(deck, xplane.frame())
    });
}

fn turn(deck: &Deck) -> Turn {
    deck.server.turn(Place::LEFT, Some(DEVICE))
}

/// The picture `number` is finished in this texture.
fn lend(deck: &mut Deck, texture: u8, number: u64) {
    assert_eq!(turn(deck), Turn::Into(texture));
    deck.steps += 1;
    let steps = deck.steps;
    deck.server.show_lent(Place::LEFT, texture, number, steps);
}

/// Begins a link, and waits until the plugin can open textures.
fn begin(xplane: &XPlane, deck: &mut Deck) -> u32 {
    xplane.disable();
    nobody_there(deck);
    xplane.enable();
    let mut asked = None;
    frames(xplane, deck, "the wish for textures", |deck, _| {
        if let Turn::Offer { link, size } = deck.server.turn(Place::LEFT, Some(DEVICE)) {
            assert_eq!(size, LEFT);
            asked = Some(link);
        }
        asked.is_some()
    });
    asked.unwrap()
}

/// Shows a picture through main memory on the left display alone.
fn through_memory(xplane: &XPlane, deck: &mut Deck, shade: u8) {
    until("the picture through main memory", || {
        deck.show(Some(shade), None);
        xplane.frame() == [true, false] && xplane.shade() == c_int::from(shade)
    });
}

/// Offers textures that cannot be opened, for this reason.
fn refused(xplane: &XPlane, deck: &mut Deck, textures: [Texture; 3], why: &str) {
    let link = begin(xplane, deck);
    let line = format!("the left display goes on through main memory: {why}");
    let before = xplane.log().matches(&line).count();
    deck.server.offer(Place::LEFT, link, Some(offer(textures)));
    frames(xplane, deck, "the refusal", |_, _| {
        xplane.log().matches(&line).count() == before + 1
    });
    through_memory(xplane, deck, 90);
    assert_eq!(turn(deck), Turn::Memory);
}

/// Offers textures, and waits until they are open.
fn opened(xplane: &XPlane, deck: &mut Deck, real: Texture) {
    let link = begin(xplane, deck);
    deck.server.offer(Place::LEFT, link, Some(offer([real; 3])));
    until("the open textures", || {
        xplane.frame();
        turn(deck) == Turn::Into(0)
    });
}

/// The deck shares its textures with the plugin, and goes away with them.
pub(crate) fn shared(xplane: &XPlane, mut deck: Deck) {
    let file = tempfile::tempfile().unwrap();
    let handle = file.as_raw_handle().addr() as u64;
    let real = Texture {
        memory: handle,
        semaphore: handle,
        ..NONE
    };
    xplane.shares(true, true);
    refused(xplane, &mut deck, [NONE; 3], "a handle cannot be fetched");
    // OpenGL does not even see one that is too small for the picture.
    xplane.events();
    let bytes = BYTES - 1;
    let small = [Texture { bytes, ..real }; 3];
    refused(xplane, &mut deck, small, "a memory is too small");
    assert!(!xplane.events().contains("memory"));

    opened(xplane, &mut deck, real);
    let events = xplane.events();
    let one = format!("memory {BYTES} true; semaphore true; storage 1 8058 512 384 0; ");
    assert!(events.contains(&one.repeat(3)), "{events}");
    let on_screen = follow(xplane, &mut deck);
    pause(xplane, &mut deck, on_screen);

    // The plugin goes with a texture on the screen, and nothing of it stays.
    xplane.events();
    xplane.disable();
    let events = xplane.events();
    assert!(
        events.ends_with(&"no semaphore; no memory; ".repeat(3)),
        "{events}"
    );
    assert_eq!(xplane.left(), (0, 0), "{}", xplane.log());
    xplane.enable();
    ends(xplane, deck, real);
}

/// The texture that is waited on in `events`, which are nothing else but `rest`.
fn waited(events: &str, rest: &str) -> c_int {
    let texture = events.strip_prefix("wait 0 1 ");
    let texture = texture.and_then(|events| events.strip_suffix(&format!(" 9591; {rest}")));
    let texture = texture.unwrap_or_else(|| panic!("{events}"));
    texture.parse().unwrap()
}

/// Pictures follow each other, while the graphics processor is slow and no texture comes back. Gives
/// the texture that is on the screen in the end.
fn follow(xplane: &XPlane, deck: &mut Deck) -> c_int {
    xplane.shares(true, false);
    let mut before = 0;
    for (texture, rest) in [(0, "draw; "), (1, "fence; draw; "), (2, "fence; draw; ")] {
        lend(deck, texture, 200 + u64::from(texture));
        let mut events = String::new();
        frames(xplane, deck, "the next picture", |_, drawn| {
            events = xplane.events();
            let is_new = events.contains("wait");
            // Until then it is the one before.
            assert!(!is_new || drawn == [true, false]);
            is_new
        });
        let bound = xplane.bound();
        assert_eq!(waited(&events, rest), bound);
        assert_ne!(bound, before);
        before = bound;
        until("word of the picture", || {
            known(deck, Place::LEFT).shown == Some(200 + u64::from(texture))
        });
    }
    for _ in 0..20 {
        deck.steps += 1;
        deck.server.stay(Place::LEFT, deck.steps, false);
        assert_eq!(xplane.frame(), [true, false]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(xplane.events(), "draw; ".repeat(20));
    assert_ne!(turn(deck), Turn::Into(0));
    xplane.shares(true, true);
    frames(xplane, deck, "the texture that comes back", |deck, _| {
        turn(deck) == Turn::Into(0)
    });
    assert!(xplane.events().contains("no fence; no fence; draw; "));
    before
}

/// X-Plane draws nothing for a while, with every texture in its hands.
fn pause(xplane: &XPlane, deck: &mut Deck, on_screen: c_int) {
    let long = STALE + Duration::from_millis(300);
    lend(deck, 0, 210);
    lend(deck, 1, 211);
    std::thread::sleep(long);
    xplane.events();
    // Both have to be waited on, and neither may be seen.
    assert_eq!(xplane.frame(), [false; 2], "an old picture is shown");
    let events = xplane.events();
    assert_eq!(events.matches("wait").count(), 2, "{events}");
    assert!(!events.contains("draw"), "{events}");
    until("a texture", || {
        xplane.frame();
        turn(deck) == Turn::Into(2)
    });
    lend(deck, 2, 212);
    until("the new picture", || {
        let shown = xplane.frame()[0];
        assert!(!shown || xplane.bound() == on_screen, "an old one is shown");
        shown
    });

    // The deck sees that nothing comes back, and goes on through main memory.
    frames(xplane, deck, "the others", |deck, _| {
        turn(deck) == Turn::Into(0)
    });
    lend(deck, 0, 213);
    // What the plugin has said before may still be on its way.
    until("the other", || turn(deck) == Turn::Into(1));
    lend(deck, 1, 214);
    let end = Instant::now() + long;
    while Instant::now() < end {
        if turn(deck) == Turn::Memory {
            deck.show(Some(91), None);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    xplane.events();
    assert_eq!(xplane.frame(), [true, false], "it begins without a picture");
    assert_eq!(xplane.shade(), 91);
    let events = xplane.events();
    let waits = events.split("wait 0 1 ").skip(1);
    let lent = waits.map(|rest| rest.split(' ').next().unwrap().parse::<c_int>().unwrap());
    let lent: Vec<_> = lent.chain([on_screen]).collect();
    assert_eq!(lent.len(), 3, "{events}");
    assert!(!lent.contains(&xplane.bound()), "an old picture is shown");
}

/// How far the two ends have come when the deck goes.
#[derive(Debug, Clone, Copy)]
enum Step {
    Offered,
    Refused,
    Taken,
    Drawn,
    Waiting,
}

/// The deck goes at each step. The next one shows its picture through main memory, and no handle is
/// left open.
fn ends(xplane: &XPlane, deck: Deck, real: Texture) {
    let port = deck.port();
    let mut deck = Some(deck);
    let mut end_at = |step: Step| {
        let mut old = deck.take().unwrap();
        match step {
            Step::Offered => {
                let link = begin(xplane, &mut old);
                old.server.offer(Place::LEFT, link, Some(offer([real; 3])));
                std::thread::sleep(Duration::from_millis(50));
            }
            // The first is open by the time that the last cannot be.
            Step::Refused => {
                let last = [real, real, NONE];
                refused(xplane, &mut old, last, "a handle cannot be fetched");
            }
            Step::Taken | Step::Drawn | Step::Waiting => opened(xplane, &mut old, real),
        }
        if matches!(step, Step::Drawn | Step::Waiting) {
            lend(&mut old, 0, 220);
            frames(xplane, &mut old, "the shared picture", |_, drawn| drawn[0]);
        }
        if matches!(step, Step::Waiting) {
            lend(&mut old, 1, 221);
            std::thread::sleep(Duration::from_millis(50));
        }
        drop(old);
        until("the end", || xplane.frame() == [false; 2]);
        through_memory(xplane, deck.insert(Deck::at(port)), 92);
    };
    let mut all = || {
        for step in [
            Step::Offered,
            Step::Refused,
            Step::Taken,
            Step::Drawn,
            Step::Waiting,
        ] {
            end_at(step);
        }
    };
    all();
    let before = open_handles();
    all();
    all();
    // Threads and sockets that just ended may still count. Ours would be far more.
    until("the end of the handles", || open_handles() < before + 6);
    xplane.disable();
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn GetProcessHandleCount(process: *mut c_void, count: *mut u32) -> c_int;
}

/// How many handles this process has, in which the plugin and the deck both are.
fn open_handles() -> u32 {
    let mut count = 0;
    assert_ne!(
        unsafe { GetProcessHandleCount(GetCurrentProcess(), &raw mut count) },
        0
    );
    count
}
