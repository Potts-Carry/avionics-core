// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is used of X-Plane's SDK, as its documentation at <https://developer.x-plane.com/sdk/>
//! declares it. Only types and numbers; the stand-in for X-Plane shares them.

use std::ffi::{c_char, c_int, c_void};

/// The mouse button went down.
pub(crate) const MOUSE_DOWN: c_int = 1;
/// The mouse moves with its button down.
pub(crate) const MOUSE_DRAG: c_int = 2;
/// The mouse button came up.
pub(crate) const MOUSE_UP: c_int = 3;
/// A command begins.
pub(crate) const COMMAND_BEGIN: c_int = 0;
/// A command ends.
pub(crate) const COMMAND_END: c_int = 2;
/// The user's aircraft was placed at an airport, as when a flight begins.
pub(crate) const MESSAGE_AIRPORT_LOADED: c_int = 103;
/// An aircraft was loaded.
pub(crate) const MESSAGE_PLANE_LOADED: c_int = 102;
/// A window that X-Plane draws nothing around, and through which no click goes.
pub(crate) const DECORATION_SELF: c_int = 2;
/// The lowest layer of windows.
pub(crate) const LAYER_FLIGHT_OVERLAY: c_int = 0;
/// A dataref that is a whole number, `xplmType_Int`.
pub(crate) const WHOLE_NUMBER: c_int = 1;

/// `XPLMGetDatai_f`: the reference.
pub(crate) type ReadNumber = extern "C" fn(*mut c_void) -> c_int;
/// `XPLMAvionicsCallback_f`: the device, whether it is before X-Plane draws, the reference.
pub(crate) type DrawDevice = extern "C" fn(c_int, c_int, *mut c_void) -> c_int;
/// `XPLMAvionicsMouse_f`: the place, what the button does, the reference.
pub(crate) type DeviceMouse = extern "C" fn(c_int, c_int, c_int, *mut c_void) -> c_int;
/// `XPLMAvionicsMouseWheel_f`: the place, which wheel, by how much, the reference.
pub(crate) type DeviceWheel = extern "C" fn(c_int, c_int, c_int, c_int, *mut c_void) -> c_int;
/// `XPLMAvionicsCursor_f`: the place, the reference.
pub(crate) type DeviceCursor = extern "C" fn(c_int, c_int, *mut c_void) -> c_int;
/// `XPLMAvionicsKeyboard_f`: the key, its flags, the virtual key, the reference, the focus.
pub(crate) type DeviceKey = extern "C" fn(c_char, c_int, c_char, *mut c_void, c_int) -> c_int;
/// `XPLMDrawWindow_f`: the window, the reference.
pub(crate) type WindowDraw = extern "C" fn(*mut c_void, *mut c_void);
/// `XPLMHandleMouseClick_f`: the window, the place, what the button does, the reference.
pub(crate) type WindowMouse = extern "C" fn(*mut c_void, c_int, c_int, c_int, *mut c_void) -> c_int;
/// `XPLMHandleKey_f`: the window, the key, its flags, the virtual key, the reference, the focus.
pub(crate) type WindowKey = extern "C" fn(*mut c_void, c_char, c_int, c_char, *mut c_void, c_int);
/// `XPLMHandleCursor_f`: the window, the place, the reference.
pub(crate) type WindowCursor = extern "C" fn(*mut c_void, c_int, c_int, *mut c_void) -> c_int;
/// `XPLMHandleMouseWheel_f`: the window, the place, which wheel, by how much, the reference.
pub(crate) type WindowWheel =
    extern "C" fn(*mut c_void, c_int, c_int, c_int, c_int, *mut c_void) -> c_int;
/// `XPLMFlightLoop_f`: two times, a counter, the reference.
pub(crate) type FlightLoop = extern "C" fn(f32, f32, c_int, *mut c_void) -> f32;
/// `XPLMCommandCallback_f`: the command, its phase, the reference.
pub(crate) type CommandHandler = extern "C" fn(*mut c_void, c_int, *mut c_void) -> c_int;

/// `XPLMCustomizeAvionics_t`.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub(crate) struct CustomizeAvionics {
    pub(crate) struct_size: c_int,
    pub(crate) device: c_int,
    pub(crate) draw_before: Option<DrawDevice>,
    pub(crate) draw_after: Option<DrawDevice>,
    pub(crate) bezel_click: Option<DeviceMouse>,
    pub(crate) bezel_right_click: Option<DeviceMouse>,
    pub(crate) bezel_scroll: Option<DeviceWheel>,
    pub(crate) bezel_cursor: Option<DeviceCursor>,
    pub(crate) screen_touch: Option<DeviceMouse>,
    pub(crate) screen_right_touch: Option<DeviceMouse>,
    pub(crate) screen_scroll: Option<DeviceWheel>,
    pub(crate) screen_cursor: Option<DeviceCursor>,
    pub(crate) keyboard: Option<DeviceKey>,
    pub(crate) refcon: *mut c_void,
}

/// `XPLMCreateWindow_t`.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub(crate) struct CreateWindow {
    pub(crate) struct_size: c_int,
    pub(crate) left: c_int,
    pub(crate) top: c_int,
    pub(crate) right: c_int,
    pub(crate) bottom: c_int,
    pub(crate) visible: c_int,
    pub(crate) draw: Option<WindowDraw>,
    pub(crate) click: Option<WindowMouse>,
    pub(crate) key: Option<WindowKey>,
    pub(crate) cursor: Option<WindowCursor>,
    pub(crate) wheel: Option<WindowWheel>,
    pub(crate) refcon: *mut c_void,
    pub(crate) decoration: c_int,
    pub(crate) layer: c_int,
    pub(crate) right_click: Option<WindowMouse>,
}
