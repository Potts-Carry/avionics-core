// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a plugin of X-Plane has to know to show a deck in the 3D cockpit.
//!
//! X-Plane asks a plugin to draw a display that it has itself, so no aircraft has to be changed: any
//! whose cockpit has these displays shows the deck. Nothing here calls X-Plane, so all of it is
//! tested without it. The plugin is a crate of its own, the only one that makes unsafe calls for it.
//!
//! - [`Settings`]: which deck it is, in a file that lies beside the plugin.
//! - [`Bezel`]: the displays, and [`Commands`]: the keys and knobs around them, which X-Plane has a
//!   command for. [`Held`] takes them while the deck is shown.
//! - [`OnYoke`]: what the hand does on the yoke, whose commands X-Plane keeps.
//! - [`Mesh`]: where a screen is in the 3D cockpit, for a mouse of which X-Plane says nothing.
//! - [`on_picture`]: from the texels of a screen to the pixels of its picture.
//! - [`Watch`]: servos that a killed deck left engaged.
//! - [`run_of`]: the number of this run of the simulator.

mod bezel;
mod commands;
mod held;
mod names;
mod run;
mod screen;
mod servos;
mod settings;
mod touch;
mod yoke;

pub use bezel::Bezel;
pub use commands::{Command, Commands, Does};
pub use held::{Held, Taken};
pub use run::{LARGEST_RUN, RUN, run_of};
pub use screen::{Mesh, ScreenError, View};
pub use servos::{DEFLECTIONS, OVERRIDE, Watch};
pub use settings::{Settings, SettingsError, Shown};
pub use touch::on_picture;
pub use yoke::{OnYoke, YOKE_COMMANDS, listened};
