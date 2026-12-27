// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Draws a display unit's frame on the GPU.
//!
//! A [`UnitView`] owns one texture per display unit. The host's map engine renders each
//! map a frame asks for into a texture of its own and hands it back by name; the view
//! places them, draws the frame's Indicate scenes over them, and dims the whole to the
//! unit's backlight. The texture goes wherever the host shows the unit: a window, a dock
//! beside the outside view, or the panel of a modelled cockpit.
//!
//! A map may be for the screen alone, so a view offers no copy of its picture. A
//! [`UnitCamera`] gives one of a frame that has no map, and refuses every other. That is a rule
//! of these interfaces and no barrier: whoever has the device can read what is drawn with it. A
//! host that shows maps for the screen alone must not.
//!
//! `UnitPicture::taken_blocking` and `UnitPicture::begun` copy what a host has drawn itself. Nothing in them looks at what
//! that is. Never to be copied that way:
//!
//! - imagery, terrain or buildings that a provider lets be looked at only, such as photorealistic
//!   3D tiles, and anything read out of their depth;
//! - published charts;
//! - a view's own texture, [`UnitView::screen`], when its frame has a map of one of these.
//!
//! Maps of open data may be, from above and of the ground ahead, with the credit of their owners in the picture.

#[cfg(not(target_arch = "wasm32"))]
mod camera;
mod cutter;
mod error;
#[cfg(not(target_arch = "wasm32"))]
mod picture;
#[cfg(test)]
mod tests;
mod view;

#[cfg(not(target_arch = "wasm32"))]
pub use camera::{UnitCamera, watched};
pub use error::GlassViewError;
#[cfg(not(target_arch = "wasm32"))]
pub use picture::{ComingPicture, UnitPicture};
pub use view::{MapPicture, UnitView};
