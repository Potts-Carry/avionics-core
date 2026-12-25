// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The colours of a glass flight deck, by what each one means.

use indicate_instrument_scene::Rgba8;

/// The colours of a glass flight deck, by what each one means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme;

impl Theme {
    /// Sensed values and scales.
    pub const WHITE: Rgba8 = Rgba8::rgb(255, 255, 255);
    /// What the crew selected, and what can be selected.
    pub const CYAN: Rgba8 = Rgba8::rgb(0, 240, 255);
    /// What the satellite navigator and the flight plan say.
    pub const MAGENTA: Rgba8 = Rgba8::rgb(240, 70, 240);
    /// Active, engaged and normal.
    pub const GREEN: Rgba8 = Rgba8::rgb(56, 220, 72);
    /// A caution.
    pub const YELLOW: Rgba8 = Rgba8::rgb(255, 238, 0);
    /// A warning.
    pub const RED: Rgba8 = Rgba8::rgb(238, 28, 28);
    /// Labels beside a value.
    pub const LABEL: Rgba8 = Rgba8::rgb(206, 212, 216);
    /// What cannot be selected now.
    pub const DISABLED: Rgba8 = Rgba8::rgb(112, 118, 124);
    /// Black.
    pub const BLACK: Rgba8 = Rgba8::rgb(0, 0, 0);
    /// The unit's own background.
    pub const PANEL: Rgba8 = Rgba8::rgb(14, 16, 18);
    /// A window's body.
    pub const WINDOW: Rgba8 = Rgba8::rgb(38, 42, 45);
    /// What the panels of a page stand on, and the strip of its buttons.
    pub const BENEATH: Rgba8 = Rgba8::rgb(52, 61, 73);
    /// Over what lies beneath a window: it leaves a white a third of its brightness. Light is
    /// mixed, not the numbers of a colour, so little of it is let through.
    pub const VEIL: Rgba8 = Rgba8::rgba(0, 0, 0, 229);
    /// A window's or button's edge.
    pub const EDGE: Rgba8 = Rgba8::rgb(122, 130, 137);
    /// The line round a panel of a page and round a map on it.
    pub const FRAME: Rgba8 = Rgba8::rgb(184, 189, 193);
    /// Dividers and unlit outlines.
    pub const RULE: Rgba8 = Rgba8::rgb(74, 80, 86);
    /// The light on the top of a button and of the title of a window.
    pub const BUTTON_TOP: Rgba8 = Rgba8::rgb(81, 85, 88);
    /// What it fades into: a button is of the colour of the window it is on.
    pub const BUTTON_BOTTOM: Rgba8 = Self::WINDOW;
    /// The top of a pressed or selected button's shading.
    pub const LIT_TOP: Rgba8 = Rgba8::rgb(40, 168, 214);
    /// The bottom of a pressed or selected button's shading.
    pub const LIT_BOTTOM: Rgba8 = Rgba8::rgb(4, 74, 118);
    /// A translucent ground behind symbols drawn over a picture.
    pub const SHADE: Rgba8 = Rgba8::rgba(0, 0, 0, 118);
    /// A denser translucent ground behind numerals drawn over a picture.
    pub const DARK_SHADE: Rgba8 = Rgba8::rgba(0, 0, 0, 178);
    /// Sky at the horizon.
    pub const SKY_LOW: Rgba8 = Rgba8::rgb(100, 135, 197);
    /// Sky overhead.
    pub const SKY_HIGH: Rgba8 = Rgba8::rgb(1, 86, 167);
    /// Ground at the horizon.
    pub const GROUND_FAR: Rgba8 = Rgba8::rgb(168, 98, 41);
    /// Ground below.
    pub const GROUND_NEAR: Rgba8 = Rgba8::rgb(100, 66, 36);

    /// `a` moved the fraction `t` toward `b`, component by component.
    #[must_use]
    pub fn mix(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
        let t = t.clamp(0.0, 1.0);
        let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Rgba8 {
            r: part(a.r, b.r),
            g: part(a.g, b.g),
            b: part(a.b, b.b),
            a: part(a.a, b.a),
        }
    }

    /// `colour` at the opacity `alpha`.
    #[must_use]
    pub const fn with_alpha(colour: Rgba8, alpha: u8) -> Rgba8 {
        Rgba8::rgba(colour.r, colour.g, colour.b, alpha)
    }
}
