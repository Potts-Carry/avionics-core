// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A field that is crossed out because its value is lost, with thin lines on a dark ground.
//!
//! [`Canvas::lost`] is another look: there the lines are as wide as the size of the field asks for, and
//! what lies beneath is mixed with red.

use sim_glass::{Canvas, Rect, Rgba8, pt};

/// How a field looks whose value is lost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossedOut {
    /// What is added to half of each colour in the field.
    pub tint: Rgba8,
    /// The colour of the cross.
    pub cross: Rgba8,
    /// The width of its lines.
    pub width: f32,
}

impl CrossedOut {
    /// What becomes of `colour` in the field. It covers what is below it.
    #[must_use]
    pub const fn over(self, colour: Rgba8) -> Rgba8 {
        let tint = self.tint;
        Rgba8::rgb(
            (colour.r / 2).saturating_add(tint.r),
            (colour.g / 2).saturating_add(tint.g),
            (colour.b / 2).saturating_add(tint.b),
        )
    }

    /// Draws the ground of the field, which is what becomes of black.
    pub fn field(self, canvas: &mut Canvas<'_>, field: Rect) {
        canvas.fill(field, self.over(Rgba8::rgb(0, 0, 0)));
    }

    /// Draws the cross from corner to corner, over all that stands in the field.
    pub fn cross(self, canvas: &mut Canvas<'_>, field: Rect) {
        let (left, right) = (field.x, field.right());
        for (from, to) in [(left, right), (right, left)] {
            let (from, to) = (pt(from, field.y), pt(to, field.bottom()));
            canvas.line(from, to, self.width, self.cross);
        }
    }
}

#[cfg(test)]
mod tests;
