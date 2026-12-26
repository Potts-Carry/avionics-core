// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The keys below a display whose labels change: which stands where, whether it can be used, and
//! what a press does. The keys, their words and their looks are of each deck.

mod check;
#[cfg(test)]
mod tests;

use core::time::Duration;

use avionics_base::step::{Held, Tick};

pub use check::{Fault, check};

/// One key of a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key<L, A, N> {
    /// Its place, counted from one at the left.
    pub place: u8,
    /// Its label at rest, by which the deck knows it. What it shows is its [`Strip::Face`].
    pub name: &'static str,
    /// What a press does.
    pub does: Does<L, A>,
    /// What has to be fitted or chosen for it to be there. Of several keys at one place, the
    /// first is there that has what it needs.
    pub needs: Option<N>,
}

/// What a press does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does<L, A> {
    /// Opens a level, which can be the one above.
    Opens(L),
    /// Acts. A switch and a choice do so.
    Acts(A),
    /// Acts and opens a level.
    ActsAndOpens(A, L),
}

impl<L: Copy, A: Copy> Does<L, A> {
    const fn parts(self) -> (Option<A>, Option<L>) {
        match self {
            Self::Opens(level) => (None, Some(level)),
            Self::Acts(act) => (Some(act), None),
            Self::ActsAndOpens(act, level) => (Some(act), Some(level)),
        }
    }
}

/// How a level closes that nobody uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Return<L> {
    /// The time without use.
    pub after: Duration,
    /// What opens then.
    pub to: L,
}

/// A key of a strip `S`.
pub type KeyOf<S> = Key<<S as Strip>::Level, <S as Strip>::Act, <S as Strip>::Need>;

/// What a press on a key of a strip `S` does.
pub type DoesOf<S> = Does<<S as Strip>::Level, <S as Strip>::Act>;

/// One strip of keys as a deck gives it.
pub trait Strip {
    /// The levels. Where a page or a mode has keys of its own, the level names it too.
    type Level: Copy + Eq;
    /// What a key can ask for.
    type Act: Copy;
    /// What a key can need.
    type Need: Copy + Eq;
    /// How a key is drawn: its label, a bar for on and off, a word, colours.
    type Face;

    /// The keys of a level.
    fn keys(&self, level: Self::Level) -> &[KeyOf<Self>];

    /// How a level closes by itself, if it does.
    fn returns(&self, level: Self::Level) -> Option<Return<Self::Level>>;

    /// Whether something is fitted or chosen now.
    fn has(&self, need: Self::Need) -> bool;

    /// Whether a press can do this now. For an act that is a command it is what
    /// [`can`](avionics_base::command::can) says.
    fn is_live(&self, does: &DoesOf<Self>) -> bool;

    /// How the key looks now.
    fn face(&self, key: &KeyOf<Self>) -> Self::Face;
}

/// A key as it is to be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown<F> {
    /// How it looks.
    pub face: F,
    /// A press does something.
    pub is_live: bool,
    /// It opens the level that is open.
    pub is_open: bool,
}

/// One level has closed and another has opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moved<L> {
    /// The one that has closed.
    pub from: L,
    /// The one that is open now.
    pub to: L,
}

/// What a press has done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct Pressed<L, A> {
    /// What the deck has to do.
    pub act: Option<A>,
    /// The change of level, which is done.
    pub moved: Option<Moved<L>>,
}

/// An act whose key is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldFor<A> {
    /// The act.
    pub act: A,
    /// For how long, from zero at the first step after the press. It begins anew after a gap.
    pub time: Duration,
}

/// What a step has found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct Stepped<L, A> {
    /// The act whose key is held.
    pub held: Option<HeldFor<A>>,
    /// The change of level, when one has closed that nobody used.
    pub moved: Option<Moved<L>>,
}

/// Which level of a strip is open, and which key is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Softkeys<L, A> {
    level: L,
    unused: Held,
    held: Option<Holding<A>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Holding<A> {
    place: u8,
    act: A,
    time: Held,
}

impl<L: Copy + Eq, A: Copy> Softkeys<L, A> {
    /// With `top` open.
    #[must_use]
    pub const fn new(top: L) -> Self {
        Self {
            level: top,
            unused: Held::new(),
            held: None,
        }
    }

    /// Counts how long a key is held and how long the level has not been used. A key that is
    /// held uses it.
    pub fn step<S: Strip<Level = L, Act = A>>(&mut self, tick: &Tick, strip: &S) -> Stepped<L, A> {
        let held = self.still_held(tick, strip);
        let returns = strip.returns(self.level);
        let unused = self
            .unused
            .step(tick, returns.is_some() && held.is_none())
            .zip(returns)
            .filter(|(unused, returns)| *unused >= returns.after);
        let moved = unused.and_then(|(_, returns)| self.go_to(returns.to));
        Stepped { held, moved }
    }

    fn still_held<S: Strip<Level = L, Act = A>>(
        &mut self,
        tick: &Tick,
        strip: &S,
    ) -> Option<HeldFor<A>> {
        let mut held = self.held.take()?;
        let act = held.act;
        if !strip.is_live(&Does::Acts(act)) {
            return None;
        }
        let time = held.time.step(tick, true)?;
        self.held = Some(held);
        Some(HeldFor { act, time })
    }

    /// The key at `place` goes down; none when the place is blank or the key looks dead, but
    /// either is a use of the level. A key that acts and opens no level is held from now on.
    pub fn press<S: Strip<Level = L, Act = A>>(
        &mut self,
        place: u8,
        strip: &S,
    ) -> Option<Pressed<L, A>> {
        self.used();
        self.held = None;
        let key = self.key(place, strip)?;
        if !strip.is_live(&key.does) {
            return None;
        }
        let (act, opens) = key.does.parts();
        if let Does::Acts(act) = key.does {
            let time = Held::new();
            self.held = Some(Holding { place, act, time });
        }
        let moved = opens.and_then(|level| self.go_to(level));
        Some(Pressed { act, moved })
    }

    /// The key at `place` is let go. The act, if it was still held.
    pub fn release(&mut self, place: u8) -> Option<A> {
        let held = self.held.take_if(|held| held.place == place)?;
        Some(held.act)
    }

    /// Something else was used that belongs to the open level, such as a knob.
    pub fn used(&mut self) {
        self.unused = Held::new();
    }

    /// Opens a level, as when the page or the mode of the open one goes away. That is a use of
    /// it, and no key is held any more, also when it was open already.
    pub fn go_to(&mut self, level: L) -> Option<Moved<L>> {
        self.used();
        self.held = None;
        let from = core::mem::replace(&mut self.level, level);
        (from != level).then_some(Moved { from, to: level })
    }

    /// The key at `place`; none where the strip is blank.
    #[must_use]
    pub fn shown<S: Strip<Level = L, Act = A>>(
        &self,
        place: u8,
        strip: &S,
    ) -> Option<Shown<S::Face>> {
        let key = self.key(place, strip)?;
        let (_, opens) = key.does.parts();
        Some(Shown {
            face: strip.face(&key),
            is_live: strip.is_live(&key.does),
            is_open: opens == Some(self.level),
        })
    }

    /// The level that is open.
    #[must_use]
    pub const fn level(&self) -> L {
        self.level
    }

    fn key<S: Strip<Level = L, Act = A>>(&self, place: u8, strip: &S) -> Option<KeyOf<S>> {
        let mut here = strip
            .keys(self.level)
            .iter()
            .filter(|key| key.place == place);
        here.find(|key| key.needs.is_none_or(|need| strip.has(need)))
            .copied()
    }
}
