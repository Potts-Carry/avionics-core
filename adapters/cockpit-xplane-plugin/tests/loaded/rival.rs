// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Another plugin of the same X-Plane that wants the same places at the deck.

use std::num::NonZeroU64;

use cockpit_link::{CockpitGreeting, Form};
use cockpit_screen::Screen;

use super::*;

/// The plugin gives way, and says so once for each place. What the other has not taken goes on.
pub(crate) fn wins(xplane: &XPlane, deck: &mut Deck) {
    let run = NonZeroU64::new(u64::try_from(xplane.number(RUN)).unwrap());
    let others = [(Place::LEFT, Some(LEFT)), (Place::YOKE, None)].map(|(place, size)| {
        let greeting = CockpitGreeting {
            place,
            size,
            form: Form::Pixels,
            run,
            plays_sound: false,
            simulator: Name::new("another").unwrap(),
        };
        Screen::open(deck.server.address(), greeting).unwrap()
    });
    let lines = ["left display", "yoke"].map(|place| format!("gives up the {place} for good"));
    let told = || {
        let log = xplane.log();
        lines.each_ref().map(|line| log.matches(line).count())
    };
    until("word of the other", || {
        deck.show(Some(90), Some(120));
        xplane.frame();
        told() == [1; 2]
    });
    drop(others);
    // Longer than between two calls: it does not come back.
    let end = Instant::now() + Duration::from_millis(2_500);
    while Instant::now() < end {
        deck.show(Some(90), Some(120));
        assert_eq!(xplane.frame(), [false, true]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(told(), [1; 2]);
}
