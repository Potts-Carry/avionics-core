// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What makes the pictures.

use std::error::Error;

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
}
