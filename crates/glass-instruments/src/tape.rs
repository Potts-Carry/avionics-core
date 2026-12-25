// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The shape of a tape and the windows in which the figures of its pointer roll.

use sim_glass::{Canvas, Point, Rect, Text, polar, pt};

/// Steps in which a round corner goes round.
const STEPS: u8 = 6;

/// The side of a tape that is away from the middle of the screen, where its corners are round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outer {
    /// That of a tape at the left.
    Left,
    /// That of a tape at the right.
    Right,
}

/// The corners of a tape or of a box at its end. The outer ones are round, with this `radius`, at the
/// top and at the foot where `round` says so.
#[must_use]
pub fn plate(rect: Rect, outer: Outer, radius: f32, round: [bool; 2]) -> Vec<Point> {
    let quarter = std::f32::consts::FRAC_PI_2;
    let corner = |down: bool| {
        let y = if down {
            rect.bottom() - radius
        } else {
            rect.y + radius
        };
        let from = if down { 2.0 } else { 3.0 };
        (0..=STEPS).map(move |step| {
            let turned = (from + f32::from(step) / f32::from(STEPS)) * quarter;
            polar(pt(rect.x + radius, y), radius, turned)
        })
    };
    let [top, foot] = round;
    let mut out = vec![pt(rect.right(), rect.y), pt(rect.right(), rect.bottom())];
    if foot {
        out.extend(corner(true));
    } else {
        out.push(pt(rect.x, rect.bottom()));
    }
    if top {
        out.extend(corner(false));
    } else {
        out.push(pt(rect.x, rect.y));
    }
    if outer == Outer::Right {
        for at in &mut out {
            at.x = rect.x + rect.right() - at.x;
        }
    }
    out
}

/// A window in which one wheel of a counter turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    /// What is seen of the wheel.
    pub part: Rect,
    /// Where a figure stands when the wheel is at rest on it.
    pub rest: Point,
    /// From one figure to the next, upwards.
    pub pitch: f32,
    /// The letters.
    pub style: Text,
}

impl Window {
    /// Draws each figure as many figures above its place at rest as it says. Which they are comes from
    /// [`Counter`](avionics_scales::rolling::Counter), and how one is written is the caller's.
    pub fn roll(&self, canvas: &mut Canvas<'_>, figures: impl IntoIterator<Item = (String, f64)>) {
        canvas.clipped(self.part, |canvas| {
            for (figure, above) in figures {
                let y = self.rest.y - above as f32 * self.pitch;
                // Farther out nothing of it is in the window.
                if y > self.part.y - self.pitch && y < self.part.bottom() + self.pitch {
                    canvas.text(pt(self.rest.x, y), self.style, &figure);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;
