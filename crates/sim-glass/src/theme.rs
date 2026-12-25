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
    pub const CYAN: Rgba8 = Rgba8::rgb(0, 255, 255);
    /// The frame round what a knob works on.
    pub const FOCUS: Rgba8 = Rgba8::rgb(25, 188, 236);
    /// How wide that frame is, pixels.
    pub const FOCUS_PX: f32 = 4.0;
    /// What the satellite navigator and the flight plan say.
    pub const MAGENTA: Rgba8 = Rgba8::rgb(255, 0, 255);
    /// Active, engaged and normal.
    pub const GREEN: Rgba8 = Rgba8::rgb(0, 255, 0);
    /// The normal range on the face of a round instrument.
    pub const DARK_GREEN: Rgba8 = Rgba8::rgb(0, 128, 0);
    /// The lamp of a button that is on, at its top, along its middle and at its foot.
    pub const LAMP: [Rgba8; 3] = [
        Rgba8::rgb(53, 196, 16),
        Rgba8::rgb(105, 240, 41),
        Rgba8::rgb(63, 168, 50),
    ];
    /// The same of one that is off.
    pub const DARK_LAMP: [Rgba8; 3] = [
        Rgba8::rgb(74, 74, 74),
        Rgba8::rgb(92, 92, 92),
        Rgba8::rgb(56, 56, 56),
    ];
    /// A caution.
    pub const YELLOW: Rgba8 = Rgba8::rgb(255, 255, 0);
    /// A warning.
    pub const RED: Rgba8 = Rgba8::rgb(255, 0, 0);
    /// Labels beside a value.
    pub const LABEL: Rgba8 = Rgba8::rgb(205, 205, 205);
    /// What cannot be selected now.
    pub const DISABLED: Rgba8 = Rgba8::rgb(128, 128, 128);
    /// Black.
    pub const BLACK: Rgba8 = Rgba8::rgb(0, 0, 0);
    /// The unit's own background.
    pub const PANEL: Rgba8 = Self::BLACK;
    /// A window's body.
    pub const WINDOW: Rgba8 = Self::BLACK;
    /// What the panels of a page stand on, and the strip of its buttons.
    pub const BENEATH: Rgba8 = Rgba8::rgb(35, 38, 50);
    /// Over what lies beneath a window: it leaves a white a third of its brightness. Light is
    /// mixed, not the numbers of a colour, so little of it is let through.
    pub const VEIL: Rgba8 = Rgba8::rgba(0, 0, 0, 229);
    /// A window's or button's edge.
    pub const EDGE: Rgba8 = Rgba8::rgb(140, 146, 153);
    /// What a button's edge falls off to within it, at its top and at its foot.
    pub const EDGE_WITHIN: Rgba8 = Rgba8::rgb(88, 94, 101);
    /// The line round a panel of a page and round a map on it.
    pub const FRAME: Rgba8 = Rgba8::rgb(190, 190, 191);
    /// Dividers and unlit outlines.
    pub const RULE: Rgba8 = Rgba8::rgb(65, 65, 65);
    /// The light on the top of a button and of the title of a window.
    pub const BUTTON_TOP: Rgba8 = Rgba8::rgb(70, 69, 71);
    /// What it fades into: a button is of the colour of the window it is on.
    pub const BUTTON_BOTTOM: Rgba8 = Self::WINDOW;
    /// The body of a button that cannot be pressed now.
    pub const DISABLED_BUTTON: Rgba8 = Rgba8::rgb(64, 64, 64);
    /// The top of a pressed or selected button's shading.
    pub const LIT_TOP: Rgba8 = Rgba8::rgb(40, 168, 214);
    /// The bottom of a pressed or selected button's shading.
    pub const LIT_BOTTOM: Rgba8 = Rgba8::rgb(4, 74, 118);
    /// A translucent ground behind symbols drawn over a picture.
    pub const SHADE: Rgba8 = Rgba8::rgba(0, 0, 0, 118);
    /// A denser translucent ground behind numerals drawn over a picture.
    pub const DARK_SHADE: Rgba8 = Rgba8::rgba(0, 0, 0, 178);
    /// Sky at the horizon.
    pub const SKY_LOW: Rgba8 = Rgba8::rgb(97, 128, 236);
    /// Sky overhead.
    pub const SKY_HIGH: Rgba8 = Rgba8::rgb(0, 51, 255);
    /// Ground at the horizon.
    pub const GROUND_FAR: Rgba8 = Rgba8::rgb(160, 92, 2);
    /// Ground below.
    pub const GROUND_NEAR: Rgba8 = Rgba8::rgb(85, 51, 9);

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
