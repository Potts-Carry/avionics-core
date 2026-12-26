// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What X-Plane and its user do, for the test.

use std::ffi::{CStr, c_char, c_int};
use std::ptr::null_mut;

use crate::raw::{CustomizeAvionics, DeviceMouse};
use crate::{WINDOW, check, registered, world};

/// The number that this plugin offers under `name`, or 0.
#[unsafe(no_mangle)]
unsafe extern "C" fn stand_in_number(name: *const c_char) -> c_int {
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let offered = world().offered.clone();
    let offered = offered.filter(|(offered, ..)| *offered == name);
    offered.map_or(0, |(_, read, index)| {
        read(std::ptr::without_provenance_mut(index))
    })
}

/// Another plugin offers its number of the run, or with 0 none.
#[unsafe(no_mangle)]
extern "C" fn stand_in_others(number: c_int) {
    world().others = number;
}

#[unsafe(no_mangle)]
extern "C" fn stand_in_pause(paused: c_int) {
    world().paused = paused;
}

/// Puts the mouse on the desktop without a word to the device.
#[unsafe(no_mangle)]
extern "C" fn stand_in_pointer(x: c_int, y: c_int) {
    world().pointer = [x, y];
}

/// The user's aircraft is in the file with this path.
#[unsafe(no_mangle)]
unsafe extern "C" fn stand_in_file(path: *const c_char) {
    let path = unsafe { CStr::from_ptr(path) }.to_string_lossy();
    world().aircraft = path.into_owned();
}

/// Turns the mouse wheel; -1 if no window took it.
#[unsafe(no_mangle)]
extern "C" fn stand_in_wheel(clicks: c_int) -> c_int {
    let (window, visible) = {
        let world = world();
        (world.window, world.window_visible)
    };
    match window.and_then(|window| Some((window, window.wheel?))) {
        Some((window, wheel)) if visible => wheel(WINDOW, 5, 5, 0, clicks, window.refcon),
        _ => -1,
    }
}

/// Engages the servos if `engage` is 1, and tells whether they are.
#[unsafe(no_mangle)]
extern "C" fn stand_in_servos(engage: c_int) -> c_int {
    let mut world = world();
    if engage == 1 {
        world.engaged = 1;
    }
    world.engaged
}

/// Draws a device as X-Plane does: 1 if X-Plane would draw its own instrument.
#[unsafe(no_mangle)]
extern "C" fn stand_in_draw(device: c_int) -> c_int {
    let found = registered(device).and_then(|device| Some((device, device.draw_before?)));
    let Some((device, draw)) = found else {
        return 1;
    };
    draw(device.device, 1, device.refcon)
}

/// Works the mouse button on X-Plane's enlarged screen of a device: 1 if the plugin took it.
#[unsafe(no_mangle)]
extern "C" fn stand_in_touch(device: c_int, x: c_int, y: c_int, status: c_int) -> c_int {
    let found = registered(device).and_then(|device| Some((device, device.screen_touch?)));
    let found: Option<(CustomizeAvionics, DeviceMouse)> = found;
    found.map_or(0, |(device, touch)| touch(x, y, status, device.refcon))
}

/// Goes on by a frame.
#[unsafe(no_mangle)]
extern "C" fn stand_in_frame() {
    let frame = world().frame;
    if let Some(frame) = frame {
        check(frame(0.0, 0.0, 0, null_mut()) == -1.0);
    }
}

/// Puts the mouse over a texel of a device, or with a negative one elsewhere.
#[unsafe(no_mangle)]
extern "C" fn stand_in_mouse(device: c_int, x: c_int, y: c_int) {
    world().mouse = (x >= 0).then_some((device, [x, y]));
}

/// Works the mouse button; -1 if no window took it.
#[unsafe(no_mangle)]
extern "C" fn stand_in_click(status: c_int) -> c_int {
    let (window, visible) = {
        let world = world();
        (world.window, world.window_visible)
    };
    match window.and_then(|window| Some((window, window.click?))) {
        Some((window, click)) if visible => click(WINDOW, 5, 5, status, window.refcon),
        _ => -1,
    }
}

/// Begins (0) or ends (2) the command `name`; 1 if X-Plane would go on with it.
#[unsafe(no_mangle)]
unsafe extern "C" fn stand_in_command(name: *const c_char, phase: c_int) -> c_int {
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let found = {
        let world = world();
        let handle = world.names.iter().rposition(|known| *known == name);
        let handle = handle.map(|place| place + 1);
        let mut handlers = world.handlers.iter();
        handlers.find(|entry| Some(entry.0) == handle).copied()
    };
    found.map_or(1, |(command, handler, index)| {
        let [command, index] = [command, index].map(std::ptr::without_provenance_mut);
        handler(command, phase, index)
    })
}

/// Loads an aircraft that has the devices or not, with so much of its voltage.
#[unsafe(no_mangle)]
extern "C" fn stand_in_aircraft(fitted: c_int, volts: f32) {
    let mut world = world();
    world.fitted = fitted != 0;
    world.volts = volts;
}

/// How many things of the plugin X-Plane still has, and how often it did what is not allowed.
#[unsafe(no_mangle)]
extern "C" fn stand_in_left() -> u64 {
    let world = world();
    let left = world.handlers.len()
        + world.devices.len()
        + usize::from(world.offered.is_some())
        + usize::from(world.window.is_some())
        + usize::from(world.frame.is_some());
    ((left as u64) << 32) | u64::from(world.wrong)
}

/// Copies the log to `to`, which has room for `room` bytes, and returns its length.
#[unsafe(no_mangle)]
unsafe extern "C" fn stand_in_log(to: *mut u8, room: usize) -> usize {
    let world = world();
    let length = world.log.len().min(room);
    unsafe { std::ptr::copy_nonoverlapping(world.log.as_ptr(), to, length) }
    length
}

/// The texture that was bound last.
#[unsafe(no_mangle)]
extern "C" fn stand_in_bound() -> c_int {
    world().bound
}
