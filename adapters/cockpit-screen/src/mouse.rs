// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The mouse in the cockpit, as a finger on the picture.

#[cfg(test)]
mod tests;

use cockpit_link::{FromCockpit, Phase};

/// The mouse over a screen in the cockpit.
///
/// Simulators count the texels of a screen from its lower left corner, and lose the mouse when it
/// leaves the screen with its button down. A display counts pixels from the upper left corner, and
/// a finger that went down is lifted somewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mouse {
    size: [u16; 2],
    /// Where on the picture it was last.
    at: [f32; 2],
    over: bool,
    down: bool,
}

impl Mouse {
    /// A mouse that is not over the screen, which is `size` texels large.
    #[must_use]
    pub const fn new(size: [u16; 2]) -> Self {
        Self {
            size,
            at: [0.0; 2],
            over: false,
            down: false,
        }
    }

    /// Notes the texel the mouse is over, or that it is not over the screen.
    pub fn point(&mut self, texel: Option<[i32; 2]>) {
        self.over = texel.is_some();
        if let Some([x, y]) = texel {
            let [width, height] = self.size.map(f32::from);
            self.at = [
                (x as f32 + 0.5).clamp(0.0, width),
                (height - y as f32 - 0.5).clamp(0.0, height),
            ];
        }
    }

    /// Whether clicks belong to the screen: the mouse is over it, or its button went down on it.
    #[must_use]
    pub const fn takes_clicks(&self) -> bool {
        self.over || self.down
    }

    /// The button goes down.
    pub const fn press(&mut self) -> Option<FromCockpit> {
        if !self.over || self.down {
            return None;
        }
        self.down = true;
        Some(self.touch(Phase::Down))
    }

    /// The mouse moves with its button down.
    #[must_use]
    pub const fn drag(&self) -> Option<FromCockpit> {
        if self.down && self.over {
            Some(self.touch(Phase::Moved))
        } else {
            None
        }
    }

    /// The button comes up, or with [`Phase::Cancelled`] the screen is no longer ours.
    pub fn lift(&mut self, phase: Phase) -> Option<FromCockpit> {
        std::mem::take(&mut self.down).then(|| self.touch(phase))
    }

    /// The wheel is turned by `rows`, away from the hand above zero.
    #[must_use]
    pub const fn turn_wheel(&self, rows: i32) -> Option<FromCockpit> {
        if !self.over || rows == 0 {
            return None;
        }
        Some(FromCockpit::Wheel {
            at: self.at,
            rows: rows as f32,
        })
    }

    const fn touch(&self, phase: Phase) -> FromCockpit {
        FromCockpit::Touch {
            finger: 0,
            phase,
            at: self.at,
        }
    }
}
