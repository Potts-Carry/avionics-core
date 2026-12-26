// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The mouse on a screen in the 3D cockpit, where X-Plane does not tell of it.

use std::ffi::c_int;

use cockpit_xplane::{Bezel, Mesh, View};

use crate::plugin::Log;
use crate::sim::DataRef;

/// The view from the pilot's seat in the 3D cockpit.
const FROM_THE_SEAT: c_int = 1_026;

/// Finds the screen under the mouse from the files of the aircraft and the way X-Plane draws it.
#[derive(Debug)]
pub(crate) struct Aim {
    log: Log,
    bezel: Bezel,
    view: DataRef,
    aircraft: DataRef,
    projection: DataRef,
    centre_ft: [DataRef; 2],
    mesh: Option<Mesh>,
    looked: bool,
}

impl Aim {
    /// An aim at the screen of `bezel`, or none if this X-Plane does not say how it draws.
    pub(crate) fn at(log: &Log, bezel: Bezel) -> Option<Self> {
        let sim = log.sim;
        let [up, aft] = ["Y", "Z"]
            .map(|side| sim.dataref(&format!("sim/aircraft/weight/acf_cg{side}_original")));
        Some(Self {
            log: log.clone(),
            bezel,
            view: sim.dataref("sim/graphics/view/view_type")?,
            aircraft: sim.dataref("sim/graphics/view/acf_matrix")?,
            projection: sim.dataref("sim/graphics/view/projection_matrix_3d")?,
            centre_ft: [up?, aft?],
            mesh: None,
            looked: false,
        })
    }

    /// Another aircraft has come.
    pub(crate) fn forget(&mut self) {
        self.mesh = None;
        self.looked = false;
    }

    /// The texel under the mouse, from the lower left corner.
    pub(crate) fn texel(&mut self) -> Option<[c_int; 2]> {
        if self.view.whole_number() != FROM_THE_SEAT {
            return None;
        }
        if !self.looked {
            self.looked = true;
            self.look();
        }
        let view = View {
            aircraft: self.aircraft.numbers(),
            projection: self.projection.numbers(),
            centre_ft: self.centre_ft.map(DataRef::number),
            window: self.log.sim.screen_bounds(),
        };
        let mesh = self.mesh.as_ref()?;
        mesh.under_mouse(&view, self.log.sim.mouse(), self.bezel.texels())
    }

    fn look(&mut self) {
        let Some(aircraft) = self.log.sim.aircraft() else {
            return;
        };
        match Mesh::of_aircraft(&aircraft, self.bezel) {
            Ok(mesh) => {
                self.mesh = Some(mesh);
                self.log.line(&format!(
                    "the aircraft's files say where the {} is in the 3D cockpit",
                    self.bezel
                ));
            }
            Err(error) => self.log.line(&format!(
                "the mouse works on the {} only where X-Plane tells of it: {error}",
                self.bezel
            )),
        }
    }
}
