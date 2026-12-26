// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Stands in for X-Plane's `XPLM_64.dll`, for the test that loads the plugin without X-Plane.
//!
//! It keeps what the plugin registers, and the `stand_in_*` functions do what X-Plane and its
//! user would: a frame, the mouse, a command. It draws nothing.

#![cfg(windows)]
#![allow(unsafe_code, reason = "a C library, as the one it stands in for")]
#![allow(
    non_snake_case,
    clippy::undocumented_unsafe_blocks,
    clippy::multiple_unsafe_ops_per_block,
    reason = "the names and the rules are those of X-Plane's SDK"
)]

mod numbers;
#[allow(dead_code, reason = "the plugin uses more of it")]
#[path = "../../../src/raw.rs"]
mod raw;
mod user;

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;
use std::sync::{Mutex, MutexGuard, PoisonError};

use raw::{CommandHandler, CreateWindow, CustomizeAvionics, FlightLoop, ReadNumber};

struct World {
    devices: Vec<CustomizeAvionics>,
    window: Option<CreateWindow>,
    window_visible: bool,
    frame: Option<FlightLoop>,
    /// Names of commands; the place is their handle, counted from 1.
    names: Vec<String>,
    handlers: Vec<(usize, CommandHandler, usize)>,
    /// The device under the mouse, and where on it.
    mouse: Option<(c_int, [c_int; 2])>,
    /// The mouse on the desktop, of which the device is not told.
    pointer: [c_int; 2],
    /// How many textures were given out, from 7 on.
    textures: c_int,
    /// The one that was bound last.
    bound: c_int,
    /// The file of the user's aircraft.
    aircraft: String,
    fitted: bool,
    volts: f32,
    /// The switch of the servos.
    engaged: c_int,
    paused: c_int,
    /// The number that the plugin offers: its name, what reads it and the reference.
    offered: Option<(String, ReadNumber, usize)>,
    /// The number that another plugin offers under the same name, 0 for none.
    others: c_int,
    log: String,
    wrong: u32,
}

// SAFETY: the references in it are never followed, and the test calls from one thread.
unsafe impl Send for World {}

static WORLD: Mutex<World> = Mutex::new(World {
    devices: Vec::new(),
    window: None,
    window_visible: false,
    frame: None,
    names: Vec::new(),
    handlers: Vec::new(),
    mouse: None,
    pointer: [0; 2],
    textures: 0,
    bound: 0,
    aircraft: String::new(),
    fitted: true,
    volts: 1.0,
    engaged: 0,
    paused: 0,
    offered: None,
    others: 0,
    log: String::new(),
    wrong: 0,
});

/// The world, which is never held while the plugin is called.
fn world() -> MutexGuard<'static, World> {
    WORLD.lock().unwrap_or_else(PoisonError::into_inner)
}

const WINDOW: *mut c_void = std::ptr::without_provenance_mut(0x52);
/// The handles of devices are their numbers and this.
const DEVICES: usize = 0x100;
/// The file of the plugin is in this variable of the environment.
const FILE: &str = "STAND_IN_PLUGIN";

/// Notes that the plugin did what X-Plane does not allow.
fn check(right: bool) {
    if !right {
        let mut world = world();
        world.wrong = world.wrong.saturating_add(1);
    }
}

/// The device whose handle this is, which the plugin must have.
fn device(handle: *mut c_void) -> Option<CustomizeAvionics> {
    let number = handle.addr().checked_sub(DEVICES);
    let number = number.and_then(|number| c_int::try_from(number).ok());
    let found = number.and_then(registered);
    check(found.is_some());
    found
}

fn registered(number: c_int) -> Option<CustomizeAvionics> {
    let devices = &world().devices;
    let mut devices = devices.iter();
    devices.find(|device| device.device == number).copied()
}

#[unsafe(no_mangle)]
extern "C" fn XPLMGetMyID() -> c_int {
    3
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMGetPluginInfo(
    plugin: c_int,
    name: *mut c_char,
    path: *mut c_char,
    signature: *mut c_char,
    description: *mut c_char,
) {
    check(plugin == 3 && name.is_null() && signature.is_null() && description.is_null());
    let file = std::env::var(FILE).unwrap_or_default();
    let length = file.len().min(255);
    unsafe {
        std::ptr::copy_nonoverlapping(file.as_ptr().cast(), path, length);
        *path.add(length) = 0;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMDebugString(text: *const c_char) {
    let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
    world().log.push_str(&text);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMRegisterAvionicsCallbacksEx(
    params: *mut CustomizeAvionics,
) -> *mut c_void {
    let params = unsafe { *params };
    // The size on 64 bits: two numbers and twelve pointers.
    if params.struct_size != 104 {
        return null_mut();
    }
    check(registered(params.device).is_none());
    world().devices.push(params);
    std::ptr::without_provenance_mut(DEVICES + params.device as usize)
}

#[unsafe(no_mangle)]
extern "C" fn XPLMUnregisterAvionicsCallbacks(handle: *mut c_void) {
    if let Some(gone) = device(handle) {
        let mut world = world();
        world.devices.retain(|one| one.device != gone.device);
    }
}

#[unsafe(no_mangle)]
extern "C" fn XPLMIsAvionicsBound(handle: *mut c_void) -> c_int {
    device(handle);
    c_int::from(world().fitted)
}

#[unsafe(no_mangle)]
extern "C" fn XPLMGetAvionicsBusVoltsRatio(handle: *mut c_void) -> f32 {
    device(handle);
    world().volts
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMIsCursorOverAvionics(
    handle: *mut c_void,
    x: *mut c_int,
    y: *mut c_int,
) -> c_int {
    let device = device(handle).map(|device| device.device);
    let mouse = world().mouse;
    let Some((_, [over_x, over_y])) = mouse.filter(|(over, _)| Some(*over) == device) else {
        return 0;
    };
    unsafe {
        *x = over_x;
        *y = over_y;
    }
    1
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMCreateWindowEx(params: *mut CreateWindow) -> *mut c_void {
    let params = unsafe { *params };
    // The size on 64 bits: six numbers, six pointers, two numbers and a pointer.
    if params.struct_size != 88 {
        return null_mut();
    }
    let mut world = world();
    world.window_visible = params.visible != 0;
    world.window = Some(params);
    WINDOW
}

#[unsafe(no_mangle)]
extern "C" fn XPLMDestroyWindow(window: *mut c_void) {
    check(window == WINDOW && world().window.take().is_some());
}

#[unsafe(no_mangle)]
extern "C" fn XPLMSetWindowIsVisible(window: *mut c_void, visible: c_int) {
    check(window == WINDOW);
    world().window_visible = visible != 0;
}

#[unsafe(no_mangle)]
extern "C" fn XPLMSetWindowGeometry(
    window: *mut c_void,
    left: c_int,
    top: c_int,
    right: c_int,
    bottom: c_int,
) {
    check(window == WINDOW && [left, top, right, bottom] == [0, 800, 1_280, 0]);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMGetScreenBoundsGlobal(
    left: *mut c_int,
    top: *mut c_int,
    right: *mut c_int,
    bottom: *mut c_int,
) {
    unsafe {
        *left = 0;
        *top = 800;
        *right = 1_280;
        *bottom = 0;
    }
}

#[unsafe(no_mangle)]
extern "C" fn XPLMRegisterFlightLoopCallback(callback: FlightLoop, _: f32, _: *mut c_void) {
    world().frame = Some(callback);
}

#[unsafe(no_mangle)]
extern "C" fn XPLMUnregisterFlightLoopCallback(_callback: FlightLoop, _: *mut c_void) {
    check(world().frame.take().is_some());
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMFindCommand(name: *const c_char) -> *mut c_void {
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    // One that this version of X-Plane does not have.
    if name.ends_with("nose_down") {
        return null_mut();
    }
    let mut world = world();
    world.names.push(name.into_owned());
    std::ptr::without_provenance_mut(world.names.len())
}

#[unsafe(no_mangle)]
extern "C" fn XPLMRegisterCommandHandler(
    command: *mut c_void,
    handler: CommandHandler,
    before: c_int,
    refcon: *mut c_void,
) {
    check(before == 1);
    let entry = (command.addr(), handler, refcon.addr());
    world().handlers.push(entry);
}

#[unsafe(no_mangle)]
extern "C" fn XPLMUnregisterCommandHandler(
    command: *mut c_void,
    _handler: CommandHandler,
    before: c_int,
    refcon: *mut c_void,
) {
    let mut world = world();
    let count = world.handlers.len();
    let gone = (command.addr(), refcon.addr());
    world
        .handlers
        .retain(|(known, _, index)| (*known, *index) != gone);
    let right = before == 1 && world.handlers.len() + 1 == count;
    drop(world);
    check(right);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMGetMouseLocationGlobal(x: *mut c_int, y: *mut c_int) {
    let [across, up] = world().pointer;
    unsafe {
        *x = across;
        *y = up;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMGetNthAircraftModel(index: c_int, name: *mut c_char, path: *mut c_char) {
    check(index == 0);
    let world = world();
    let length = world.aircraft.len().min(511);
    unsafe {
        *name = 0;
        std::ptr::copy_nonoverlapping(world.aircraft.as_ptr().cast(), path, length);
        *path.add(length) = 0;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMGenerateTextureNumbers(numbers: *mut c_int, count: c_int) {
    check(count == 1);
    let mut world = world();
    unsafe { *numbers = 7 + world.textures }
    world.textures = world.textures.wrapping_add(1);
}

#[unsafe(no_mangle)]
extern "C" fn XPLMBindTexture2d(number: c_int, unit: c_int) {
    let mut world = world();
    let known = (7..7 + world.textures).contains(&number);
    world.bound = number;
    drop(world);
    check(known && unit == 0);
}

#[unsafe(no_mangle)]
extern "C" fn XPLMSetGraphicsState(
    _: c_int,
    units: c_int,
    _: c_int,
    _: c_int,
    _: c_int,
    _: c_int,
    _: c_int,
) {
    check(units == 1);
}
