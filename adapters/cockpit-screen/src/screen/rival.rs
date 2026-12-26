// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether another screen wants the same place.
//!
//! The deck gives a place to whoever of the same run called last. So it finds its screen again after a
//! link that broke on one side only. But two screens for one place would then take it from each
//! other with every call.

use std::time::Duration;

use cockpit_link::Reason;

use crate::CockpitError;

/// Two screens that call in turn have the place for less than this, also when the deck answers late.
const SHORT: Duration = Duration::from_secs(30);

/// How often in a row the place was taken away.
#[derive(Debug, Default)]
pub(super) struct Rival {
    taken: u8,
}

impl Rival {
    /// Takes that a link has ended with `error`, `lasted` after its call. `true` when this screen is
    /// to leave the place to another one.
    ///
    /// The deck gives the place to the later call, so a screen that is alone never hears this. Once is
    /// not enough all the same: a deck that knows only which call it attended to last can let an older
    /// one in, which nobody holds any more.
    pub(super) fn has_won(&mut self, error: &CockpitError, lasted: Duration) -> bool {
        self.taken = match error {
            CockpitError::Closed(Reason::Replaced) if lasted < SHORT => {
                self.taken.saturating_add(1)
            }
            CockpitError::Closed(Reason::Replaced) => 1,
            _ => 0,
        };
        self.taken >= 2
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Instant;

    use avionics_base::memory::{List, Name};
    use cockpit_link::{
        CockpitGreeting, DeckGreeting, Form, FromCockpit, FromDeck, Place, Player, Versions,
    };

    use super::super::{Order, Screen};
    use super::*;

    const REPLACED: CockpitError = CockpitError::Closed(Reason::Replaced);
    const BRIEF: Duration = Duration::from_secs(1);

    #[test]
    fn once_is_no_rival_and_twice_in_a_row_is() {
        let mut rival = Rival::default();
        assert!(!rival.has_won(&REPLACED, BRIEF));
        assert!(rival.has_won(&REPLACED, SHORT - BRIEF));
    }

    #[test]
    fn what_happened_long_ago_does_not_count() {
        let mut rival = Rival::default();
        for _ in 0..3 {
            assert!(!rival.has_won(&REPLACED, SHORT));
        }
        assert!(rival.has_won(&REPLACED, BRIEF));
    }

    #[test]
    fn a_deck_that_ends_in_between_begins_anew() {
        let mut rival = Rival::default();
        for _ in 0..3 {
            assert!(!rival.has_won(&REPLACED, BRIEF));
            assert!(!rival.has_won(&CockpitError::Closed(Reason::Ends), BRIEF));
        }
    }
    /// A deck that lets the place be taken away at once, each time.
    fn deck_takes_it(listener: &TcpListener) {
        let mut places = List::new();
        places.push(Place::LEFT).unwrap();
        let greeting = DeckGreeting {
            player: Player::Here,
            deck: Name::new("a deck").unwrap(),
            places,
        };
        let (mut link, _) = listener.accept().unwrap();
        let greeting = greeting.packet(Versions::OURS);
        link.write_all(greeting.as_bytes()).unwrap();
        let closing = FromDeck::Closing(Reason::Replaced).packet();
        link.write_all(closing.as_bytes()).unwrap();
        // Until the screen has gone, so that nothing is lost on its way.
        link.read_to_end(&mut Vec::new()).ok();
    }

    #[test]
    fn a_screen_that_gave_way_calls_no_more_and_keeps_nothing() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let greeting = CockpitGreeting {
            place: Place::LEFT,
            size: Some([4, 2]),
            form: Form::Pixels,
            run: None,
            plays_sound: false,
            simulator: Name::new("a simulator").unwrap(),
        };
        let screen = Screen::open(listener.local_addr().unwrap(), greeting).unwrap();
        deck_takes_it(&listener);
        assert!(!screen.has_given_way());
        deck_takes_it(&listener);
        let end = Instant::now() + Duration::from_secs(20);
        let ended = || {
            screen
                .thread
                .as_ref()
                .is_none_or(|thread| thread.is_finished())
        };
        while !ended() {
            assert!(Instant::now() < end, "it goes on");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(screen.has_given_way());
        // Nobody takes it, so it is not kept, and it does not wait.
        screen.tell(FromCockpit::Brightness(0.5));
        assert!(screen.orders.send(Order::Stop).is_err());
        listener.set_nonblocking(true).unwrap();
        std::thread::sleep(super::super::CALL_AGAIN + BRIEF);
        assert!(listener.accept().is_err(), "it calls again");
    }
}
