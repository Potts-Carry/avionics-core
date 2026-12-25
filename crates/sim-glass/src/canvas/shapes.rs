// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Shapes, by where they are and what they are painted with.

use indicate_instrument_scene::{PaintMode, Rgba8};

use super::{Canvas, reach};
use crate::{Point, Rect, Theme, polar, pt};

/// Bands a shaded rectangle is painted in.
const SHADING_BANDS: u8 = 8;
/// Height of a band of a larger shaded area, pixels.
const BAND_PX: f32 = 7.0;
/// The same of the light on a button, which is stronger.
const GLOSS_BAND_PX: f32 = 2.0;
/// The most bands an area is shaded in.
const MOST_BANDS: u8 = 40;
/// Height of a band of the shine on a disc, pixels.
const SHINE_PX: f32 = 3.0;
/// Points that round one corner.
const CORNER_POINTS: usize = 4;

impl Canvas<'_> {
    /// Fills a rectangle.
    #[track_caller]
    pub fn fill(&mut self, r: Rect, colour: Rgba8) {
        if !self.finite("fill", sides(r)) {
            return;
        }
        self.set_fill(colour);
        self.write(|w| w.rect(PaintMode::Fill, r.x, r.y, r.w, r.h));
    }

    /// Outlines a rectangle, the line centred on its edge.
    #[track_caller]
    pub fn frame(&mut self, r: Rect, width: f32, colour: Rgba8) {
        if !self.finite("frame", sides(r).into_iter().chain([width])) {
            return;
        }
        self.set_stroke(colour, width);
        self.write(|w| w.rect(PaintMode::Stroke, r.x, r.y, r.w, r.h));
    }

    /// Fills a rectangle shaded from `top` to `bottom`.
    #[track_caller]
    pub fn shade(&mut self, r: Rect, top: Rgba8, bottom: Rgba8) {
        self.bands(r, BAND_PX, |t| Theme::mix(top, bottom, t));
    }

    /// The same with light from above that fades fast at first and then slowly.
    #[track_caller]
    pub fn gloss(&mut self, r: Rect, top: Rgba8, bottom: Rgba8) {
        self.bands(r, GLOSS_BAND_PX, |t| {
            Theme::mix(top, bottom, 1.0 - (1.0 - t).powi(2))
        });
    }

    /// Fills the upper part of a disc, as far down as `reach` of its height, with the same
    /// light from above: the shine on a round key.
    #[track_caller]
    pub fn shine(&mut self, centre: Point, radius: f32, reach: f32, [top, ground]: [Rgba8; 2]) {
        if !self.finite("shine", [centre.x, centre.y, radius, reach]) {
            return;
        }
        // Half the width of the disc `down` from its top.
        let half = |down: f32| (down * (2.0 * radius - down)).max(0.0).sqrt();
        let deep = 2.0 * radius * reach;
        let count = (deep / SHINE_PX).ceil().clamp(1.0, f32::from(MOST_BANDS)) as u8;
        for band in 0..count {
            let [from, to] = [band, band + 1].map(|at| deep * f32::from(at) / f32::from(count));
            let [upper, lower] = [half(from), half(to)];
            let y = centre.y - radius;
            let corners = [
                pt(centre.x - upper, y + from),
                pt(centre.x + upper, y + from),
                pt(centre.x + lower, y + to),
                pt(centre.x - lower, y + to),
            ];
            let faded = 1.0 - (1.0 - to / deep).powi(2);
            self.polygon(&corners, Theme::mix(top, ground, faded));
        }
    }

    #[track_caller]
    fn bands(&mut self, r: Rect, high: f32, colour: impl Fn(f32) -> Rgba8) {
        if !self.finite("shade", sides(r)) {
            return;
        }
        let count = (r.h / high).clamp(f32::from(SHADING_BANDS), f32::from(MOST_BANDS));
        let bands = count.floor();
        for band in 0..bands as u8 {
            let t = f32::from(band);
            let slice = Rect::new(r.x, r.y + r.h * t / bands, r.w, r.h / bands);
            self.fill(slice, colour(t / (bands - 1.0)));
        }
    }

    /// Draws a line.
    #[track_caller]
    pub fn line(&mut self, from: Point, to: Point, width: f32, colour: Rgba8) {
        if !self.finite("line", [from.x, from.y, to.x, to.y, width]) {
            return;
        }
        let Some([from, to]) = reach::line(from, to) else {
            return;
        };
        self.set_stroke(colour, width);
        self.write(|w| w.line(from.x, from.y, to.x, to.y));
    }

    /// Draws a line `width` wide with a darker edge, so it reads over a picture.
    #[track_caller]
    pub fn edged_line(&mut self, from: Point, to: Point, width: f32, colour: Rgba8) {
        self.line(from, to, width + 2.0, Theme::with_alpha(Theme::BLACK, 170));
        self.line(from, to, width, colour);
    }

    /// Draws a chain of lines.
    #[track_caller]
    pub fn path(&mut self, points: &[Point], width: f32, colour: Rgba8) {
        if !self.finite("path", flat(points).chain([width])) {
            return;
        }
        self.set_stroke(colour, width);
        if points.iter().copied().all(reach::reaches) {
            return self.chain(points);
        }
        for part in reach::path(points) {
            self.chain(&part);
        }
    }

    /// Draws a chain that is within reach in as many pieces as its length needs.
    fn chain(&mut self, points: &[Point]) {
        let mut rest = points;
        while rest.len() > 1 {
            let piece = rest.get(..reach::MOST_CORNERS).unwrap_or(rest);
            self.write(|w| w.polyline(&raw(piece)));
            // The next piece begins at the corner this one ends at.
            rest = rest.get(piece.len().saturating_sub(1)..).unwrap_or(&[]);
        }
    }

    /// Fills a polygon.
    #[track_caller]
    pub fn polygon(&mut self, points: &[Point], colour: Rgba8) {
        self.set_fill(colour);
        self.write_polygon(PaintMode::Fill, points);
    }

    /// Fills a polygon and draws its edge.
    #[track_caller]
    pub fn edged_polygon(&mut self, points: &[Point], fill: Rgba8, width: f32, edge: Rgba8) {
        if !self.finite("polygon", [width]) {
            return;
        }
        self.set_fill(fill);
        self.set_stroke(edge, width);
        self.write_polygon(PaintMode::FillStroke, points);
    }

    /// Draws a polygon's edge.
    #[track_caller]
    pub fn outline(&mut self, points: &[Point], width: f32, colour: Rgba8) {
        if !self.finite("outline", [width]) {
            return;
        }
        self.set_stroke(colour, width);
        self.write_polygon(PaintMode::Stroke, points);
    }

    /// Fills a disc.
    #[track_caller]
    pub fn disc(&mut self, centre: Point, radius: f32, colour: Rgba8) {
        if !self.finite("disc", [centre.x, centre.y, radius]) {
            return;
        }
        if let Some(corners) = reach::far_circle(centre, radius) {
            return self.polygon(&corners, colour);
        }
        self.set_fill(colour);
        self.write(|w| w.circle(PaintMode::Fill, centre.x, centre.y, radius));
    }

    /// Draws a circle.
    #[track_caller]
    pub fn ring(&mut self, centre: Point, radius: f32, width: f32, colour: Rgba8) {
        if !self.finite("ring", [centre.x, centre.y, radius, width]) {
            return;
        }
        if let Some(corners) = reach::far_circle(centre, radius) {
            return self.path(&corners, width, colour);
        }
        self.set_stroke(colour, width);
        self.write(|w| w.circle(PaintMode::Stroke, centre.x, centre.y, radius));
    }

    /// Draws an arc from `start` through `sweep`, both radians clockwise from straight up.
    #[track_caller]
    pub fn arc(
        &mut self,
        centre: Point,
        radius: f32,
        [start, sweep]: [f32; 2],
        width: f32,
        colour: Rgba8,
    ) {
        if !self.finite("arc", [centre.x, centre.y, radius, start, sweep, width]) {
            return;
        }
        self.set_stroke(colour, width);
        // The scene measures its angles clockwise from +x.
        let from_x = start - std::f32::consts::FRAC_PI_2;
        self.write(|w| w.arc(centre.x, centre.y, radius, from_x, sweep));
    }

    /// Fills a rectangle with rounded corners and draws its edge, either of them optional.
    #[track_caller]
    pub fn rounded(
        &mut self,
        r: Rect,
        radius: f32,
        fill: Option<Rgba8>,
        edge: Option<(f32, Rgba8)>,
    ) {
        if !self.finite("rounded", sides(r).into_iter().chain([radius])) {
            return;
        }
        let corners = rounded_corners(r, radius);
        match (fill, edge) {
            (Some(fill), Some((width, edge))) => self.edged_polygon(&corners, fill, width, edge),
            (Some(fill), None) => self.polygon(&corners, fill),
            (None, Some((width, edge))) => self.outline(&corners, width, edge),
            (None, None) => {}
        }
    }

    #[track_caller]
    fn write_polygon(&mut self, paint: PaintMode, points: &[Point]) {
        if !self.finite("polygon", flat(points)) {
            return;
        }
        let raw = if points.iter().copied().all(reach::reaches) {
            raw(&reach::fewer(points))
        } else {
            raw(&reach::fewer(&reach::polygon(points)))
        };
        if raw.len() > 2 {
            self.write(|w| w.polygon(paint, &raw));
        }
    }
}

/// Where a rectangle is and how large.
pub(super) const fn sides(r: Rect) -> [f32; 4] {
    [r.x, r.y, r.w, r.h]
}

fn flat(points: &[Point]) -> impl Iterator<Item = f32> {
    points.iter().flat_map(|p| [p.x, p.y])
}

fn raw(points: &[Point]) -> Vec<[f32; 2]> {
    points.iter().map(|p| [p.x, p.y]).collect()
}

fn rounded_corners(r: Rect, radius: f32) -> Vec<Point> {
    let radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let quarter = std::f32::consts::FRAC_PI_2;
    let centres = [
        crate::pt(r.right() - radius, r.y + radius),
        crate::pt(r.right() - radius, r.bottom() - radius),
        crate::pt(r.x + radius, r.bottom() - radius),
        crate::pt(r.x + radius, r.y + radius),
    ];
    centres
        .iter()
        .enumerate()
        .flat_map(|(corner, centre)| {
            (0..CORNER_POINTS).map(move |step| {
                let t = step as f32 / (CORNER_POINTS as f32 - 1.0);
                polar(*centre, radius, (corner as f32 + t) * quarter)
            })
        })
        .collect()
}
