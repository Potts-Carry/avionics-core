// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The way from the mouse to a place on the screen.

use super::{Corner, Mesh};

/// X-Plane has the reference point of an aircraft in feet.
const FOOT_M: f64 = 0.304_8;
/// So much may the window differ from the picture in it. With more, X-Plane draws on several
/// monitors, or something else than the whole window.
const SQUEEZED: f64 = 0.01;

/// How X-Plane draws the cockpit. Its matrices go down their columns, as OpenGL's do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// From the aircraft, metres from its centre of gravity, to the eye.
    pub aircraft: [f32; 16],
    /// From the eye to the window.
    pub projection: [f32; 16],
    /// The centre of gravity above and behind the aircraft's reference point, feet.
    pub centre_ft: [f32; 2],
    /// The window: left, top, right and bottom.
    pub window: [i32; 4],
}

/// Where the mouse is in a triangle, and how far away.
struct Met {
    picture: [f64; 2],
    depth: f64,
}

impl View {
    /// The place of the mouse in the window, from -1 to 1 to the right and up.
    fn pointed(&self, mouse: [i32; 2]) -> Option<[f64; 2]> {
        let [left, top, right, bottom] = self.window.map(f64::from);
        let [x, y] = mouse.map(f64::from);
        let [width, height] = [right - left, top - bottom];
        let [across, _, _, _, _, up, ..] = self.projection.map(f64::from);
        if width < 1.0 || height < 1.0 || across <= 0.0 || up == 0.0 {
            return None;
        }
        let squeezed = up.abs() / across / (width / height) - 1.0;
        // The picture may be upside down in memory, and is then turned when it is shown.
        let at = [
            (x - left) / width * 2.0 - 1.0,
            ((y - bottom) / height * 2.0 - 1.0) * up.signum(),
        ];
        (squeezed.abs() <= SQUEEZED && at.iter().all(|at| at.abs() <= 1.0)).then_some(at)
    }

    /// A place of the aircraft in the window: to the right and up, both times how far away it
    /// is, and that.
    fn drawn(&self, place: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = place;
        let [up, aft] = self.centre_ft.map(|feet| f64::from(feet) * FOOT_M);
        let eye = times(&self.aircraft, [x, y - up, z - aft, 1.0]);
        let [x, y, _, away] = times(&self.projection, eye);
        [x, y, away]
    }

    /// Where the mouse `at` meets a triangle in front of the eye.
    fn meets(&self, triangle: &[Corner; 3], at: [f64; 2]) -> Option<Met> {
        let corners = triangle.map(|corner| self.drawn(corner.place));
        let [x, y] = at;
        // How far each corner is beside the mouse. The weights with which both come to nothing
        // are at right angles to them.
        let beside = corners.map(|[right, _, away]| right - x * away);
        let above = corners.map(|[_, up, away]| up - y * away);
        let weights = cross(beside, above);
        let sum = weights.iter().sum::<f64>();
        // A triangle seen along its plane has no sum, and no weight is then a number.
        let weights = weights.map(|weight| weight / sum);
        let depth = blend(weights, corners.map(|[_, _, away]| away));
        let inside = weights.iter().all(|weight| *weight >= 0.0);
        let across = blend(
            weights,
            triangle.map(
                |Corner {
                     picture: [u, _], ..
                 }| u,
            ),
        );
        let up = blend(
            weights,
            triangle.map(
                |Corner {
                     picture: [_, v], ..
                 }| v,
            ),
        );
        (inside && depth > 0.0).then_some(Met {
            picture: [across, up],
            depth,
        })
    }
}

impl Mesh {
    /// The texel under the mouse on a picture of `size`, from its lower left corner. What of
    /// the cockpit is before the screen is not known.
    #[must_use]
    pub fn under_mouse(&self, view: &View, mouse: [i32; 2], size: [u16; 2]) -> Option<[i32; 2]> {
        let at = view.pointed(mouse)?;
        let met = self
            .0
            .iter()
            .filter_map(|triangle| view.meets(triangle, at));
        let met = met.min_by(|a, b| a.depth.total_cmp(&b.depth))?;
        let ([across, up], [width, height]) = (met.picture, size.map(f64::from));
        let texel = |part: f64, side: f64| (part * side).floor().clamp(0.0, side - 1.0) as i32;
        Some([texel(across, width), texel(up, height)])
    }
}

/// A matrix times a column.
fn times(matrix: &[f32; 16], column: [f64; 4]) -> [f64; 4] {
    let mut product = [0.0; 4];
    for (part, by) in matrix.as_chunks::<4>().0.iter().zip(column) {
        for (sum, number) in product.iter_mut().zip(part) {
            *sum += f64::from(*number) * by;
        }
    }
    product
}

fn cross([a, b, c]: [f64; 3], [d, e, f]: [f64; 3]) -> [f64; 3] {
    [b * f - c * e, c * d - a * f, a * e - b * d]
}

fn blend(weights: [f64; 3], values: [f64; 3]) -> f64 {
    weights
        .iter()
        .zip(values)
        .map(|(by, value)| by * value)
        .sum()
}
