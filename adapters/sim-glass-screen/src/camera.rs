// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What makes the pictures.

use std::error::Error;
use std::time::Duration;

use sim_glass::UnitFrame;

/// Makes pictures of frames.
pub trait Camera {
    /// Why there is no picture.
    type Error: Error + 'static;

    /// The picture of `frame`, `size` pixels large: four bytes for each pixel, in rows from the
    /// top left. It fails when the frame has a map that must not be copied, and when the graphics
    /// card reports anything wrong with the drawing, also when that comes by another way than the
    /// calls that drew.
    fn picture(&mut self, frame: &UnitFrame, size: [u32; 2]) -> Result<Vec<u8>, Self::Error>;

    /// How long after the last picture the same frame is worth another one. None, which is what a
    /// camera says that does not say otherwise: it would be the same picture.
    ///
    /// A map gets its tiles while it is shown, so its picture can become better though the frame
    /// does not change, as that of an aircraft that is parked. A camera that has nothing more to
    /// wait for says none, or the frame is drawn for ever.
    fn again_after(&self) -> Option<Duration> {
        None
    }
}
