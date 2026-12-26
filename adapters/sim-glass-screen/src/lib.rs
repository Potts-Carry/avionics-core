// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a display unit has on a screen that a host shows from memory, such as one in a drawn
//! cockpit: the picture of its frame as it is now, or nothing.
//!
//! A [`Screen`] never keeps a picture that is over. When a frame cannot be drawn it is dark. It
//! knows no deck and no graphics card: a deck gives it frames, and a [`Camera`] makes pictures of
//! them. It holds nothing of the flight, so a host can throw it away and begin with another.
//!
//! A host with several screens has them as [`WaitingScreen`]s, which take [`Turns`].
//!
//! There is no picture of a frame with a map in it, since a map may be for the screen of the host
//! alone, and none in a browser, where nobody can wait for the graphics card. Both are for the
//! camera to refuse. It is a trait so that one for maps of open data can come beside it.

mod camera;
mod numbers;
mod screen;
#[cfg(test)]
mod tests;
mod turns;
mod waiting;

pub use camera::Camera;
pub use numbers::Numbers;
pub use screen::{RETRY, Screen, ScreenError, Shown, Went};
pub use turns::{Due, Turns};
pub use waiting::{Offer, WaitingScreen};
