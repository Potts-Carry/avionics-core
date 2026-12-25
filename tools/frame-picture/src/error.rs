// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What stops the program.
use std::path::PathBuf;

use sim_glass_view::GlassViewError;
use sim_render::RenderError;

/// Why no picture was written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The command line is incomplete or wrong.
    #[error("{0}")]
    Usage(String),
    /// A file could not be read or written.
    #[error("{}", path.display())]
    Io {
        /// The path.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The file is cut off, or is no frame.
    #[error("{}: no whole frame of this revision", path.display())]
    NoFrame {
        /// The file.
        path: PathBuf,
        /// What was missing.
        source: postcard::Error,
    },
    /// The file goes on after the frame, so it was not written by this revision.
    #[error("{}: {count} bytes are left after the frame", path.display())]
    Leftover {
        /// The file.
        path: PathBuf,
        /// How many.
        count: usize,
    },
    /// There is nothing to draw with. Nothing stands in for it: a picture that was not drawn
    /// must not look like one that was not needed.
    #[error("no graphics device to draw with")]
    NoDevice(#[source] Box<RenderError>),
    /// The faces of letters could not be read.
    #[error("the faces of letters cannot be read: {0}")]
    Faces(String),
    /// The frame could not be drawn, or has a map in it.
    #[error("{}", path.display())]
    Draw {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: Box<GlassViewError>,
    },
    /// The graphics device reported an error while it drew, so the picture may be wrong.
    #[error("{}: the graphics device failed", path.display())]
    Device {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: Box<RenderError>,
    },
    /// The picture could not be written as a PNG.
    #[error("{}", path.display())]
    Png {
        /// The picture.
        path: PathBuf,
        /// The cause.
        source: png::EncodingError,
    },
}

impl Error {
    /// Wraps an I/O failure with the path it happened on.
    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
