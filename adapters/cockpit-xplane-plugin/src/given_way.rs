// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the log says when another plugin has a place of the deck for good.

use std::fmt::Display;

use cockpit_screen::Screen;

use crate::plugin::Log;

/// Whether the log has it already.
#[derive(Debug, Default)]
pub(crate) struct GivenWay(bool);

impl GivenWay {
    /// Tells the `log`, once, that the `screen` of this `place` has given way.
    pub(crate) fn step(&mut self, screen: &Screen, log: &Log, place: impl Display) {
        if !self.0 && screen.has_given_way() {
            self.0 = true;
            log.line(&format!(
                "gives up the {place} for good, and shows and hears nothing of it any more: another \
                plugin has taken its place at the deck twice. To have it back, remove one of the \
                two and start X-Plane again"
            ));
        }
    }
}
