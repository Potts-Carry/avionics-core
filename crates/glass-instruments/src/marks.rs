// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The marks of every scale of a deck, and which ticks are drawn.

use avionics_scales::scales::{Mark, Marks, TooManyMarks};

/// The marks of every scale of a deck, kept so that its table is read once.
#[derive(Debug, Clone, PartialEq)]
pub struct Scales<S>(Vec<Marks<'static, S>>);

impl<S> FromIterator<Marks<'static, S>> for Scales<S> {
    fn from_iter<I: IntoIterator<Item = Marks<'static, S>>>(marks: I) -> Self {
        Self(marks.into_iter().collect())
    }
}

impl<S: Copy + Ord> Scales<S> {
    /// The marks of one kind. Short ticks can have two distances.
    pub fn of(&self, scale: S, mark: Mark) -> impl Iterator<Item = &Marks<'static, S>> {
        let wanted = move |marks: &&Marks<'_, S>| (marks.scale, marks.mark) == (scale, mark);
        self.0.iter().filter(wanted)
    }

    /// Calls `tick` for each tick from `low` to `high`, first the long ones. A short one does not
    /// stand on a long one. Where two distances between short ones meet it comes twice. After an error
    /// some may be missing, and what was drawn of them is not to be shown.
    pub fn ticks(
        &self,
        scale: S,
        [low, high]: [f32; 2],
        mut tick: impl FnMut(f32, Mark),
    ) -> Result<(), TooManyMarks> {
        for mark in [Mark::Major, Mark::Minor] {
            for marks in self.of(scale, mark) {
                for value in marks.between(low, high)? {
                    let long = self.of(scale, Mark::Major).any(|major| major.has(value));
                    if mark == Mark::Major || !long {
                        tick(value, mark);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
