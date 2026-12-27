// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
struct Place {
    across: vec4<f32>,
    down: vec4<f32>,
}

@group(0) @binding(0) var<uniform> place: Place;
@group(0) @binding(1) var ground: texture_2d<f32>;
@group(0) @binding(2) var smoothly: sampler;

struct Corner {
    @builtin(position) position: vec4<f32>,
    // Across and down the map, 0 to 1.
    @location(0) at: vec2<f32>,
}

// One triangle that covers the whole map.
@vertex
fn corner(@builtin(vertex_index) number: u32) -> Corner {
    let at = vec2<f32>(f32((number << 1u) & 2u), f32(number & 2u));
    var out: Corner;
    out.position = vec4<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
    out.at = at;
    return out;
}

@fragment
fn laid(in: Corner) -> @location(0) vec4<f32> {
    let point = vec3<f32>(in.at, 1.0);
    let there = vec2<f32>(dot(place.across.xyz, point), dot(place.down.xyz, point));
    let is_on_it = all(there >= vec2<f32>(0.0)) && all(there <= vec2<f32>(1.0));
    if !is_on_it {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(textureSampleLevel(ground, smoothly, there, 0.0).rgb, 1.0);
}
