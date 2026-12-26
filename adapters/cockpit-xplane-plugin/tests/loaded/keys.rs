// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The keys and knobs around the displays.

use cockpit_xplane::{Commands, YOKE_COMMANDS};

use super::*;

pub(crate) fn taken(xplane: &XPlane, deck: &mut Deck) {
    let bezels = [(Bezel::Left, Place::LEFT), (Bezel::Right, Place::RIGHT)];
    for (bezel, place) in bezels {
        for phase in 0..3 {
            assert!(!xplane.command(bezel, "menu", phase));
        }
        assert!(!xplane.command(bezel, "hdg_down", 0));
        assert!(!xplane.command(bezel, "hdg_down", 2));
        let expected = [
            hand(place, Key::Menu, Movement::Press),
            hand(place, Key::Menu, Movement::Release),
            hand(place, Key::Heading, Movement::Turn(-1)),
        ];
        assert_eq!(deck.said(3), expected.map(|said| (place, said)));
        // The deck leaves this one to X-Plane.
        assert!(xplane.command(bezel, "fpl", 0) && xplane.command(bezel, "fpl", 2));
    }
    // The red key is on neither display. The deck hears of it over the link of the first.
    let commands = Commands::chosen(Some(&["backup"]), &[]).unwrap();
    let [backup] = commands.all() else {
        panic!("one key is named so");
    };
    assert!(!xplane.any_command(&backup.name, 0));
    assert!(!xplane.any_command(&backup.name, 2));
    let red = |movement| (Place::LEFT, hand(Place::AUDIO, Key::Backup, movement));
    assert_eq!(deck.said(2), [red(Movement::Press), red(Movement::Release)]);
}

/// The log tells when a key was pressed and when the picture after it was drawn, in the order in which
/// that has happened.
pub(crate) fn instants(xplane: &XPlane, deck: &mut Deck) {
    xplane.disable();
    nobody_there(deck);
    xplane.set("instants = yes");
    xplane.enable();
    both(xplane, deck);
    let told = || {
        let log = xplane.log();
        let lines = log
            .lines()
            .filter_map(|line| line.split_once("A deck: instant "));
        let told = lines.filter_map(|(_, told)| told.split_once(' '));
        told.map(|(at, what)| (at.parse::<f64>().unwrap(), what.to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(told(), [], "no key was pressed yet");
    assert!(!xplane.command(Bezel::Left, "menu", 0));
    assert!(!xplane.command(Bezel::Left, "menu", 1));
    assert!(!xplane.command(Bezel::Left, "menu", 2));
    let (yoke, _) = YOKE_COMMANDS[0];
    assert!(xplane.any_command(yoke, 0) && xplane.any_command(yoke, 2));
    let hand = told();
    let frame = |does: &str| {
        let what = format!("yoke {yoke} {does} in frame ");
        let mut found = hand.iter().filter_map(|(_, told)| told.strip_prefix(&what));
        found.next().unwrap().parse::<u32>().unwrap()
    };
    assert_eq!(frame("begins"), frame("ends"));
    until("the picture after the key", || {
        deck.show(Some(95), Some(125));
        // It comes in this time, so before the frame that draws it.
        std::thread::sleep(Duration::from_millis(20));
        xplane.frame();
        told()
            .iter()
            .any(|(_, what)| what.ends_with("drawn on the left display"))
    });
    // Drawn again it is the same one.
    for _ in 0..3 {
        xplane.frame();
    }
    let told = told();
    let at = |what: &str| {
        let mut found = told.iter().filter(|(_, told)| told.contains(what));
        let (at, _) = found.next().unwrap_or_else(|| panic!("{what}: {told:?}"));
        assert!(found.next().is_none(), "{what} is told twice: {told:?}");
        *at
    };
    let order = [
        at("menu seen"),
        at("menu passed on"),
        at("came for the left display"),
        at("drawn on the left display"),
    ];
    assert!(order.is_sorted(), "{told:?}");
    assert!(order[2] < order[3], "it came before it was drawn: {told:?}");
    // A picture long after the key has nothing to do with it.
    std::thread::sleep(Duration::from_millis(1_100));
    // What follows begins with the usual picture.
    until("the usual picture", || {
        deck.show(Some(90), Some(120));
        xplane.frame();
        known(deck, Place::LEFT).shown == Some(90)
    });
    let later = xplane.log().matches("A deck: instant ").count();
    assert_eq!(later, told.len(), "{}", xplane.log());
}
