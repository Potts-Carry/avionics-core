// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the test of a deck asks of its keys.

use super::{KeyOf, Strip};

/// Why a strip cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault<L> {
    /// A key stands at a place that the strip does not have.
    NoPlace {
        /// The level of the key.
        level: L,
        /// The place.
        place: u8,
    },
    /// A key can never be there, because one before it at the same place needs nothing or needs
    /// the same.
    Hidden {
        /// The level of the key.
        level: L,
        /// The place.
        place: u8,
    },
    /// A key or the time opens a level that is not among all.
    NoLevel {
        /// The level from which it is opened.
        level: L,
        /// The one that is missing.
        missing: L,
    },
    /// A key opens this level, and none leads out of it.
    NoWayOut {
        /// The level.
        level: L,
    },
    /// Levels that nobody uses close one after the other for ever.
    NoRest {
        /// The level at which it begins.
        level: L,
    },
}

/// Whether the keys of `levels`, which are all there are, fit a strip of `places`.
pub fn check<S: Strip>(strip: &S, levels: &[S::Level], places: u8) -> Result<(), Fault<S::Level>> {
    for &level in levels {
        let keys = strip.keys(level);
        for (nth, key) in keys.iter().enumerate() {
            fits::<S>(level, key, keys.iter().take(nth), places)?;
            if let (_, Some(opens)) = key.does.parts() {
                if !levels.contains(&opens) {
                    let missing = opens;
                    return Err(Fault::NoLevel { level, missing });
                }
                if !leads_out(strip, opens) {
                    return Err(Fault::NoWayOut { level: opens });
                }
            }
        }
        comes_to_rest(strip, level, levels)?;
    }
    Ok(())
}

fn fits<'k, S: Strip>(
    level: S::Level,
    key: &KeyOf<S>,
    mut before: impl Iterator<Item = &'k KeyOf<S>>,
    places: u8,
) -> Result<(), Fault<S::Level>>
where
    KeyOf<S>: 'k,
{
    let place = key.place;
    if !(1..=places).contains(&place) {
        return Err(Fault::NoPlace { level, place });
    }
    let hides = |other: &KeyOf<S>| other.needs.is_none() || other.needs == key.needs;
    if before.any(|other| other.place == place && hides(other)) {
        return Err(Fault::Hidden { level, place });
    }
    Ok(())
}

fn leads_out<S: Strip>(strip: &S, level: S::Level) -> bool {
    let mut opened = strip.keys(level).iter().map(|key| key.does.parts().1);
    opened.any(|opens| opens.is_some_and(|to| to != level))
}

/// Follows what opens by time. There are no more changes than levels before one stays.
fn comes_to_rest<S: Strip>(
    strip: &S,
    level: S::Level,
    levels: &[S::Level],
) -> Result<(), Fault<S::Level>> {
    let mut open = level;
    for _ in levels {
        let Some(returns) = strip.returns(open) else {
            return Ok(());
        };
        let missing = returns.to;
        if !levels.contains(&missing) {
            let level = open;
            return Err(Fault::NoLevel { level, missing });
        }
        open = missing;
    }
    Err(Fault::NoRest { level })
}
