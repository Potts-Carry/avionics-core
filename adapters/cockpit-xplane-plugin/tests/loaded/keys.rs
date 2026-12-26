// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The keys and knobs around the displays.

use cockpit_xplane::Commands;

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
