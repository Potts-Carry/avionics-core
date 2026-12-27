// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Maps of open data that a program may have as pictures in memory.
//!
//! A cockpit takes its displays from memory, so their maps have to come back from the graphics
//! device. That is allowed for open data alone. So this module makes its own maps, and nobody can
//! hand it any: [`OpenTiles`] names no server and takes no loader, the one behind it lets through two that are
//! written down here, and the engine takes no configuration of imagery that may only be looked at.
//! [`sim_glass_view::UnitCamera`] goes on refusing every map.
//!
//! [`OpenGround`] draws on a thread and a device of its own. An [`OpenMapCamera`] lays the last
//! ground that is finished under the symbols of now, by the projection it was drawn for, and never
//! waits for a new one: a map that is slow or fails holds up no attitude.
//!
//! The ground ahead cannot be laid that way: it moves with every degree of pitch and bank.
//! [`OpenMaps`] draws it, and maps from above, on the display's own device for the very frame, and
//! the camera begins a picture that the host collects when it is there.

mod camera;
mod credit;
mod engine;
mod error;
mod laying;
mod maps;
mod memory;
mod painter;
mod shares;
mod tiles;

pub use camera::{Begun, CollectedPicture, GroundState, OpenMapCamera, OpenPicture};
pub use credit::{Corner, Credit, CreditPlace};
#[cfg(test)]
pub(crate) use engine::Engine;
pub use error::OpenMapError;
pub use maps::{DrawnFor, OpenMaps};
pub use memory::TilesInMemory;
pub use painter::OpenGround;
#[cfg(test)]
pub(crate) use painter::{Drawn, Draws, Progress};
#[cfg(test)]
pub(crate) use shares::Shares;
#[cfg(test)]
pub(crate) use tiles::Supply;
pub use tiles::{OpenTiles, TileCache};
