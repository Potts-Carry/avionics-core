// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The simulation variables that are asked for, and what they were in one frame.
//!
//! The simulator sends each value after the number the variable has here, and leaves out a
//! variable it does not know. Such a one is then missing, where a zero would look like a
//! reading.

use std::collections::BTreeMap;

use crate::wire::{Kind, Reader};

/// The variables on one list, each with its number there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List(Vec<(String, &'static str, Kind)>);

impl List {
    /// A list of numbers, each with its name and its unit.
    pub fn of(numbers: impl IntoIterator<Item = (String, &'static str)>) -> Self {
        let numbers = numbers.into_iter();
        Self(
            numbers
                .map(|(name, unit)| (name, unit, Kind::Number))
                .collect(),
        )
    }

    /// The list with one more at its end.
    #[must_use]
    pub fn with(mut self, name: &str, unit: &'static str, kind: Kind) -> Self {
        self.0.push((name.to_owned(), unit, kind));
        self
    }

    /// The variables with their numbers.
    pub fn iter(&self) -> impl Iterator<Item = (u32, (&str, &str), Kind)> {
        let numbered = (0_u32..).zip(&self.0);
        numbered.map(|(n, (name, unit, kind))| (n, (name.as_str(), *unit), *kind))
    }

    /// Reads `count` values, each after the number of its variable. Those after one that
    /// cannot be read are missing.
    #[must_use]
    pub fn read(&self, count: u32, values: &[u8]) -> Values {
        let mut reader = Reader(values);
        let mut read = Values::default();
        for _ in 0..count {
            let Some((name, _, kind)) = reader.number().and_then(|n| self.0.get(n as usize)) else {
                break;
            };
            if read.take(&mut reader, name, *kind).is_none() {
                break;
            }
        }
        read
    }

    /// Reads `count` values that come without numbers, in the order of the list: so the
    /// simulator tells of the aircraft around, for whom numbers cannot be asked. Nothing is
    /// read when they are not as many as were asked for, as nobody knows then which is which.
    #[cfg(any(test, feature = "connection"))]
    #[must_use]
    pub fn read_in_order(&self, count: u32, values: &[u8]) -> Values {
        let mut reader = Reader(values);
        let mut read = Values::default();
        if usize::try_from(count).is_ok_and(|count| count >= self.0.len()) {
            for (name, _, kind) in &self.0 {
                if read.take(&mut reader, name, *kind).is_none() {
                    break;
                }
            }
        }
        read
    }

    /// Reads `count` numbers in the order of the list, each as it came, be it infinite or none. What
    /// the simulator left out is `None`, and so is what follows something that cannot be read.
    pub(crate) fn read_numbers(&self, count: u32, values: &[u8]) -> Vec<Option<f64>> {
        let mut reader = Reader(values);
        let mut read = vec![None; self.0.len()];
        for _ in 0..count {
            let place = reader.number().and_then(|n| read.get_mut(n as usize));
            let Some((place, number)) = place.zip(reader.real()) else {
                break;
            };
            *place = Some(number);
        }
        read
    }
}

/// The values of the variables on a list, by their names.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Values {
    numbers: BTreeMap<String, f64>,
    words: BTreeMap<String, String>,
}

impl Values {
    /// Takes the value of `name` from `reader`, if it has one.
    fn take(&mut self, reader: &mut Reader<'_>, name: &str, kind: Kind) -> Option<()> {
        match kind {
            Kind::Number => {
                self.numbers.insert(name.to_owned(), reader.real()?);
            }
            Kind::Text => {
                self.words
                    .insert(name.to_owned(), reader.text(kind.length())?);
            }
        }
        Some(())
    }

    /// The number `name` has, if the aircraft has the variable.
    #[must_use]
    pub fn number(&self, name: &str) -> Option<f64> {
        let number = self.numbers.get(name).copied();
        number.filter(|number| number.is_finite())
    }

    /// Whether the variable `name` is set.
    #[cfg(any(test, feature = "connection"))]
    #[must_use]
    pub fn flag(&self, name: &str) -> bool {
        self.number(name).is_some_and(|number| number != 0.0)
    }

    /// The word `name` has, unless it is empty.
    #[must_use]
    pub fn word(&self, name: &str) -> Option<&str> {
        let word = self.words.get(name)?.trim();
        (!word.is_empty()).then_some(word)
    }
}
