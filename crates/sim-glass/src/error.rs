// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why a panel could not be drawn.

use std::panic::Location;

use indicate_instrument_glyphs::typeface::TypefaceError;
use indicate_instrument_scene::SceneError;

/// Why a panel could not be drawn.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum GlassError {
    /// A drawing command did not fit the scene.
    #[error("the scene refused a drawing command: {0:?}")]
    Scene(SceneError),
    /// A drawing command was given a number that is not finite, such as a place worked
    /// out from a value that was not there. The first one is named.
    #[error("`{command}` was given a number that is not finite, at {from}")]
    NotFinite {
        /// What was to be drawn, by the name of the canvas's method.
        command: &'static str,
        /// Where in the source it was asked for. Of a control that this crate draws, that is a
        /// place in this crate.
        from: &'static Location<'static>,
    },
    /// An embedded face could not be read, or lacks a character.
    #[error("the face refused a text run: {0}")]
    Face(#[from] TypefaceError),
    /// The assembled scene is larger than a backend accepts.
    #[error("the scene needs {bytes} bytes; a backend accepts {limit}")]
    SceneTooLarge {
        /// Bytes the scene needs.
        bytes: usize,
        /// The most a backend accepts.
        limit: usize,
    },
}

// The scene crate's error carries no `std::error::Error`, so it is told, not chained.
impl From<SceneError> for GlassError {
    fn from(refused: SceneError) -> Self {
        Self::Scene(refused)
    }
}
