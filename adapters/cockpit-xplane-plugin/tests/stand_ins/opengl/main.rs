// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Stands in for `opengl32.dll`, for the test that loads the plugin without X-Plane.
//!
//! It draws nothing. It knows of a rectangle whether X-Plane 12 would show it: only if its
//! corners go clockwise and no sampler is bound, since X-Plane leaves out the backs of things and
//! has a sampler of its own bound when a plugin draws.

#![cfg(windows)]
#![allow(unsafe_code, reason = "a C library, as the one it stands in for")]
#![allow(
    non_snake_case,
    clippy::undocumented_unsafe_blocks,
    clippy::multiple_unsafe_ops_per_block,
    reason = "the names and the rules are those of OpenGL"
)]

mod sharing;

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The sampler X-Plane has bound.
const THEIRS: c_uint = 5;
const SAMPLER_BINDING: c_uint = 0x8919;
const UNPACK_BUFFER_BINDING: c_uint = 0x88EF;

struct Drawing {
    /// Whether it takes pixels from a buffer of its own.
    has_buffer: bool,
    /// How often it was asked for that buffer, which is once for each picture.
    asked: c_int,
    /// The width of each picture that came into a texture, and its first byte. Of one width only the
    /// last is kept.
    shades: Vec<(c_int, u8)>,
    sampler: c_uint,
    corners: Vec<[f32; 2]>,
    shown: bool,
    /// Whether it has all that a shared picture needs.
    shares: bool,
    /// Whether the graphics processor is done with everything.
    idle: bool,
    /// What was made so far, for their numbers.
    made: usize,
    /// What was asked about shared textures, in its order.
    events: String,
}

static DRAWING: Mutex<Drawing> = Mutex::new(Drawing {
    has_buffer: false,
    asked: 0,
    shades: Vec::new(),
    sampler: THEIRS,
    corners: Vec::new(),
    shown: false,
    shares: false,
    idle: true,
    made: 0,
    events: String::new(),
});

fn drawing() -> MutexGuard<'static, Drawing> {
    DRAWING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Twice the area within `corners`, negative if they go clockwise with `y` upward.
fn area(corners: &[[f32; 2]]) -> f32 {
    let next = corners.iter().cycle().skip(1);
    let sides = corners.iter().zip(next);
    sides.map(|([x, y], [u, v])| x * v - u * y).sum()
}

/// Whether the rectangle drawn last would be seen, and X-Plane's sampler is bound again. It
/// forgets the rectangle.
#[unsafe(no_mangle)]
extern "C" fn stand_in_shown() -> c_int {
    let mut drawing = drawing();
    let shown = std::mem::take(&mut drawing.shown);
    c_int::from(shown && drawing.sampler == THEIRS)
}

extern "system" fn bind_sampler(_unit: c_uint, sampler: c_uint) {
    drawing().sampler = sampler;
}

#[unsafe(no_mangle)]
unsafe extern "system" fn wglGetProcAddress(name: *const c_char) -> *mut c_void {
    let name = unsafe { CStr::from_ptr(name) };
    if name == c"glBindSampler" {
        return bind_sampler as *mut c_void;
    }
    sharing::function(name).unwrap_or(null_mut())
}

#[unsafe(no_mangle)]
extern "system" fn wglGetCurrentContext() -> *mut c_void {
    std::ptr::without_provenance_mut(1)
}

#[unsafe(no_mangle)]
unsafe extern "system" fn glGetIntegerv(what: c_uint, into: *mut c_int) {
    match what {
        SAMPLER_BINDING => unsafe { *into = drawing().sampler.cast_signed() },
        UNPACK_BUFFER_BINDING => {
            let mut drawing = drawing();
            drawing.asked = drawing.asked.saturating_add(1);
            unsafe { *into = c_int::from(drawing.has_buffer) }
        }
        _ => {}
    }
}

#[unsafe(no_mangle)]
extern "system" fn glBegin(_mode: c_uint) {
    drawing().corners.clear();
}

#[unsafe(no_mangle)]
extern "system" fn glVertex2f(x: f32, y: f32) {
    drawing().corners.push([x, y]);
}

#[unsafe(no_mangle)]
extern "system" fn glEnd() {
    let mut drawing = drawing();
    drawing.shown = drawing.sampler == 0 && area(&drawing.corners) < 0.0;
    if drawing.shares {
        drawing.events.push_str("draw; ");
    }
}

#[unsafe(no_mangle)]
extern "system" fn glTexCoord2f(_s: f32, _t: f32) {}

#[unsafe(no_mangle)]
extern "system" fn glColor4f(_red: f32, _green: f32, _blue: f32, _alpha: f32) {}

#[unsafe(no_mangle)]
extern "system" fn glPushClientAttrib(_mask: c_uint) {}

#[unsafe(no_mangle)]
extern "system" fn glPopClientAttrib() {}

#[unsafe(no_mangle)]
extern "system" fn glPixelStorei(_what: c_uint, _value: c_int) {}

#[unsafe(no_mangle)]
extern "system" fn glTexParameteri(_target: c_uint, _what: c_uint, _value: c_int) {}

#[unsafe(no_mangle)]
extern "system" fn glDeleteTextures(_count: c_int, _numbers: *const c_uint) {
    let mut drawing = drawing();
    if drawing.shares {
        drawing.events.push_str("no texture; ");
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn glTexImage2D(
    _target: c_uint,
    _level: c_int,
    _internal: c_int,
    width: c_int,
    _height: c_int,
    _border: c_int,
    _format: c_uint,
    _kind: c_uint,
    pixels: *const c_void,
) {
    keep(width, unsafe { *pixels.cast::<u8>() });
}

#[unsafe(no_mangle)]
unsafe extern "system" fn glTexSubImage2D(
    _target: c_uint,
    _level: c_int,
    _x: c_int,
    _y: c_int,
    width: c_int,
    _height: c_int,
    _format: c_uint,
    _kind: c_uint,
    pixels: *const c_void,
) {
    keep(width, unsafe { *pixels.cast::<u8>() });
}

fn keep(width: c_int, shade: u8) {
    let shades = &mut drawing().shades;
    shades.retain(|(kept, _)| *kept != width);
    shades.push((width, shade));
}

/// The first byte of the last picture of this width that came into a texture, or -1.
#[unsafe(no_mangle)]
extern "C" fn stand_in_shade(width: c_int) -> c_int {
    let drawing = drawing();
    let mut shades = drawing.shades.iter();
    let last = shades.find(|(kept, _)| *kept == width);
    last.map_or(-1, |(_, shade)| c_int::from(*shade))
}

/// Has it take pixels from a buffer of its own, or from memory.
#[unsafe(no_mangle)]
extern "C" fn stand_in_buffer(has_buffer: c_int) {
    drawing().has_buffer = has_buffer != 0;
}

/// How many pictures were to be put in a texture so far.
#[unsafe(no_mangle)]
extern "C" fn stand_in_pictures() -> c_int {
    drawing().asked
}
