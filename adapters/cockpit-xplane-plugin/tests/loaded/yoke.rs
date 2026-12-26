// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The yoke, to which the plugin only listens.

use cockpit_link::{YokeInput, YokeSide};
use cockpit_screen::YokeState;
use cockpit_xplane::YOKE_COMMANDS;

use super::*;

const FREE: YokeState = YokeState {
    disconnect: Some(false),
    trim_up: Some(false),
    trim_down: Some(false),
    go_around: Some(false),
};

fn stands(deck: &Deck) -> YokeState {
    deck.server.yoke(YokeSide::Unknown)
}

/// X-Plane goes on with every command, in each of its phases.
pub(crate) fn stays_with_x_plane(xplane: &XPlane) {
    for (name, _) in YOKE_COMMANDS {
        for phase in 0..3 {
            assert!(xplane.any_command(name, phase), "{name} is taken");
        }
    }
    xplane.frame();
}

/// What was pressed and let go since this was last asked, `count` of them.
fn changes(xplane: &XPlane, deck: &Deck, count: usize) -> Vec<(YokeInput, bool)> {
    let mut changes = Vec::new();
    until("what the hand does", || {
        xplane.frame();
        for heard in deck.server.heard() {
            if let Heard::Yoke(heard) = heard {
                changes.push((heard.input, heard.pressed));
            }
        }
        changes.len() >= count
    });
    changes
}

pub(crate) fn heard(xplane: &XPlane, deck: &Deck) {
    until("the inputs", || stands(deck) == FREE);
    // The deck hears of each command, and X-Plane keeps it.
    for (name, input) in YOKE_COMMANDS {
        for phase in 0..3 {
            assert!(xplane.any_command(name, phase), "{name} is taken");
        }
        let press = [(input, true), (input, false)];
        assert_eq!(changes(xplane, deck, 2), press, "{name}");
    }
    let (name, input) = YOKE_COMMANDS[0];
    let held = YokeState {
        disconnect: Some(true),
        ..FREE
    };
    // Held for longer than a hold lasts of which nothing is said.
    xplane.any_command(name, 0);
    assert_eq!(changes(xplane, deck, 1), [(input, true)]);
    let end = Instant::now() + Duration::from_millis(1_500);
    while Instant::now() < end {
        xplane.frame();
        assert_eq!(stands(deck), held);
        std::thread::sleep(Duration::from_millis(5));
    }
    // A new flight lets go, and the end that X-Plane still tells means nothing.
    xplane.new_flight();
    assert_eq!(changes(xplane, deck, 1), [(input, false)]);
    xplane.any_command(name, 2);
    // X-Plane hangs, though the link is there.
    xplane.any_command(name, 0);
    until("the press", || stands(deck) == held);
    until("the end of the hold", || stands(deck) == FREE);
    let both = [(input, true), (input, false)];
    assert_eq!(changes(xplane, deck, 2), both);
    // It goes on, and the hold does not come back.
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end {
        xplane.frame();
        assert_eq!(stands(deck), FREE);
        std::thread::sleep(Duration::from_millis(5));
    }
    xplane.any_command(name, 2);
    let log = xplane.log();
    let count = YOKE_COMMANDS.len();
    let line = format!("listens to {count} of {count} commands of the yoke");
    assert!(log.contains(&line), "{log}");
    assert_eq!(log.matches("A deck: a flight begins").count(), 1, "{log}");
    assert!(log.contains("the deck is there for the yoke"), "{log}");
}

/// A deck that has no yoke shows its displays all the same, and the log says so once.
pub(crate) fn refused(xplane: &XPlane, port: u16) {
    let mut deck = Deck::of(port, false);
    both(xplane, &mut deck);
    let line = "the deck has no yoke";
    until("word of that", || {
        xplane.frame();
        xplane.log().contains(line)
    });
    // It calls again in this time.
    let end = Instant::now() + Duration::from_millis(3_500);
    while Instant::now() < end {
        deck.show(Some(90), Some(120));
        assert_eq!(xplane.frame(), [true; 2]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(xplane.log().matches(line).count(), 1, "{}", xplane.log());
    drop(deck);
    until("the dark", || xplane.frame() == [false; 2]);
}

/// The hand holds a button before there is a deck.
pub(crate) fn begins_held(xplane: &XPlane) {
    assert!(xplane.any_command(YOKE_COMMANDS[0].0, 0));
    xplane.frame();
}

/// The new deck knows of all inputs, and that button is not held for it until it is pressed again.
pub(crate) fn is_free(deck: &Deck) {
    until("the inputs of the new link", || stands(deck) == FREE);
    let heard = deck.server.heard();
    assert!(!heard.iter().any(|heard| matches!(heard, Heard::Yoke(_))));
}
