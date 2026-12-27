// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The signs and dots a map from above draws by name: the shields of the highways and the
//! marks of the towns. They are drawn here, so that no server has to be asked for them.

use sim_maplibre::MapStyle;
use sim_maplibre::maplibre::style::StyleImage;

/// Pixels of an image for each pixel of the map, so that it is sharp on a fine screen.
const FINENESS: u32 = 2;
/// Samples to a side of a pixel, for smooth edges.
const SAMPLES: u32 = 4;

const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [20, 20, 22];
/// The deep blue of an interstate.
const BLUE: [u8; 3] = [0, 0, 160];
const BAND: [u8; 3] = [128, 136, 144];
const DOT: [u8; 3] = [84, 84, 86];

/// The kinds of numbered road, each with a shield of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Road {
    Interstate,
    Us,
    State,
    National,
}

impl Road {
    pub(super) const ALL: [Self; 4] = [Self::Interstate, Self::Us, Self::State, Self::National];

    /// The name its images begin with.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Interstate => "interstate",
            Self::Us => "us-highway",
            Self::State => "state-highway",
            Self::National => "national-highway",
        }
    }

    /// Whether a place of its shield, from -1 to 1 across and down, lies inside.
    fn holds(self, [x, y]: [f32; 2], half: [f32; 2]) -> bool {
        const INTERSTATE: [[f32; 2]; 9] = [
            [0.0, -0.9],
            [0.34, -0.8],
            [0.66, -1.0],
            [1.0, -0.5],
            [0.96, 0.1],
            [0.76, 0.5],
            [0.4, 0.82],
            [0.0, 1.0],
            [0.0, 1.0],
        ];
        const US: [[f32; 2]; 9] = [
            [0.0, -1.0],
            [0.36, -0.84],
            [0.72, -1.0],
            [1.0, -0.62],
            [0.8, -0.16],
            [0.98, 0.32],
            [0.78, 0.7],
            [0.3, 0.8],
            [0.0, 1.0],
        ];
        match self {
            Self::Interstate => within(&INTERSTATE, [x.abs(), y]),
            Self::Us => within(&US, [x.abs(), y]),
            Self::State => rounded([x, y], half, half[1]),
            Self::National => rounded([x, y], half, half[1] * 0.45),
        }
    }
}

/// Whether a place lies in the right half of a shield, given by its edge from top to foot.
fn within(edge: &[[f32; 2]], [x, y]: [f32; 2]) -> bool {
    let sides = edge.iter().zip(edge.iter().skip(1));
    let crossed = sides.filter(|([ax, ay], [bx, by])| {
        (*ay > y) != (*by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax)
    });
    // The middle line closes the half and is never crossed from the right of it.
    crossed.count() % 2 == 1
}

/// Whether a place lies in a box of half sides `half` with corners of `radius`.
fn rounded([x, y]: [f32; 2], [w, h]: [f32; 2], radius: f32) -> bool {
    let out = [x.abs() * w - (w - radius), y.abs() * h - (h - radius)].map(|by| by.max(0.0));
    let [dx, dy] = out;
    x.abs() <= 1.0 && y.abs() <= 1.0 && dx.hypot(dy) <= radius
}

/// An image `width` by `height` map pixels, coloured by `colour_at` a place given in map
/// pixels from its middle.
fn image([width, height]: [u32; 2], colour_at: impl Fn([f32; 2]) -> Option<[u8; 3]>) -> StyleImage {
    let [columns, rows] = [width, height].map(|side| side * FINENESS);
    let step = 1.0 / (FINENESS * SAMPLES) as f32;
    let middle = [width, height].map(|side| side as f32 / 2.0);
    let mut data = Vec::with_capacity((columns * rows * 4) as usize);
    for row in 0..rows {
        for column in 0..columns {
            let samples = (0..SAMPLES * SAMPLES).filter_map(|sample| {
                let at = [
                    column * SAMPLES + sample % SAMPLES,
                    row * SAMPLES + sample / SAMPLES,
                ];
                let [x, y] = at.map(|at| (at as f32 + 0.5) * step);
                colour_at([x - middle[0], y - middle[1]])
            });
            let (sum, count) = samples.fold(([0_u32; 3], 0_u32), |(sum, count), colour| {
                let [r, g, b] = sum;
                let [dr, dg, db] = colour.map(u32::from);
                ([r + dr, g + dg, b + db], count.wrapping_add(1))
            });
            let mean = sum.map(|part| (part / count.max(1)) as u8);
            data.extend(mean);
            data.push((count * 255 / (SAMPLES * SAMPLES)) as u8);
        }
    }
    StyleImage {
        width: columns,
        height: rows,
        data,
        pixel_ratio: FINENESS as f32,
        sdf: false,
    }
}

/// The shield of a `road` for a number of two figures, or a `wide` one for more.
fn shield(road: Road, wide: bool) -> StyleImage {
    const HEIGHT: u32 = 20;
    const EDGE: f32 = 1.2;
    let width = match (road, wide) {
        (Road::Interstate | Road::Us, false) => 22,
        (Road::Interstate | Road::Us, true) => 28,
        (_, false) => 26,
        (_, true) => 32,
    };
    let height = match road {
        Road::Interstate | Road::Us => HEIGHT,
        Road::State | Road::National => 15,
    };
    let half = [width, height].map(|side| side as f32 / 2.0);
    let inner = half.map(|side| side - EDGE);
    image([width, height], |[x, y]| {
        let inside = |half: [f32; 2]| road.holds([x / half[0], y / half[1]], half);
        if !inside(half) {
            return None;
        }
        let (edge, body) = match road {
            Road::Interstate if y < -half[1] * 0.42 => (BLACK, BAND),
            Road::Interstate => (BLACK, BLUE),
            Road::Us | Road::State | Road::National => (BLACK, WHITE),
        };
        Some(if inside(inner) { body } else { edge })
    })
}

/// The dots of a small, a medium and a large town, with their radii.
pub(super) const DOTS: [(&str, f32); 3] = [
    ("small-town", 3.2),
    ("medium-town", 4.8),
    ("large-town", 6.4),
];

fn dot(radius: f32) -> StyleImage {
    const EDGE: f32 = 1.0;
    let side = (radius + EDGE).ceil() as u32 * 2;
    image([side, side], |[x, y]| {
        let off = x.hypot(y);
        (off <= radius + EDGE).then_some(if off <= radius { DOT } else { BLACK })
    })
}

/// Gives `style` every image its layers name.
pub(super) fn add_to(style: &mut MapStyle) {
    for road in Road::ALL {
        for (size, wide) in [("narrow", false), ("wide", true)] {
            let name = format!("{}-{size}", road.name());
            style.add_image(&name, shield(road, wide));
        }
    }
    for (name, radius) in DOTS {
        style.add_image(name, dot(radius));
    }
}
