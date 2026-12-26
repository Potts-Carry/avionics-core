// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The picture as a texture of OpenGL, which X-Plane gives plugins to draw with.

#![allow(unsafe_code, reason = "OpenGL is a C library")]

use std::ffi::{CStr, c_char, c_float, c_int, c_uint, c_void};

use cockpit_screen::Image;

use crate::sim::Sim;

const TEXTURE_2D: c_uint = 0x0DE1;
const RGBA: c_uint = 0x1908;
const RGBA8: c_int = 0x8058;
const UNSIGNED_BYTE: c_uint = 0x1401;
const MIN_FILTER: c_uint = 0x2801;
const MAG_FILTER: c_uint = 0x2800;
const WRAP_S: c_uint = 0x2802;
const WRAP_T: c_uint = 0x2803;
const LINEAR: c_int = 0x2601;
const CLAMP_TO_EDGE: c_int = 0x812F;
const VIEWPORT: c_uint = 0x0BA2;
const UNPACK_BUFFER_BINDING: c_uint = 0x88EF;
const CLIENT_PIXEL_STORE: c_uint = 0x0001;
const UNPACK_ROW_LENGTH: c_uint = 0x0CF2;
const UNPACK_SKIP_ROWS: c_uint = 0x0CF3;
const UNPACK_SKIP_PIXELS: c_uint = 0x0CF4;
const UNPACK_ALIGNMENT: c_uint = 0x0CF5;
const QUADS: c_uint = 0x0007;
const SAMPLER_BINDING: c_uint = 0x8919;
#[link(name = "opengl32", kind = "raw-dylib")]
unsafe extern "system" {
    fn wglGetCurrentContext() -> *mut c_void;
    fn wglGetProcAddress(name: *const c_char) -> *mut c_void;
    fn glGetIntegerv(what: c_uint, into: *mut c_int);
    fn glPushClientAttrib(mask: c_uint);
    fn glPopClientAttrib();
    fn glPixelStorei(what: c_uint, value: c_int);
    fn glTexParameteri(target: c_uint, what: c_uint, value: c_int);
    fn glTexImage2D(
        target: c_uint,
        level: c_int,
        internal: c_int,
        width: c_int,
        height: c_int,
        border: c_int,
        format: c_uint,
        kind: c_uint,
        pixels: *const c_void,
    );
    fn glTexSubImage2D(
        target: c_uint,
        level: c_int,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        format: c_uint,
        kind: c_uint,
        pixels: *const c_void,
    );
    fn glDeleteTextures(count: c_int, numbers: *const c_uint);
    fn glColor4f(red: c_float, green: c_float, blue: c_float, alpha: c_float);
    fn glBegin(mode: c_uint);
    fn glTexCoord2f(s: c_float, t: c_float);
    fn glVertex2f(x: c_float, y: c_float);
    fn glEnd();
}

/// OpenGL's `glBindSampler`, which `opengl32.dll` does not have by name.
type BindSampler = unsafe extern "system" fn(c_uint, c_uint);

/// The texture with the picture.
#[derive(Debug)]
pub(crate) struct Texture {
    sim: Sim,
    number: c_int,
    /// The size it has room for, once a picture has been in it.
    size: Option<[u16; 2]>,
    /// What binds a sampler, if this OpenGL has samplers.
    bind_sampler: Option<BindSampler>,
}

impl Texture {
    /// A texture without a picture.
    pub(crate) fn new(sim: Sim) -> Self {
        Self {
            sim,
            number: sim.texture_number(),
            size: None,
            bind_sampler: None,
        }
    }

    /// Puts `picture` in it. This is for a draw callback only. It says whether it could: not
    /// while OpenGL is told to take pixels from a buffer of its own instead of from memory.
    pub(crate) fn fill(&mut self, picture: &Image) -> bool {
        let size = picture.size();
        let [width, height] = size.map(usize::from);
        if self.number == 0 || picture.rgba().len() != width * height * 4 {
            return false;
        }
        if integer::<1>(UNPACK_BUFFER_BINDING) != [0] {
            return false;
        }
        self.sim.draw_with_texture(self.number);
        // SAFETY: a draw callback, so OpenGL is ready on this thread; taken back below.
        unsafe { glPushClientAttrib(CLIENT_PIXEL_STORE) }
        for (what, value) in [
            (UNPACK_ROW_LENGTH, 0),
            (UNPACK_SKIP_ROWS, 0),
            (UNPACK_SKIP_PIXELS, 0),
            (UNPACK_ALIGNMENT, 4),
        ] {
            // SAFETY: OpenGL is ready, and these are values it allows.
            unsafe { glPixelStorei(what, value) }
        }
        let [across, down] = size.map(c_int::from);
        let pixels = picture.rgba().as_ptr().cast();
        if self.size == Some(size) {
            // SAFETY: OpenGL is ready. By the check and the settings above it reads as many
            // bytes as the picture has, before it returns, into a texture of the same size.
            unsafe {
                glTexSubImage2D(
                    TEXTURE_2D,
                    0,
                    0,
                    0,
                    across,
                    down,
                    RGBA,
                    UNSIGNED_BYTE,
                    pixels,
                )
            }
        } else {
            // SAFETY: the same, and the texture takes the size of the picture.
            unsafe {
                glTexImage2D(
                    TEXTURE_2D,
                    0,
                    RGBA8,
                    across,
                    down,
                    0,
                    RGBA,
                    UNSIGNED_BYTE,
                    pixels,
                )
            }
            smooth();
            self.bind_sampler = bind_sampler();
            self.size = Some(size);
        }
        // SAFETY: OpenGL is ready, and this takes back what was pushed above.
        unsafe { glPopClientAttrib() }
        true
    }

    /// Draws the picture over a `screen` of so many texels. This is for a draw callback only.
    pub(crate) fn draw(&self, screen: [u16; 2]) {
        let [right, top] = screen.map(c_float::from);
        self.sim.draw_with_texture(self.number);
        // X-Plane has a sampler of its own on this unit, and with it the screen stays black.
        let Some(bind) = self.bind_sampler else {
            return rectangle(right, top);
        };
        let [theirs] = integer::<1>(SAMPLER_BINDING);
        // SAFETY: a draw callback, so OpenGL is ready; the first unit is always there.
        unsafe { bind(0, 0) }
        rectangle(right, top);
        // SAFETY: the same, with the sampler that was bound before.
        unsafe { bind(0, theirs.cast_unsigned()) }
    }
}

/// Has the bound texture shown smoothly and once. This is for a draw callback only.
fn smooth() {
    for (what, value) in [
        (MIN_FILTER, LINEAR),
        (MAG_FILTER, LINEAR),
        (WRAP_S, CLAMP_TO_EDGE),
        (WRAP_T, CLAMP_TO_EDGE),
    ] {
        // SAFETY: OpenGL is ready, and these are values it allows.
        unsafe { glTexParameteri(TEXTURE_2D, what, value) }
    }
}

/// Draws the bound texture over a screen that goes from its origin to `right` and `top`. This is
/// for a draw callback only.
fn rectangle(right: c_float, top: c_float) {
    // SAFETY: a draw callback, so OpenGL is ready on this thread.
    unsafe { glColor4f(1.0, 1.0, 1.0, 1.0) }
    // SAFETY: OpenGL is ready; ended below, with only corners between.
    unsafe { glBegin(QUADS) }
    // The first row of the picture is the top one, and the screen's origin is below. X-Plane
    // leaves out what is not drawn clockwise.
    for (s, t, x, y) in [
        (0.0, 1.0, 0.0, 0.0),
        (0.0, 0.0, 0.0, top),
        (1.0, 0.0, right, top),
        (1.0, 1.0, right, 0.0),
    ] {
        // SAFETY: between `glBegin` and `glEnd`.
        unsafe { glTexCoord2f(s, t) }
        // SAFETY: between `glBegin` and `glEnd`.
        unsafe { glVertex2f(x, y) }
    }
    // SAFETY: this ends what was begun above.
    unsafe { glEnd() }
}

/// What binds a sampler, or `None` if this OpenGL has none. This is for a draw callback only.
fn bind_sampler() -> Option<BindSampler> {
    let found = function(c"glBindSampler")?;
    // SAFETY: it is the function of this name, and OpenGL gives it this type.
    Some(unsafe { std::mem::transmute::<*mut c_void, BindSampler>(found) })
}

/// The function OpenGL has under `name`. This is for a draw callback only.
fn function(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: OpenGL is ready, and the name ends with a zero.
    let found = unsafe { wglGetProcAddress(name.as_ptr()) };
    // Windows says with these too that there is no such function.
    (!matches!(found.addr(), 0..=3 | usize::MAX)).then_some(found)
}

impl Drop for Texture {
    fn drop(&mut self) {
        // SAFETY: it only asks, and may be asked at any time.
        let is_ready = unsafe { !wglGetCurrentContext().is_null() };
        if let (true, Ok(number)) = (is_ready, c_uint::try_from(self.number)) {
            // SAFETY: OpenGL is ready, and it reads one number. Zero is ignored.
            unsafe { glDeleteTextures(1, &raw const number) }
        }
    }
}

/// The lower left corner and the size of what is drawn to now, pixels. This is for a draw
/// callback only.
pub(crate) fn viewport() -> [c_int; 4] {
    integer(VIEWPORT)
}

/// The `N` numbers OpenGL has for `what`, which must be one of the three above that have as many.
fn integer<const N: usize>(what: c_uint) -> [c_int; N] {
    // More than any of them has.
    let mut found = [0; 16];
    // SAFETY: OpenGL is ready or does nothing, and writes at most four numbers.
    unsafe { glGetIntegerv(what, found.as_mut_ptr()) }
    found.first_chunk::<N>().copied().unwrap_or([0; N])
}
