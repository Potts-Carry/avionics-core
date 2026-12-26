// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The heights the display letters with, and how a word too long for its place is fitted.
//!
//! The pages and the flight instruments each have a few heights, measured in the guide's
//! own pictures of the screen. Whatever is lettered has one of them, so that two things of
//! a kind never differ by a pixel from page to page.

use crate::{Align, Canvas, FaceId, Point, Text};

#[cfg(test)]
mod tests;

/// Heights of the capitals on pages, bars and buttons, pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageCaps;

impl PageCaps {
    /// The small letters of a unit, one over the other beside a number.
    pub const FINE: f32 = 6.5;
    /// A capital beneath the degree sign.
    pub const UNIT: f32 = 8.0;
    /// The word beneath a sign on a button, and the bar at the foot of the screen.
    pub const SMALL: f32 = 10.2;
    /// Names in the bars, the engine strip, names of groups, running text.
    pub const LABEL: f32 = 12.2;
    /// Buttons, tabs, rows of a list and the names of the pages.
    pub const ROW: f32 = 13.7;
    /// Titles of windows and plates.
    pub const TITLE: f32 = 16.0;
    /// Frequencies, values in the bar at the top and what is typed.
    pub const VALUE: f32 = 18.0;
    /// What is dialled on a keypad of figures.
    pub const DIALLED: f32 = 21.0;
    /// Keys of a keypad with letters.
    pub const KEY: f32 = 24.0;
    /// Keys of a keypad of figures.
    pub const FIGURE: f32 = 27.8;
    /// The name of the display while it starts.
    pub const BANNER: f32 = 34.0;

    /// All of them, the smallest first.
    pub const ALL: [f32; 11] = [
        Self::FINE,
        Self::UNIT,
        Self::SMALL,
        Self::LABEL,
        Self::ROW,
        Self::TITLE,
        Self::VALUE,
        Self::DIALLED,
        Self::KEY,
        Self::FIGURE,
        Self::BANNER,
    ];
}

/// Heights of the capitals on the flight instruments, pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlightCaps;

impl FlightCaps {
    /// Units beside a small number. The guide's are 6.8 pixels, where its 5 and S or 8 and B
    /// can no longer be told apart.
    pub const FINE: f32 = 7.5;
    /// Units beside a value, letters on the bugs of the reference speeds.
    pub const UNIT: f32 = 8.2;
    /// Names of values, reference speeds and what the compass is lettered with.
    pub const LABEL: f32 = 11.5;
    /// Hundreds of the altitude tape, numbers of the pitch and vertical speed scales, and
    /// the messages to the crew.
    pub const MARK: f32 = 12.3;
    /// Values in a box of their own.
    pub const VALUE: f32 = 14.3;
    /// Numbers along a tape, letters round the compass, the heading.
    pub const TAPE: f32 = 17.2;
    /// The large digits in the windows of the two tapes.
    pub const READOUT: f32 = 22.3;

    /// The large digits in the window of the round altimeter.
    pub const DIAL: f32 = 27.0;

    /// All of them, the smallest first.
    pub const ALL: [f32; 8] = [
        Self::FINE,
        Self::UNIT,
        Self::LABEL,
        Self::MARK,
        Self::VALUE,
        Self::TAPE,
        Self::READOUT,
        Self::DIAL,
    ];
}

impl FaceId {
    /// The heights this face is lettered with, the smallest first.
    #[must_use]
    pub const fn caps(self) -> &'static [f32] {
        match self {
            Self::Bold | Self::Regular | Self::Condensed => &PageCaps::ALL,
            Self::Flight | Self::FlightBold | Self::FlightEdge => &FlightCaps::ALL,
        }
    }

    /// The smallest height a word of this face is brought down to: anything less is only
    /// for units.
    const fn least(self) -> f32 {
        match self {
            Self::Bold | Self::Regular | Self::Condensed => PageCaps::SMALL,
            Self::Flight | Self::FlightBold | Self::FlightEdge => FlightCaps::LABEL,
        }
    }
}

impl Canvas<'_> {
    /// `style` as it letters `text` in no more than `width`: at a lower height, in narrower
    /// letters, or both, whichever leaves the widest word. The narrowest of them where even
    /// that is too wide.
    pub fn fitting(&mut self, style: Text, width: f32, text: &str) -> Text {
        if self.width(style, text) <= width {
            return style;
        }
        let faces: &[FaceId] = match style.face {
            FaceId::Bold => &[FaceId::Bold, FaceId::Condensed],
            _ => &[style.face],
        };
        let least = style.face.least().min(style.size);
        let lower = style.face.caps().iter().copied();
        let lower = lower.filter(|cap| (least..style.size).contains(cap));
        // Its own height counts too, in the table or not: it may do in narrower letters.
        let heights: Vec<f32> = lower.chain([style.size]).collect();
        let (mut widest, mut narrowest) = (None, (f32::INFINITY, style));
        for face in faces {
            for cap in &heights {
                let tried = Text {
                    face: *face,
                    ..style.sized(*cap)
                };
                let wide = self.width(tried, text);
                if wide <= width && widest.is_none_or(|(most, _)| wide > most) {
                    widest = Some((wide, tried));
                }
                if wide < narrowest.0 {
                    narrowest = (wide, tried);
                }
            }
        }
        widest.unwrap_or(narrowest).1
    }

    /// Letters `text` in no more than `width`: with the letters of [`Self::fitting`], and
    /// without its end if it is too long for the narrowest.
    pub fn text_fitted(&mut self, at: Point, style: Text, width: f32, text: &str) {
        let fitting = self.fitting(style, width, text);
        let Some(shown) = beginning(text, |shown| self.width(fitting, shown) <= width) else {
            return;
        };
        let begins = match style.align {
            Align::Centre if shown.len() < text.len() => Point {
                x: at.x - width / 2.0,
                ..at
            },
            _ => return self.text(at, fitting, shown),
        };
        self.text(begins, fitting.left(), shown);
    }
}

/// As much of `text` from its beginning as `fits`, without spaces at its end where it is cut.
/// None where not even nothing does.
///
/// The place to cut is found by halving, so that a text without an end is not asked about once
/// for each of its letters. That needs a text never to become narrower by a letter: no two
/// letters of a face stand closer together than the second of them is wide.
fn beginning(text: &str, mut fits: impl FnMut(&str) -> bool) -> Option<&str> {
    if fits(text) {
        return Some(text);
    }
    let ends: Vec<usize> = text.char_indices().map(|(end, _)| end).collect();
    let until = |end: &usize| text.get(..*end).unwrap_or_default().trim_end();
    let fitting = ends.partition_point(|end| fits(until(end)));
    ends.get(fitting.checked_sub(1)?).map(until)
}
