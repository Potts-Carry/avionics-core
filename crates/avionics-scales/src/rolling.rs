// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Rolling figures: which stand in the window of a counter, and how far each is from its middle.
//!
//! Greater values come from above, so below zero the figures go the other way round. A distance counts
//! in figures: 1 is where the next greater value stands when this one is in the middle.

/// The most steps from zero that are counted. Beyond it no counter of an instrument goes.
const MOST: f64 = 9_999_999.0;

/// A figure and how far above the middle of the window it stands.
pub type Placed = (u8, f64);

/// The figures of all wheels of a counter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Counter<const HIGHER: usize> {
    /// The lowest wheel, which turns all the time. The lowest place comes first.
    pub lowest: [Placed; 4],
    /// The wheels above it, the one beside it first. A zero before the first figure of the number has no
    /// figure.
    pub higher: [[(Option<u8>, f64); 2]; HIGHER],
}

impl<const HIGHER: usize> Counter<HIGHER> {
    /// What the counter shows for `value`. Its lowest wheel has `figures` figures, one for each `step` of
    /// the value: with 5 of them and steps of 20 the figure 3 stands for 60, and the wheel beside it
    /// counts hundreds. Each further wheel counts ten times as much.
    ///
    /// It shows the whole value or nothing. There is nothing for what is no number, and nothing for a
    /// value that needs one wheel more, or of which that wheel would begin to turn: without its first
    /// figure it would be taken for a smaller one.
    #[must_use]
    pub fn of(value: f64, step: f64, figures: u8) -> Option<Self> {
        let lowest = lowest(value, step, figures)?;
        let mut weight = step * f64::from(figures);
        let mut wheels = [[(None, 0.0); 2]; HIGHER];
        for wheel in &mut wheels {
            *wheel = higher(value, weight, step)?;
            weight *= 10.0;
        }
        (value.abs() <= weight - step).then_some(Self {
            lowest,
            higher: wheels,
        })
    }
}

fn lowest(value: f64, step: f64, figures: u8) -> Option<[Placed; 4]> {
    let turned = value / step;
    // What is no number is in no range.
    if figures == 0 || !(-MOST..=MOST).contains(&turned) {
        return None;
    }
    let below = turned as i32;
    let below = if f64::from(below) > turned {
        below.saturating_sub(1)
    } else {
        below
    };
    Some([-1, 0, 1, 2].map(|more| {
        let place = below.saturating_add(more);
        let figure = place.unsigned_abs().checked_rem(u32::from(figures));
        (figure.unwrap_or_default() as u8, f64::from(place) - turned)
    }))
}

/// The wheel that counts in tens of whatever `weight` makes of them: the figure of the hundreds has the
/// weight 100.
///
/// Assumed: it turns only while the lowest wheel, with its steps of `step`, goes from its last figure to
/// zero. The guides show the wheels and do not say when a higher one begins to turn.
fn higher(value: f64, weight: f64, step: f64) -> Option<[(Option<u8>, f64); 2]> {
    let turned = value.abs() / weight;
    // What is no number is in no range.
    if !(0.0..=MOST).contains(&turned) {
        return None;
    }
    let whole = turned as u32;
    let last = step / weight;
    let next = (turned - f64::from(whole) - (1.0 - last)) / last;
    // Steps of nothing.
    if !next.is_finite() {
        return None;
    }
    let next = next.max(0.0);
    let up = if value < 0.0 { -1.0 } else { 1.0 };
    let two = [(whole, -next), (whole.saturating_add(1), 1.0 - next)];
    Some(two.map(|(number, above)| {
        let figure = (number > 0).then_some(number % 10);
        (figure.map(|figure| figure as u8), above * up)
    }))
}

#[cfg(test)]
mod tests;
