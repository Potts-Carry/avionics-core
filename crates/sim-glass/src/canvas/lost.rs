// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is crossed out because its value is lost.

use indicate_instrument_scene::Rgba8;

use super::Canvas;
use crate::{Rect, Theme, pt};

/// How red lies over a field whose value is lost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lost {
    /// The part of every colour in the field that the red takes, 0 to 1.
    share: f32,
    /// Whether the field is made black first. What stands on a map or a bar keeps its ground.
    black_first: bool,
    /// How many pixels of its shorter side make the cross over a field a pixel wider.
    side_px: f32,
}

impl Lost {
    /// A flight instrument, over whatever is behind it.
    pub const INSTRUMENT: Self = Self {
        share: 0.25,
        black_first: true,
        side_px: 39.0,
    };
    /// A gauge of the engine.
    pub const GAUGE: Self = Self {
        share: 0.4,
        side_px: 29.0,
        ..Self::INSTRUMENT
    };
    /// A field that lets the ground it is on show through.
    pub const ON_GROUND: Self = Self {
        black_first: false,
        ..Self::INSTRUMENT
    };

    /// What `colour` looks like beneath the red.
    #[must_use]
    pub fn over(self, colour: Rgba8) -> Rgba8 {
        Theme::with_alpha(Theme::mix(colour, Theme::RED, self.share), colour.a)
    }

    /// How wide the lines of the cross over `field` are, pixels.
    fn wide(self, field: Rect) -> f32 {
        (2.2 + field.w.min(field.h) / self.side_px).min(MOST_PX)
    }
}

/// The widest line of a cross, pixels.
const MOST_PX: f32 = 9.2;
/// The red over a ground that is not known. Light is mixed there and not numbers, so this
/// comes near to a quarter of red over the colours of a map and over the grey of a bar.
const OVER_GROUND: Rgba8 = Rgba8::rgba(150, 0, 0, 107);

impl Canvas<'_> {
    /// Crosses out `field`. What `beneath` draws in it still shows through the red.
    #[track_caller]
    pub fn lost(&mut self, field: Rect, look: Lost, beneath: impl FnOnce(&mut Self)) {
        self.reddened(field, look, beneath);
        self.crossed(field, look);
    }

    /// The red over `field`, through which what `beneath` draws shows.
    #[track_caller]
    pub fn reddened(&mut self, field: Rect, look: Lost, beneath: impl FnOnce(&mut Self)) {
        self.clipped(field, |c| {
            let ground = if look.black_first {
                look.over(Theme::BLACK)
            } else {
                OVER_GROUND
            };
            c.fill(field, ground);
            let before = c.under.replace(look);
            beneath(c);
            c.under = before;
        });
    }

    /// The red cross over `field`. Its ends keep away from the corners.
    #[track_caller]
    pub fn crossed(&mut self, field: Rect, look: Lost) {
        let wide = look.wide(field);
        let inside = field.inset((2.0 + 1.15 * wide).min(field.w.min(field.h) / 7.0));
        for (from, to) in [(inside.x, inside.right()), (inside.right(), inside.x)] {
            let (top, foot) = (pt(from, inside.y), pt(to, inside.bottom()));
            self.line(top, foot, wide, Theme::RED);
        }
    }
}
