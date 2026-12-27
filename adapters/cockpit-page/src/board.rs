// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The newest picture of each display, and who looks at it.

use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cockpit_link::{Place, Reason};
use cockpit_screen::{STALE, Shows};

/// The most pages that look at a time.
pub(crate) const SEATS: u8 = 8;
/// The most pictures that are on their way to a page which has not shown them yet. A browser keeps all
/// that it is sent, so with more it would show older and older ones.
const ON_THE_WAY: usize = 2;
/// The time between two words that the picture is still the present one, a third of [`STALE`].
const VOUCH: Duration = Duration::from_millis(500);

/// A picture of a display.
#[derive(Debug, Clone)]
pub(crate) struct Newest {
    /// The number that the deck has given it.
    pub(crate) number: u64,
    pub(crate) rgba: Arc<Vec<u8>>,
    steps: u64,
    is_paused: bool,
    /// When the deck has last said that it is the present one.
    at: Instant,
}

/// What a page has been sent last.
#[derive(Debug)]
pub(crate) struct Sent {
    /// The number of the last picture on this link.
    pub(crate) link: Option<NonZeroU64>,
    /// What it shows, or none if the display is dark there.
    pub(crate) picture: Option<Newest>,
    /// When something was last said of it.
    pub(crate) at: Instant,
}

/// What a page is to be told now.
#[derive(Debug)]
pub(crate) enum Next {
    /// Another picture, all of it or what is different from the one before.
    Picture { newest: Newest, is_whole: bool },
    /// The last picture is still the present one, or stays because the simulator is paused.
    Still { newest: Newest, is_paused: bool },
    /// There is nothing to show.
    Dark,
    /// The end.
    Close(Reason),
}

#[derive(Debug)]
struct Seat {
    place: Place,
    on_the_way: Vec<NonZeroU64>,
    wants_whole: bool,
    end: Option<Reason>,
}

/// What the threads of all pages look at.
#[derive(Debug, Default)]
pub(crate) struct Board {
    newest: BTreeMap<Place, Newest>,
    seats: BTreeMap<u8, Seat>,
}

impl Board {
    /// How many pages show the display at `place`.
    pub(crate) fn lookers(&self, place: Place) -> usize {
        let seats = self.seats.values();
        seats.filter(|seat| seat.place == place).count()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    /// Gives a page a seat before the display at `place`, if one is free.
    pub(crate) fn sit(&mut self, place: Place) -> Option<u8> {
        let free = (0..SEATS).find(|seat| !self.seats.contains_key(seat))?;
        let seat = Seat {
            place,
            on_the_way: Vec::new(),
            wants_whole: false,
            end: None,
        };
        self.seats.insert(free, seat);
        Some(free)
    }

    /// Frees a seat again.
    pub(crate) fn leave(&mut self, seat: u8) {
        self.seats.remove(&seat);
    }

    /// Takes what a display has to show. Pixels are taken only if somebody looks.
    pub(crate) fn show(&mut self, place: Place, shows: Option<Shows<'_>>, now: Instant) {
        let Some(shows) = shows.filter(|_| self.lookers(place) > 0) else {
            self.newest.remove(&place);
            return;
        };
        let before = self.newest.get(&place);
        let same = before.filter(|before| before.number == shows.number);
        let is_present = same.is_none_or(|same| shows.paused || same.steps != shows.steps);
        let newest = Newest {
            number: shows.number,
            rgba: same.map_or_else(
                || Arc::new(shows.rgba.to_vec()),
                |same| Arc::clone(&same.rgba),
            ),
            steps: shows.steps,
            is_paused: shows.paused,
            at: same.filter(|_| !is_present).map_or(now, |same| same.at),
        };
        self.newest.insert(place, newest);
    }

    /// The page has shown the picture `number`, and so none before it is on its way.
    pub(crate) fn shown(&mut self, seat: u8, number: NonZeroU64) {
        if let Some(seat) = self.seats.get_mut(&seat) {
            seat.on_the_way.retain(|sent| *sent > number);
        }
    }

    /// The page cannot use the pictures that it was sent, and wants a whole one.
    pub(crate) fn want_whole(&mut self, seat: u8) {
        if let Some(seat) = self.seats.get_mut(&seat) {
            seat.on_the_way.clear();
            seat.wants_whole = true;
        }
    }

    /// The picture `number` goes to the page.
    pub(crate) fn goes(&mut self, seat: u8, number: NonZeroU64) {
        if let Some(seat) = self.seats.get_mut(&seat) {
            seat.on_the_way.push(number);
        }
    }

    /// Sends a page away.
    pub(crate) fn end(&mut self, seat: u8, reason: Reason) {
        if let Some(seat) = self.seats.get_mut(&seat) {
            seat.end.get_or_insert(reason);
        }
    }

    /// What the page at `seat` is to be told `now`, if anything.
    pub(crate) fn next(&mut self, seat: u8, sent: &Sent, now: Instant) -> Option<Next> {
        let Some(seat) = self.seats.get_mut(&seat) else {
            return Some(Next::Close(Reason::Ends));
        };
        if let Some(reason) = seat.end {
            return Some(Next::Close(reason));
        }
        let is_present = |newest: &&Newest| now.saturating_duration_since(newest.at) <= STALE;
        let Some(newest) = self.newest.get(&seat.place).filter(is_present) else {
            return sent.picture.is_some().then_some(Next::Dark);
        };
        let before = sent.picture.as_ref();
        let same = before.filter(|before| before.number == newest.number && !seat.wants_whole);
        if let Some(same) = same {
            let is_due = now.saturating_duration_since(sent.at) >= VOUCH;
            let is_present = newest.is_paused || same.steps != newest.steps;
            return (is_due && is_present).then(|| Next::Still {
                newest: newest.clone(),
                is_paused: newest.is_paused,
            });
        }
        (seat.on_the_way.len() < ON_THE_WAY).then(|| Next::Picture {
            newest: newest.clone(),
            is_whole: std::mem::take(&mut seat.wants_whole) || before.is_none(),
        })
    }
}

#[cfg(test)]
mod tests;
