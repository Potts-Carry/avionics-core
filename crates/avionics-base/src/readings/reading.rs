// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One value of a message, with whether it can be trusted.

use core::marker::PhantomData;

use super::Quantity;

/// Why a unit counts as failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Failure {
    /// The unit says so itself.
    Told,
    /// Its value is no number, or infinite.
    NotFinite,
    /// Its value is a number that it cannot measure.
    OutOfRange,
    /// It has said nothing new for too long.
    Silent,
    /// Its message is of an instant that has not come yet.
    Ahead,
}

/// Whether there is a value, and why there is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum State {
    /// It can be trusted.
    Valid,
    /// Its unit works and has no value to give.
    #[default]
    NoData,
    /// Its unit has failed.
    Failed(Failure),
    /// Its unit tests itself, and the value is made up.
    Test,
}

/// What a unit can measure, both ends among it. It is no limit of the aircraft: a speed
/// beyond what the aircraft may fly is still a speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range<Q> {
    least: f64,
    greatest: f64,
    of: PhantomData<Q>,
}

impl<Q: Quantity> Range<Q> {
    /// From `least` to `greatest`; none unless these are two numbers in this order.
    #[must_use]
    pub const fn new(least: f64, greatest: f64) -> Option<Self> {
        if least.is_finite() && greatest.is_finite() && least <= greatest {
            Some(Self {
                least,
                greatest,
                of: PhantomData,
            })
        } else {
            None
        }
    }

    /// The quantity that is `value`, if a unit can have measured it.
    fn check(self, value: f64) -> Result<Q, Failure> {
        if !value.is_finite() {
            Err(Failure::NotFinite)
        } else if Q::exists(value) && (self.least..=self.greatest).contains(&value) {
            Ok(Q::of(value))
        } else {
            Err(Failure::OutOfRange)
        }
    }
}

/// A value that has no range: every one that its type can hold can be true.
pub trait Fact: Copy {}

impl Fact for bool {}

/// One value of a message. A number is made in [`Reading::measured`], [`Reading::test`] and
/// [`Reading::map`] alone, each of which knows what the unit can measure, so a valid one is
/// always a number within that range. A [`Fact`] is made in [`Reading::told`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading<Q>(Inside<Q>);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Inside<Q> {
    Valid(Q),
    NoData,
    Failed(Failure),
    Test(Q),
}

impl<Q> Default for Reading<Q> {
    fn default() -> Self {
        Self::no_data()
    }
}

impl<Q> Reading<Q> {
    /// The unit has no value to give.
    #[must_use]
    pub const fn no_data() -> Self {
        Self(Inside::NoData)
    }

    /// The unit has failed, and why.
    #[must_use]
    pub const fn failed(why: Failure) -> Self {
        Self(Inside::Failed(why))
    }

    /// Whether there is a value, and why there is none.
    #[must_use]
    pub const fn state(&self) -> State {
        match self.0 {
            Inside::Valid(_) => State::Valid,
            Inside::NoData => State::NoData,
            Inside::Failed(why) => State::Failed(why),
            Inside::Test(_) => State::Test,
        }
    }
}

impl<F: Fact> Reading<F> {
    /// What a unit says that has no range.
    #[must_use]
    pub const fn told(fact: F) -> Self {
        Self(Inside::Valid(fact))
    }

    /// The fact, if it can be trusted. None is "not known" and never "no".
    #[must_use]
    pub const fn known(self) -> Option<F> {
        match self.0 {
            Inside::Valid(fact) => Some(fact),
            Inside::NoData | Inside::Failed(_) | Inside::Test(_) => None,
        }
    }
}

impl<Q: Quantity> Reading<Q> {
    /// What a unit that can measure `range` says. A value that is no number or out of the
    /// range means that the unit has failed; it is never brought to the nearest end.
    #[must_use]
    pub fn measured(value: f64, range: Range<Q>) -> Self {
        Self(
            range
                .check(value)
                .map_or_else(Inside::Failed, Inside::Valid),
        )
    }

    /// What a unit says while it tests itself.
    #[must_use]
    pub fn test(value: f64, range: Range<Q>) -> Self {
        Self(range.check(value).map_or_else(Inside::Failed, Inside::Test))
    }

    /// The value, if it can be trusted. A test gives none.
    #[must_use]
    pub const fn valid(self) -> Option<Q> {
        match self.0 {
            Inside::Valid(value) => Some(value),
            Inside::NoData | Inside::Failed(_) | Inside::Test(_) => None,
        }
    }

    /// The figure of a test, for the page that shows the test and for nothing else.
    #[must_use]
    pub const fn figure_of_test(self) -> Option<Q> {
        match self.0 {
            Inside::Test(value) => Some(value),
            Inside::Valid(_) | Inside::NoData | Inside::Failed(_) => None,
        }
    }

    /// What `work` makes of the value, in the same state. What comes out is measured against
    /// `range`, as every value is, and has failed when it is not in it.
    #[must_use]
    pub fn map<R: Quantity>(self, range: Range<R>, work: impl FnOnce(Q) -> f64) -> Reading<R> {
        match self.0 {
            Inside::Valid(value) => Reading::measured(work(value), range),
            Inside::Test(value) => Reading::test(work(value), range),
            Inside::NoData => Reading::no_data(),
            Inside::Failed(why) => Reading::failed(why),
        }
    }
}
