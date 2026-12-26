// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The built plugin, loaded into a stand-in for X-Plane as X-Plane loads it.
//!
//! The deck is a [`Server`] of this test. OpenGL is a stand-in too, which draws nothing but knows
//! what X-Plane would not show. So this shows that the plugin loads, answers, draws and leaves, not
//! what is on the screen.

#![cfg(all(windows, feature = "plugin"))]
#![allow(
    unsafe_code,
    clippy::undocumented_unsafe_blocks,
    clippy::multiple_unsafe_ops_per_block,
    reason = "it calls C libraries it knows"
)]

#[cfg(test)]
mod loaded {
    mod keys;
    mod mouse;
    mod rival;
    mod sharing;
    mod simulator;
    mod yoke;

    use std::net::Ipv4Addr;
    use std::time::{Duration, Instant};

    use avionics_base::memory::{List, Name};
    use cockpit_link::{
        Control, DeckGreeting, FromCockpit, Hand, Key, Movement, Place, Player, Power,
    };
    use cockpit_screen::{Heard, Server, Shows};
    use cockpit_xplane::{Bezel, LARGEST_RUN, RUN};

    use simulator::XPlane;

    const PATIENCE: Duration = Duration::from_secs(20);
    /// The left picture is of another size than X-Plane's screen, the right one has the same.
    const LEFT: [u16; 2] = [512, 384];
    const RIGHT: [u16; 2] = [1_024, 768];

    /// The deck's program.
    struct Deck {
        server: Server,
        steps: u64,
        heard: Vec<Heard>,
    }

    impl Deck {
        fn at(port: u16) -> Self {
            Self::of(port, true)
        }

        fn of(port: u16, has_yoke: bool) -> Self {
            let mut places = List::new();
            for bezel in Bezel::ALL {
                places.push(bezel.place()).unwrap();
            }
            if has_yoke {
                places.push(Place::YOKE).unwrap();
            }
            let greeting = DeckGreeting {
                player: Player::Elsewhere,
                deck: Name::new("a deck").unwrap(),
                places,
            };
            let address = (Ipv4Addr::LOCALHOST, port).into();
            Self {
                server: Server::listen(address, greeting, || {}).unwrap(),
                steps: 0,
                heard: Vec::new(),
            }
        }

        fn port(&self) -> u16 {
            self.server.address().port()
        }

        /// Shows a picture of a `shade` on each display that has one.
        fn show(&mut self, left: Option<u8>, right: Option<u8>) {
            self.steps += 1;
            for (place, shade, [width, height]) in
                [(Place::LEFT, left, LEFT), (Place::RIGHT, right, RIGHT)]
            {
                let bytes = usize::from(width) * usize::from(height) * 4;
                let rgba = vec![shade.unwrap_or_default(); bytes];
                let shows = shade.map(|shade| Shows {
                    number: u64::from(shade),
                    rgba: &rgba,
                    steps: self.steps,
                    paused: false,
                });
                self.server.show(place, shows);
            }
        }

        /// The next `count` things that the crew did.
        fn said(&mut self, count: usize) -> Vec<(Place, FromCockpit)> {
            let mut said = Vec::new();
            until("what the crew did", || {
                self.heard.extend(self.server.heard());
                for heard in self.heard.drain(..) {
                    if let Heard::Said(place, what) = heard {
                        said.push((place, what));
                    }
                }
                said.len() >= count
            });
            said
        }
    }

    /// Works until `done` says so.
    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + PATIENCE;
        while !done() {
            assert!(Instant::now() < end, "{what} did not happen");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    const fn hand(place: Place, key: Key, movement: Movement) -> FromCockpit {
        FromCockpit::Hand(Hand {
            place,
            control: Control::Key(key),
            movement,
        })
    }

    /// Waits until both displays show the deck.
    fn both(xplane: &XPlane, deck: &mut Deck) {
        until("both pictures", || {
            deck.show(Some(90), Some(120));
            xplane.frame() == [true, true]
        });
    }

    /// One test, since the libraries stand in for those of a whole process.
    #[test]
    fn the_plugin_shows_the_deck_works_it_and_leaves_nothing() {
        let mut deck = Deck::at(0);
        let port = deck.port();
        let xplane = XPlane::start(&format!(
            "name = A deck\nport = {port}\nautopilot = yes\nleaves = fpl\n\
             display = left 512 384\ndisplay = right 1024 768\n"
        ));
        assert_eq!(xplane.texts, ["A deck", "avionics.cockpit.A deck"]);
        assert_eq!(xplane.frame(), [false; 2], "it draws before it is enabled");
        xplane.enable();
        assert_eq!(xplane.frame(), [false; 2], "it draws without a picture");
        assert!(xplane.command(Bezel::Left, "menu", 0), "a key is X-Plane's");
        yoke::heard(&xplane, &deck);
        run(&xplane, &deck);

        each_shows_its_own(&xplane, &mut deck);
        both(&xplane, &mut deck);
        one_display_goes_dark_alone(&xplane, &mut deck);
        a_picture_that_cannot_be_taken_is_no_picture(&xplane, &mut deck);
        mouse::clicks(&xplane, &mut deck);
        mouse::in_the_cockpit(&xplane, &mut deck);
        keys::taken(&xplane, &mut deck);
        assert!(
            !xplane.log().contains(" instant "),
            "nobody has asked for them"
        );
        power(&xplane, &mut deck);
        pause(&xplane, &mut deck);
        let mut deck = end_and_new_start(&xplane, deck);
        rival::wins(&xplane, &mut deck);

        xplane.disable();
        assert_eq!(xplane.left(), (0, 0), "{}", xplane.log());
        assert_eq!(xplane.frame(), [false; 2]);
        let mut deck = once_more(&xplane, deck);
        keys::instants(&xplane, &mut deck);
        // It said so, and drew all the same.
        let offer = "has GL_EXT_memory_object_win32; lacks GL_EXT_semaphore; \
            lacks GL_EXT_semaphore_win32; device 000102030405060708090a0b0c0d0e0f";
        assert!(xplane.log().contains(offer), "{}", xplane.log());
        sharing::shared(&xplane, deck);
        xplane.stop();
        assert_eq!(xplane.left(), (0, 0), "{}", xplane.log());
        assert!(xplane.log().contains("A deck: drew the left display"));
    }

    /// Each display alone, since the pictures of the two come over two links, in any order.
    fn each_shows_its_own(xplane: &XPlane, deck: &mut Deck) {
        for (left, right, size, shade) in
            [(Some(90), None, LEFT, 90), (None, Some(120), RIGHT, 120)]
        {
            let lit = [left.is_some(), right.is_some()];
            until("the picture of one display", || {
                deck.show(left, right);
                xplane.frame() == lit && xplane.shade(size) == shade
            });
        }
    }

    fn known(deck: &Deck, place: Place) -> cockpit_screen::Cockpit {
        let mut known = None;
        until("the link", || {
            known = deck.server.cockpit(place);
            known.is_some()
        });
        known.unwrap()
    }

    /// The number that X-Plane offers is the one that the deck is told.
    fn run(xplane: &XPlane, deck: &Deck) {
        let run = u64::try_from(xplane.number(RUN)).unwrap();
        assert!((1..=LARGEST_RUN).contains(&run));
        for (place, size) in [(Place::LEFT, LEFT), (Place::RIGHT, RIGHT)] {
            let known = known(deck, place);
            assert_eq!(known.run.map(u64::from), Some(run));
            assert_eq!(known.wants, Some(size));
        }
    }

    fn one_display_goes_dark_alone(xplane: &XPlane, deck: &mut Deck) {
        until("the dark on the right", || {
            deck.show(Some(90), None);
            let drawn = xplane.frame();
            assert!(drawn[0], "the left one stays");
            !drawn[1]
        });
        // Its own keys are X-Plane's again, and those of the autopilot are not.
        assert!(xplane.command(Bezel::Right, "menu", 0));
        assert!(!xplane.command(Bezel::Right, "ap", 0));
        assert!(!xplane.command(Bezel::Right, "ap", 2));
        let own = |movement| (Place::RIGHT, hand(Place::RIGHT, Key::Autopilot, movement));
        assert_eq!(deck.said(2), [own(Movement::Press), own(Movement::Release)]);
        both(xplane, deck);
    }

    /// While OpenGL takes pixels from a buffer of its own, the new picture does not come into the
    /// texture. The old one must not stand for it.
    fn a_picture_that_cannot_be_taken_is_no_picture(xplane: &XPlane, deck: &mut Deck) {
        xplane.buffer(true);
        until("the dark", || {
            deck.show(Some(91), Some(121));
            xplane.frame() == [false; 2]
        });
        // The deck sends it again and again, but not in every frame.
        let before = xplane.pictures();
        let end = Instant::now() + Duration::from_millis(2_500);
        while Instant::now() < end {
            deck.show(Some(91), Some(121));
            assert_eq!(xplane.frame(), [false; 2], "the old one is shown");
            std::thread::sleep(Duration::from_millis(5));
        }
        let tried = xplane.pictures() - before;
        assert!((4..=6).contains(&tried), "{tried} in 2.5 s on two displays");
        xplane.buffer(false);
        until("the new picture", || {
            deck.show(Some(91), Some(121));
            xplane.frame() == [true; 2]
        });
        // Which of the two came last is left to their links.
        assert_eq!([LEFT, RIGHT].map(|size| xplane.shade(size)), [91, 121]);
        both(xplane, deck);
    }

    fn power(xplane: &XPlane, deck: &mut Deck) {
        // An aircraft without the displays keeps its own keys and its mouse.
        xplane.aircraft(false, -1.0);
        xplane.mouse(Bezel::Left, 10, 10);
        deck.show(Some(90), Some(120));
        xplane.frame();
        assert_eq!(xplane.click(1), -1);
        assert!(xplane.command(Bezel::Left, "menu", 0));
        until("word that there is none", || {
            known(deck, Place::LEFT).power == Power::Unknown
        });
        // Hardly any is not the same as none.
        let hardly = 1.0 / 1_024.0;
        xplane.aircraft(true, hardly);
        until("word that there is hardly any", || {
            xplane.frame();
            known(deck, Place::RIGHT).power == Power::Share(hardly)
        });
        // One without power shows nothing that could be touched, and the deck hears of it.
        xplane.aircraft(true, 0.0);
        deck.show(Some(90), Some(120));
        for _ in 0..3 {
            assert_eq!(xplane.frame(), [false; 2], "it is lit without power");
        }
        assert_eq!(xplane.click(1), -1);
        until("word that the power is off", || {
            known(deck, Place::RIGHT).power == Power::Share(0.0)
        });
        // The deck is dark now, and hears all the same that the power is back.
        until("the dark", || {
            deck.show(None, None);
            xplane.frame();
            known(deck, Place::LEFT).shown.is_none()
        });
        xplane.aircraft(true, 1.0);
        xplane.mouse(Bezel::Left, -1, 0);
        until("word that the power is on", || {
            xplane.frame();
            known(deck, Place::LEFT).power == Power::Share(1.0)
        });
        both(xplane, deck);
        // The log tells why, once for each change.
        xplane.frame();
        xplane.frame();
        let log = xplane.log();
        let told = |line: &str| log.matches(line).count();
        let dark = "the left display shows X-Plane's own, for it has no power; \
            X-Plane asks for it: true, has it: true, volts: 0.000";
        assert_eq!(told(dark), 1, "{log}");
        let lit = "the left display shows the deck; \
            X-Plane asks for it: true, has it: true, volts: 1.000";
        assert!(told(lit) >= 1, "{log}");
    }

    fn pause(xplane: &XPlane, deck: &mut Deck) {
        for paused in [true, false] {
            xplane.pause(paused);
            until("word of the pause", || {
                deck.show(Some(90), Some(120));
                xplane.frame();
                let places = [Place::LEFT, Place::RIGHT];
                places.iter().all(|at| known(deck, *at).paused == paused)
            });
        }
    }

    /// The deck's program ends with the servos engaged, and comes again.
    fn end_and_new_start(xplane: &XPlane, mut deck: Deck) -> Deck {
        assert!(xplane.servos(true));
        both(xplane, &mut deck);
        assert!(xplane.servos(false));
        let port = deck.port();
        drop(deck);
        until("X-Plane's own instruments", || xplane.frame() == [false; 2]);
        yoke::stays_with_x_plane(xplane);
        yoke::refused(xplane, port);
        yoke::begins_held(xplane);
        until("the end of the servos", || {
            xplane.frame();
            !xplane.servos(false)
        });
        assert!(xplane.command(Bezel::Left, "menu", 0));
        let mut deck = Deck::at(port);
        both(xplane, &mut deck);
        // The new one is told what held before.
        assert_eq!(known(&deck, Place::LEFT).power, Power::Share(1.0));
        yoke::is_free(&deck);
        deck
    }

    fn nobody_there(deck: &Deck) {
        let is_there = |place| deck.server.cockpit(place).is_some();
        until("the end of the links", || {
            !is_there(Place::LEFT) && !is_there(Place::RIGHT)
        });
    }

    /// Switched on again, the plugin has the same number, unless another deck's plugin has one.
    fn once_more(xplane: &XPlane, mut deck: Deck) -> Deck {
        assert_eq!(xplane.number(RUN), 0, "it is gone with the plugin");
        nobody_there(&deck);
        xplane.enable();
        run(xplane, &deck);
        let own = xplane.number(RUN);
        xplane.disable();
        nobody_there(&deck);
        xplane.enable();
        assert_eq!(xplane.number(RUN), own);
        xplane.disable();
        nobody_there(&deck);
        xplane.others(77);
        xplane.enable();
        assert_eq!(xplane.number(RUN), 0, "it offers none beside the other");
        assert_eq!(known(&deck, Place::LEFT).run.map(u64::from), Some(77));
        both(xplane, &mut deck);
        deck
    }
}
