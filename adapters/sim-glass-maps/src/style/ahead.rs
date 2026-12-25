// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The terrain through the windscreen.

use serde_json::{Value, json};
use sim_glass::{Rgba8, Theme};

use super::{Layer, TERRAIN, airport, class_in, ground_sources};
use crate::{MapSources, palette};

/// Where the sky has its dark colour, as a part of half the height of the picture. The engine
/// goes there ever more slowly, the attitude indicator evenly and to a nearer end: with this
/// the two skies differ least.
const SKY_BLEND: f64 = 0.7;

fn hex(Rgba8 { r, g, b, .. }: Rgba8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The style of the terrain ahead: the ground coloured by height with its water and
/// runways, under the sky of the attitude indicator. The engine shades the slopes itself.
pub(super) fn document(sources: &MapSources, vectors: bool) -> Value {
    let vectors = vectors && sources.endpoints.vector_tilejson.is_some();
    let mut layers = vec![
        json!({
            "id": "ground", "type": "background",
            "paint": { "background-color": palette::LOWLAND_AHEAD }
        }),
        json!({
            "id": "heights", "type": "color-relief", "source": TERRAIN,
            "paint": { "color-relief-color": palette::heights_ahead() }
        }),
    ];
    if vectors {
        layers.push(Layer::fill("water", "water", palette::WATER_AHEAD).shown(true));
        layers.push(
            Layer::line(
                "rivers",
                "waterway",
                palette::WATER_AHEAD,
                &[(9.0, 0.8), (13.0, 2.0), (16.0, 6.0)],
            )
            .only(class_in(&["river", "canal"]))
            .past_zoom(9.0)
            .shown(true),
        );
        layers.extend(airport::ahead());
    }
    json!({
        "version": 8,
        "name": "glass terrain ahead",
        "projection": { "type": "vertical-perspective" },
        "sources": ground_sources(sources, vectors),
        "terrain": { "source": TERRAIN, "exaggeration": 1.0 },
        "sky": {
            "sky-color": hex(Theme::SKY_HIGH),
            "horizon-color": hex(Theme::SKY_LOW),
            "sky-horizon-blend": SKY_BLEND
        },
        "layers": layers,
    })
}
