// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What X-Plane calls. Everything here runs on X-Plane's main thread, and nothing panics
//! through to it.

#![allow(
    unsafe_code,
    reason = "X-Plane finds the plugin's functions by their C names"
)]

use std::cell::{OnceCell, RefCell};
use std::ffi::{CString, c_char, c_int, c_void};
use std::num::NonZeroU64;
use std::ptr::null_mut;
use std::time::{SystemTime, UNIX_EPOCH};

use cockpit_screen::contained;
use cockpit_xplane::{Bezel, run_of};

use crate::display::Display;
use crate::plugin::{Plugin, settings};
use crate::raw::{
    CreateWindow, CustomizeAvionics, DECORATION_SELF, LAYER_FLIGHT_OVERLAY, MESSAGE_AIRPORT_LOADED,
    MESSAGE_PLANE_LOADED,
};
use crate::sim::{Sim, reference};

/// The room X-Plane gives for each text of `XPluginStart`, bytes.
const TEXT: usize = 256;

thread_local! {
    /// The plugin while it is enabled. X-Plane may call back in the middle of a call of ours;
    /// the plugin is then in use, and the call is answered as if it were not there.
    static PLUGIN: RefCell<Option<Plugin>> = const { RefCell::new(None) };
    /// The number of this run of X-Plane. It stays when the plugin is switched off and on.
    static RUN: OnceCell<NonZeroU64> = const { OnceCell::new() };
}

/// Does `work`, or answers `otherwise` if it panics. The plugin is then dropped: what has gone
/// wrong once in a frame goes wrong in the next.
fn guarded<T>(otherwise: T, work: impl FnOnce() -> T) -> T {
    if let Some(done) = contained(work) {
        return done;
    }
    // Dropping it may panic too; then it stays, and answers for itself.
    contained(end);
    otherwise
}

/// Does `work` with the plugin, or answers `otherwise` without one.
fn with<T: Copy>(otherwise: T, work: impl FnOnce(&mut Plugin) -> T) -> T {
    guarded(otherwise, || {
        PLUGIN.with(|plugin| {
            let Ok(mut plugin) = plugin.try_borrow_mut() else {
                return otherwise;
            };
            plugin.as_mut().map_or(otherwise, work)
        })
    })
}

/// Does `work` with the display at `index`, or answers `otherwise` without it.
fn with_display<T: Copy>(
    otherwise: T,
    index: *mut c_void,
    work: impl FnOnce(&mut Display) -> T,
) -> T {
    with(otherwise, |plugin| {
        let bezel = Bezel::ALL.get(index.addr()).copied();
        let display = bezel.and_then(|bezel| plugin.display(bezel));
        display.map_or(otherwise, work)
    })
}

/// The number of this run of X-Plane, made of the time at which the plugin was loaded.
fn run() -> NonZeroU64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanos = since.map_or(0, |since| since.as_nanos() as u64);
    RUN.with(|run| *run.get_or_init(|| run_of(nanos ^ u64::from(std::process::id()))))
}

/// Ends the plugin. It is taken out first, so that X-Plane finds none while it goes.
fn end() {
    let plugin = PLUGIN.with(|plugin| plugin.try_borrow_mut().ok()?.take());
    drop(plugin);
}

/// Writes `text` where X-Plane wants it, if it fits.
///
/// # Safety
///
/// `to` is null or has room for [`TEXT`] bytes.
unsafe fn write(to: *mut c_char, text: &str) {
    let Ok(text) = CString::new(text) else {
        return;
    };
    let length = text.as_bytes_with_nul().len();
    if to.is_null() || length > TEXT {
        return;
    }
    // SAFETY: there is room for the text by the check and the caller's word, and X-Plane's
    // memory does not overlap ours.
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), to, length) }
}

/// X-Plane has loaded the plugin and asks for its name, its signature and what it is. The signature
/// has the deck's name in it, since two plugins must not have the same.
///
/// # Safety
///
/// Each argument has room for 256 bytes, as X-Plane gives it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn XPluginStart(
    name: *mut c_char,
    signature: *mut c_char,
    description: *mut c_char,
) -> c_int {
    guarded(0, || {
        // SAFETY: X-Plane calls this on its main thread, and the `Sim` is gone at the end of this.
        let sim = unsafe { Sim::on_this_thread() };
        run();
        let settings = settings(sim);
        let deck = settings.map_or_else(|| "without settings".to_owned(), |deck| deck.name);
        for (to, text) in [
            (name, deck.clone()),
            (signature, format!("avionics.cockpit.{deck}")),
            (
                description,
                "Shows a deck on the displays of the cockpit.".to_owned(),
            ),
        ] {
            // SAFETY: the caller's word.
            unsafe { write(to, &text) }
        }
        1
    })
}

/// X-Plane is about to unload the plugin.
#[unsafe(no_mangle)]
pub extern "C" fn XPluginStop() {
    guarded((), end);
}

/// The plugin is to work from now on.
#[unsafe(no_mangle)]
pub extern "C" fn XPluginEnable() -> c_int {
    guarded(0, || {
        // SAFETY: X-Plane calls this on its main thread. The plugin that keeps the `Sim` is
        // in a variable of this thread and is dropped before `XPluginStop` returns.
        let sim = unsafe { Sim::on_this_thread() };
        let plugin = Plugin::enable(sim, run());
        let enabled = plugin.is_some();
        PLUGIN.with(|place| {
            if let Ok(mut place) = place.try_borrow_mut() {
                *place = plugin;
            }
        });
        c_int::from(enabled)
    })
}

/// The plugin is to rest.
#[unsafe(no_mangle)]
pub extern "C" fn XPluginDisable() {
    guarded((), end);
}

/// Something happened in X-Plane.
#[unsafe(no_mangle)]
pub extern "C" fn XPluginReceiveMessage(_from: c_int, message: c_int, param: *mut c_void) {
    // The parameter is the number of the aircraft; 0 is the user's.
    if message == MESSAGE_PLANE_LOADED && param.is_null() {
        with((), Plugin::change_aircraft);
    }
    if message == MESSAGE_AIRPORT_LOADED {
        with((), Plugin::begin_flight);
    }
}

/// The display of `bezel`, with the callbacks for it. Their reference is its place among all.
pub(crate) fn device(bezel: Bezel) -> CustomizeAvionics {
    let index = Bezel::ALL.iter().position(|one| *one == bezel);
    CustomizeAvionics {
        struct_size: 0,
        device: bezel.device(),
        draw_before: Some(draw_device),
        draw_after: None,
        bezel_click: None,
        bezel_right_click: None,
        bezel_scroll: None,
        bezel_cursor: None,
        screen_touch: Some(touch_device),
        screen_right_touch: None,
        screen_scroll: Some(scroll_device),
        screen_cursor: None,
        keyboard: None,
        refcon: reference(index.unwrap_or(usize::MAX)),
    }
}

/// The window nobody sees, with the callbacks for it.
pub(crate) const fn window() -> CreateWindow {
    CreateWindow {
        struct_size: 0,
        left: 0,
        top: 1,
        right: 1,
        bottom: 0,
        visible: 0,
        draw: Some(draw_window),
        click: Some(click_window),
        key: Some(key_window),
        cursor: Some(cursor_window),
        wheel: Some(scroll_window),
        refcon: null_mut(),
        decoration: DECORATION_SELF,
        layer: LAYER_FLIGHT_OVERLAY,
        right_click: None,
    }
}

/// 1 has X-Plane draw its own instrument.
extern "C" fn draw_device(_device: c_int, _before: c_int, index: *mut c_void) -> c_int {
    with_display(1, index, |display| c_int::from(display.draw()))
}

extern "C" fn touch_device(x: c_int, y: c_int, status: c_int, index: *mut c_void) -> c_int {
    with_display(0, index, |display| {
        c_int::from(display.touch([x, y], status))
    })
}

extern "C" fn scroll_device(
    x: c_int,
    y: c_int,
    wheel: c_int,
    clicks: c_int,
    index: *mut c_void,
) -> c_int {
    // The second wheel turns sideways.
    if wheel != 0 {
        return 0;
    }
    with_display(0, index, |display| {
        c_int::from(display.wheel_at([x, y], clicks))
    })
}

extern "C" fn draw_window(_window: *mut c_void, _: *mut c_void) {}

extern "C" fn click_window(
    _window: *mut c_void,
    _x: c_int,
    _y: c_int,
    status: c_int,
    _: *mut c_void,
) -> c_int {
    with((), |plugin| plugin.click(status));
    1
}

extern "C" fn key_window(
    _window: *mut c_void,
    _key: c_char,
    _flags: c_int,
    _virtual_key: c_char,
    _: *mut c_void,
    _losing_focus: c_int,
) {
}

/// 0 leaves the cursor to X-Plane.
extern "C" fn cursor_window(_window: *mut c_void, _x: c_int, _y: c_int, _: *mut c_void) -> c_int {
    0
}

extern "C" fn scroll_window(
    _window: *mut c_void,
    _x: c_int,
    _y: c_int,
    wheel: c_int,
    clicks: c_int,
    _: *mut c_void,
) -> c_int {
    if wheel == 0 {
        with((), |plugin| plugin.wheel(clicks));
    }
    1
}

/// Every frame, until told otherwise.
pub(crate) extern "C" fn frame(_: f32, _: f32, _: c_int, _: *mut c_void) -> f32 {
    with((), Plugin::step);
    -1.0
}

/// 1 lets X-Plane go on with the command.
pub(crate) extern "C" fn command(_command: *mut c_void, phase: c_int, index: *mut c_void) -> c_int {
    with(1, |plugin| c_int::from(plugin.command(index.addr(), phase)))
}

/// Only listens: 1 always lets X-Plane go on with the command.
pub(crate) extern "C" fn yoke(_command: *mut c_void, phase: c_int, index: *mut c_void) -> c_int {
    with((), |plugin| plugin.yoke(index.addr(), phase));
    1
}

/// The number that is its reference.
pub(crate) extern "C" fn number(number: *mut c_void) -> c_int {
    c_int::try_from(number.addr()).unwrap_or_default()
}
