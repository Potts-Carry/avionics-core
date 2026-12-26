// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The servos of the autopilot in X-Plane.

use std::time::Instant;

use cockpit_xplane::{DEFLECTIONS, OVERRIDE, Watch};

use crate::sim::{DataRef, Sim};

/// The servos, and the watch over them.
#[derive(Debug)]
pub(crate) struct Servos {
    engaged: DataRef,
    deflections: [DataRef; 2],
    watch: Watch,
}

impl Servos {
    /// The servos, or none if this X-Plane has them otherwise.
    pub(crate) fn of(sim: Sim) -> Option<Self> {
        let [roll, pitch] = DEFLECTIONS.map(|name| sim.dataref(name));
        Some(Self {
            engaged: sim.dataref(OVERRIDE)?,
            deflections: [roll?, pitch?],
            watch: Watch::default(),
        })
    }

    /// Lets go of servos that were left behind, and says whether it did. The deck is `live` or not.
    pub(crate) fn let_go(&mut self, live: bool) -> bool {
        let engaged = self.engaged.whole_number() != 0;
        let deflections = engaged.then(|| self.deflections.map(DataRef::number));
        let left = self.watch.look(Instant::now(), live, deflections);
        if left {
            self.engaged.turn_off();
        }
        left
    }
}
