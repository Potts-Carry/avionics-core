// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The line of a leg while an aircraft is still on its way onto it.

use serde::{Deserialize, Serialize};

use crate::earth::LatLon;

use super::corner::Shape;
use super::pen::Pen;
use super::{Flown, Located, Segment};

/// The line of a leg that is come to along another way first.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Joining {
    /// A piece of that line, without a length: the line goes on at both sides of it.
    pub line: Segment,
    /// So many pieces of the leg are flown before that line.
    pub pieces: usize,
}

impl Joining {
    /// Onto `line`, once `pen` has drawn the way there behind `before` pieces. None where it was
    /// there already.
    pub(super) fn onto(line: &Shape, before: usize, pen: &Pen) -> Option<Self> {
        let pieces = pen.segments.len();
        (pieces > before).then(|| Self::with(line, pieces))
    }

    /// Onto `line` behind so many pieces.
    pub(super) const fn with(line: &Shape, pieces: usize) -> Self {
        let line = match *line {
            Shape::Line {
                through,
                course_deg,
            } => Segment::Line {
                from: through,
                course_deg,
                length_nm: 0.0,
            },
            Shape::Arc {
                centre,
                radius_nm,
                turn,
            } => Segment::Arc {
                centre,
                radius_nm,
                turn,
                from_deg: 0.0,
                sweep_deg: 0.0,
            },
        };
        Self { line, pieces }
    }
}

impl Flown {
    /// Where an aircraft at `at` is about the line of the leg while it is still on its way onto
    /// that line: [`Self::located`] tells of that way. How far it is along the line says nothing.
    /// None once it flies along the line, in the turn from one leg to the next, and on a leg
    /// without a line of its own.
    #[must_use]
    pub fn line_ahead(&self, at: LatLon) -> Option<Located> {
        let joining = self.row().joining?;
        let is_in_corner = self.is_turned_onto() && self.piece == 0;
        let is_ahead = self.piece < joining.pieces && !is_in_corner;
        is_ahead.then(|| joining.line.locate(at))
    }
}
