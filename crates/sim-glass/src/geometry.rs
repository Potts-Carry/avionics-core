// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Points and rectangles in screen pixels, x right and y down.

use serde::{Deserialize, Serialize};

/// A point, pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// Right of the origin.
    pub x: f32,
    /// Below the origin.
    pub y: f32,
}

/// A point at (`x`, `y`).
#[must_use]
pub const fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// The point `radius` from `centre` at `angle_rad`, clockwise from straight up.
#[must_use]
pub fn polar(centre: Point, radius: f32, angle_rad: f32) -> Point {
    pt(
        centre.x + radius * angle_rad.sin(),
        centre.y - radius * angle_rad.cos(),
    )
}

/// An axis-aligned rectangle, pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

impl Rect {
    /// The rectangle with its top-left corner at (`x`, `y`).
    #[must_use]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// The rectangle of size `w` by `h` centred on `centre`.
    #[must_use]
    pub fn centred(centre: Point, w: f32, h: f32) -> Self {
        Self::new(centre.x - w / 2.0, centre.y - h / 2.0, w, h)
    }

    /// The part that begins at `at`, from the top-left corner, and is as large as `size`.
    #[must_use]
    pub fn part(&self, at: [f32; 2], size: [f32; 2]) -> Self {
        let ([x, y], [w, h]) = (at, size);
        Self::new(self.x + x, self.y + y, w, h)
    }

    /// Right edge.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// Bottom edge.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Centre.
    #[must_use]
    pub fn centre(&self) -> Point {
        pt(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Whether `p` lies inside; the right and bottom edges do not.
    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// This rectangle with every side moved inward by `by`; outward when negative.
    #[must_use]
    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            (self.w - 2.0 * by).max(0.0),
            (self.h - 2.0 * by).max(0.0),
        )
    }

    /// The top `height` of this rectangle, and what is left below it.
    #[must_use]
    pub fn split_top(&self, height: f32) -> (Self, Self) {
        let h = height.clamp(0.0, self.h);
        (
            Self::new(self.x, self.y, self.w, h),
            Self::new(self.x, self.y + h, self.w, self.h - h),
        )
    }

    /// What is left above the bottom `height` of this rectangle, and that bottom.
    #[must_use]
    pub fn split_bottom(&self, height: f32) -> (Self, Self) {
        self.split_top((self.h - height).max(0.0))
    }

    /// The left `width` of this rectangle, and what is left beside it.
    #[must_use]
    pub fn split_left(&self, width: f32) -> (Self, Self) {
        let w = width.clamp(0.0, self.w);
        (
            Self::new(self.x, self.y, w, self.h),
            Self::new(self.x + w, self.y, self.w - w, self.h),
        )
    }

    /// What of this rectangle lies round `opening`: above it, below it and at its sides.
    #[must_use]
    pub fn around(&self, opening: Self) -> [Self; 4] {
        let (above, rest) = self.split_top(opening.y - self.y);
        let (beside, below) = rest.split_top(opening.bottom() - rest.y);
        let (left, rest) = beside.split_left(opening.x - beside.x);
        let right = rest.split_left(opening.right() - rest.x).1;
        [above, below, left, right]
    }

    /// Cell (`column`, `row`) of a `columns` by `rows` grid over this rectangle, with
    /// `gap` between neighbours.
    #[must_use]
    pub fn cell(&self, [columns, rows]: [usize; 2], [column, row]: [usize; 2], gap: f32) -> Self {
        let columns = columns.max(1) as f32;
        let rows = rows.max(1) as f32;
        let w = (self.w - gap * (columns - 1.0)) / columns;
        let h = (self.h - gap * (rows - 1.0)) / rows;
        Self::new(
            self.x + column as f32 * (w + gap),
            self.y + row as f32 * (h + gap),
            w,
            h,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lies_round_an_opening_is_the_rest() {
        let whole = Rect::new(10.0, 20.0, 100.0, 50.0);
        let opening = Rect::new(30.0, 25.0, 60.0, 20.0);
        let parts = whole.around(opening);
        let area = |rect: &Rect| rect.w * rect.h;
        let rest: f32 = parts.iter().map(area).sum();
        assert!((rest + area(&opening) - area(&whole)).abs() < 1e-3);
        for (x, y) in [(60.0, 22.0), (60.0, 60.0), (15.0, 35.0), (100.0, 35.0)] {
            let over = parts.iter().filter(|part| part.contains(pt(x, y)));
            assert_eq!(over.count(), 1, "{x} {y}");
        }
        assert!(parts.iter().all(|part| !part.contains(opening.centre())));
    }

    #[test]
    fn cells_tile_the_rectangle_with_their_gaps() {
        let grid = Rect::new(10.0, 20.0, 100.0, 50.0);
        let last = grid.cell([3, 2], [2, 1], 5.0);
        assert!((last.right() - grid.right()).abs() < 1e-4);
        assert!((last.bottom() - grid.bottom()).abs() < 1e-4);
    }

    #[test]
    fn a_point_on_the_right_edge_belongs_to_the_neighbour() {
        let (left, right) = Rect::new(0.0, 0.0, 10.0, 10.0).split_left(5.0);
        assert!(!left.contains(pt(5.0, 1.0)));
        assert!(right.contains(pt(5.0, 1.0)));
    }
}
