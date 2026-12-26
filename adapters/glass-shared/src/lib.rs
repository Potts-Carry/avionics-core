// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Textures that a display unit's frames are drawn into and another program on the same computer
//! can open, so that no picture goes through main memory.
//!
//! The other program is a simulator that shows the unit in its cockpit. Both have to use the
//! same graphics processor. `wgpu` neither opens a device that can lend its textures nor makes
//! such textures, so this does it with Vulkan. What it offers is safe to call and has nothing of
//! Vulkan in it. It knows nothing of the unit or of the simulator.
//!
//! Unsafe code stands in `gpu`, which opens the device, and in `textures::raw`, which makes what is
//! lent. Nothing of this repository may depend on this crate, and of a deck only the program that
//! draws for the cockpit. That one goes on without it, with pictures through main memory.
//!
//! It is for Windows, and empty on every other system. Its tests need a graphics processor, and fail
//! without one.

#[cfg(windows)]
mod error;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod textures;

#[cfg(windows)]
pub use error::SharedError;
#[cfg(windows)]
pub use gpu::SharedGpu;
#[cfg(windows)]
pub use textures::{Lent, SharedTextures};
