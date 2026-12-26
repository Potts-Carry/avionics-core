// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether a command can be done, and doing it, by one decision.
//!
//! [`can`] and [`carry_out`] are functions and no methods, so that no part can have one of its
//! own in their place.

#[cfg(test)]
mod tests;

/// A part that is given commands. It first decides, which changes nothing, and then makes the
/// change, which cannot fail. So a command is done whole or not at all, and a key looks dead for
/// the same reason that makes it do nothing.
///
/// A command that reaches into several parts is decided over all of them in the crate that joins
/// them. If one of them alone were asked, a key could look live and then be refused.
pub trait Decide {
    /// What it can be asked for.
    type Command;
    /// What it reads besides itself. Keys are asked about at every picture, so what has to be
    /// searched for is found beforehand and given here.
    type Given<'g>;
    /// What is to be done, checked and found. It can borrow from the command and from what is
    /// given, but not from the part.
    type Change<'a>;
    /// What it causes in other parts, `()` when nothing. A type of its own should be
    /// `#[must_use]`.
    type Outcome;
    /// Why it cannot be done, without words.
    type Refusal;

    /// What `command` would change, or why it cannot be done.
    fn decide<'a>(
        &self,
        command: &'a Self::Command,
        given: &'a Self::Given<'_>,
    ) -> Result<Self::Change<'a>, Self::Refusal>;

    /// Makes the change that was just decided.
    fn make(&mut self, change: Decided<Self::Change<'_>>) -> Self::Outcome;
}

/// A change that was decided on the present state. [`carry_out`] begins it, directly after the
/// decision. Nobody keeps one for later: by then the state can be another.
///
/// This does not compile:
///
/// ```compile_fail,E0423
/// # use avionics_base::command::Decided;
/// let made_up = Decided(());
/// ```
#[derive(Debug)]
pub struct Decided<C>(C);

impl<C> Decided<C> {
    /// What is to be done.
    #[must_use]
    pub fn into_change(self) -> C {
        self.0
    }

    /// What is to be done by several parts, and the pass with which each is given its share.
    #[must_use]
    pub fn open(self) -> (C, Pass) {
        (self.0, Pass(()))
    }
}

/// Gives each of several parts its share of a change that was decided over all of them, in the
/// [`Decide::make`] that has opened it. It is for the shares of that change alone, and a part
/// gets one at most: a second one was not decided on the state that the first one leaves.
#[derive(Debug)]
pub struct Pass(());

impl Pass {
    /// The share of one part.
    #[must_use]
    pub const fn hand_on<C>(&self, share: C) -> Decided<C> {
        Decided(share)
    }
}

/// Whether `part` can do `command` now, and if not, why.
pub fn can<T: Decide>(
    part: &T,
    command: &T::Command,
    given: &T::Given<'_>,
) -> Result<(), T::Refusal> {
    part.decide(command, given).map(drop)
}

/// Lets `part` do `command` whole. When it is refused, nothing has changed.
pub fn carry_out<T: Decide>(
    part: &mut T,
    command: &T::Command,
    given: &T::Given<'_>,
) -> Result<T::Outcome, T::Refusal> {
    let change = part.decide(command, given)?;
    Ok(part.make(Decided(change)))
}
