// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whom the maps are owed to, on the map and in full.

use sim_glass::{
    CanvasBuffers, FaceId, GlassError, Keep, LayerId, MapView, Rect, Rgba8, SceneSlot, Text, pt,
};

/// One owner of the data that the maps are made of, for the page a deck begins with.
///
/// All of it is in letters that every text face of a display has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Credit {
    /// What the maps have from them.
    pub what: &'static str,
    /// Whom it is owed to, in the words they ask for.
    pub whom: &'static str,
    /// Where to read more, with the licence.
    pub address: &'static str,
}

const fn credit(what: &'static str, whom: &'static str, address: &'static str) -> Credit {
    Credit {
        what,
        whom,
        address,
    }
}

const TERRAIN: &str = "github.com/tilezen/joerd/blob/master/docs/attribution.md";

/// Everybody whose data is in the maps of open data.
pub(super) const CREDITS: [Credit; 15] = [
    credit(
        "Water, roads, borders, towns, airports",
        "(c) OpenStreetMap contributors, Open Database License (ODbL)",
        "openstreetmap.org/copyright",
    ),
    credit("Map tiles", "(c) OpenMapTiles", "openmaptiles.org"),
    credit("Map tile server", "OpenFreeMap", "openfreemap.org"),
    credit("Terrain tiles", "Mapzen", TERRAIN),
    credit(
        "Terrain: Arctic",
        "ArcticDEM: DigitalGlobe, Inc., imagery, funded under National Science Foundation awards \
         1043681, 1559691 and 1542736",
        TERRAIN,
    ),
    credit(
        "Terrain: Australia",
        "(c) Commonwealth of Australia (Geoscience Australia) 2017",
        TERRAIN,
    ),
    credit(
        "Terrain: Austria",
        "(c) offene Daten Oesterreichs - Digitales Gelaendemodell (DGM) Oesterreich",
        TERRAIN,
    ),
    credit(
        "Terrain: Canada",
        "Contains information licensed under the Open Government Licence - Canada",
        TERRAIN,
    ),
    credit(
        "Terrain: Europe",
        "Produced using Copernicus data and information funded by the European Union - EU-DEM \
         layers",
        TERRAIN,
    ),
    credit(
        "Terrain: the world, ETOPO1",
        "U.S. National Oceanic and Atmospheric Administration",
        TERRAIN,
    ),
    credit(
        "Terrain: Mexico",
        "INEGI, Continental relief, 2016",
        TERRAIN,
    ),
    credit(
        "Terrain: New Zealand",
        "Copyright 2011 Crown copyright (c) Land Information New Zealand and the New Zealand \
         Government (All rights reserved)",
        TERRAIN,
    ),
    credit("Terrain: Norway", "(c) Kartverket", TERRAIN),
    credit(
        "Terrain: United Kingdom",
        "(c) Environment Agency copyright and/or database right 2015. All rights reserved",
        TERRAIN,
    ),
    credit(
        "Terrain: United States 3DEP, and the world, GMTED2010 and SRTM",
        "Courtesy of the U.S. Geological Survey",
        TERRAIN,
    ),
];

/// A corner of a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// Up and left.
    UpperLeft,
    /// Up and right.
    UpperRight,
    /// Down and left.
    LowerLeft,
    /// Down and right.
    LowerRight,
}

/// Where the credit of a map goes. Its owners ask for it in a corner of the map, legibly, so
/// ground without room for it is not shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CreditPlace<'a> {
    /// The name of the [`MapView`].
    pub id: &'a str,
    /// The part of the screen in which the map is really seen, pixels: without what the deck lays
    /// over its edges.
    pub seen: Rect,
    /// The corner of it that the deck leaves free.
    pub corner: Corner,
}

/// Those a map has to name, each after the sign of copyright.
const NAMES: [&str; 2] = ["OpenMapTiles", "OpenStreetMap contributors"];
/// Height of the capitals, pixels.
const CAP: f32 = 8.0;
/// Radius of the ring of the sign, and the height of the letter in it.
const RING: f32 = 6.0;
const IN_RING: f32 = 5.0;
/// From the left of the sign to the name.
const SIGN: f32 = 2.0 * RING + 4.0;
/// Between two names on a line, between two lines, and round it all.
const BETWEEN: f32 = 8.0;
const LINE: f32 = 15.0;
const AROUND: f32 = 4.0;

const WHITE: Rgba8 = Rgba8::rgb(255, 255, 255);
const PLATE: Rgba8 = Rgba8::rgba(0, 0, 0, 160);

const NAME: Text = Text::new(FaceId::Regular, CAP, WHITE).left();
const LETTER: Text = Text::new(FaceId::Bold, IN_RING, WHITE);

/// Where the credit stands: the plate below it, and whether both names are on one line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Plate {
    rect: Rect,
    on_one_line: bool,
}

impl Plate {
    /// In the `corner` of `seen`, if names of these `widths` fit there.
    fn new(seen: Rect, corner: Corner, widths: [f32; 2]) -> Option<Self> {
        let [first, second] = widths.map(|width| SIGN + width);
        let one = [first + BETWEEN + second, LINE];
        let two = [first.max(second), 2.0 * LINE];
        let fitting = |size: [f32; 2]| {
            let [w, h] = size.map(|side| side + 2.0 * AROUND);
            (w <= seen.w && h <= seen.h).then_some([w, h])
        };
        let on_one = fitting(one);
        let [w, h] = on_one.or_else(|| fitting(two))?;
        let (left, top) = (seen.x, seen.y);
        let (right, low) = (seen.right() - w, seen.bottom() - h);
        let (x, y) = match corner {
            Corner::UpperLeft => (left, top),
            Corner::UpperRight => (right, top),
            Corner::LowerLeft => (left, low),
            Corner::LowerRight => (right, low),
        };
        Some(Self {
            rect: Rect::new(x, y, w, h),
            on_one_line: on_one.is_some(),
        })
    }

    fn is_within(&self, map: Rect) -> bool {
        let Rect { x, y, .. } = self.rect;
        let low_right = self.rect.right() <= map.right() && self.rect.bottom() <= map.bottom();
        x >= map.x && y >= map.y && low_right
    }
}

/// Letters the credits of maps.
pub(super) struct Letterer {
    canvas: CanvasBuffers,
}

impl Letterer {
    pub(super) const fn new(canvas: CanvasBuffers) -> Self {
        Self { canvas }
    }

    fn widths(&self) -> Option<[f32; 2]> {
        let faces = self.canvas.faces();
        let [first, second] = NAMES.map(|name| faces.width(NAME.face, NAME.size, name).ok());
        Some([first?, second?])
    }

    /// Where the credit of `view` goes, if there is a place with room for it on the map.
    pub(super) fn place(&self, view: &MapView, places: &[CreditPlace<'_>]) -> Option<Plate> {
        let place = places.iter().find(|place| place.id == view.id)?;
        let plate = Plate::new(place.seen, place.corner, self.widths()?)?;
        plate.is_within(view.rect).then_some(plate)
    }

    /// The scene with a credit at each of `plates`, on a screen of `size` pixels.
    pub(super) fn scene(
        &mut self,
        size: [u32; 2],
        plates: &[Plate],
    ) -> Result<SceneSlot, GlassError> {
        let widths = self.widths().unwrap_or_default();
        let scene = self.canvas.scene(|canvas| {
            canvas.layer(LayerId::Annunciation);
            for Plate { rect, on_one_line } in plates {
                canvas.fill(*rect, PLATE);
                let mut at = pt(rect.x + AROUND, rect.y + AROUND + LINE / 2.0);
                for (name, width) in NAMES.into_iter().zip(widths) {
                    let ring = pt(at.x + RING, at.y);
                    canvas.ring(ring, RING - 0.5, 1.0, WHITE);
                    canvas.text(ring, LETTER, "C");
                    canvas.text(pt(at.x + SIGN, at.y), NAME, name);
                    if *on_one_line {
                        at.x += SIGN + width + BETWEEN;
                    } else {
                        at.y += LINE;
                    }
                }
            }
        })?;
        let [w, h] = size.map(|side| side as f32);
        Ok(SceneSlot {
            rect: Rect::new(0.0, 0.0, w, h),
            scene,
            keep: Keep::Always,
        })
    }
}

#[cfg(test)]
mod tests;
