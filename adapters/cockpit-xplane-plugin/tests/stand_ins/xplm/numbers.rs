// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The numbers of X-Plane that the plugin reads, and the one that it offers.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;

use crate::raw::ReadNumber;
use crate::{check, world};

const DATAREFS: [&str; 9] = [
    "sim/operation/override/override_autopilot",
    "sim/joystick/servo_roll_ratio",
    "sim/joystick/servo_pitch_ratio",
    "sim/graphics/view/view_type",
    "sim/graphics/view/acf_matrix",
    "sim/graphics/view/projection_matrix_3d",
    "sim/aircraft/weight/acf_cgY_original",
    "sim/aircraft/weight/acf_cgZ_original",
    "sim/time/paused",
];

/// The handles of the number that is offered, by this plugin and by another.
const OFFERED: usize = 20;
const OTHERS: usize = 21;

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMRegisterDataAccessor(
    name: *const c_char,
    kind: c_int,
    writable: c_int,
    read: Option<ReadNumber>,
    write: *const c_void,
    read_float: *const c_void,
    write_float: *const c_void,
    read_double: *const c_void,
    write_double: *const c_void,
    read_row: *const c_void,
    write_row: *const c_void,
    read_floats: *const c_void,
    write_floats: *const c_void,
    read_bytes: *const c_void,
    write_bytes: *const c_void,
    refcon: *mut c_void,
    write_refcon: *mut c_void,
) -> *mut c_void {
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let others = [
        write,
        read_float,
        write_float,
        read_double,
        write_double,
        read_row,
        write_row,
        read_floats,
        write_floats,
        read_bytes,
        write_bytes,
        write_refcon,
    ];
    check(kind == 1 && writable == 0 && others.iter().all(|other| other.is_null()));
    let Some(read) = read else {
        return null_mut();
    };
    let before = world()
        .offered
        .replace((name.into_owned(), read, refcon.addr()));
    check(before.is_none());
    std::ptr::without_provenance_mut(OFFERED)
}

#[unsafe(no_mangle)]
extern "C" fn XPLMUnregisterDataAccessor(dataref: *mut c_void) {
    check(dataref.addr() == OFFERED && world().offered.take().is_some());
}

#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMFindDataRef(name: *const c_char) -> *mut c_void {
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    if name == "avionics/cockpit/run" && world().others != 0 {
        return std::ptr::without_provenance_mut(OTHERS);
    }
    let place = DATAREFS.iter().position(|known| *known == name);
    std::ptr::without_provenance_mut(place.map_or(0, |place| place + 1))
}

#[unsafe(no_mangle)]
extern "C" fn XPLMGetDatai(dataref: *mut c_void) -> c_int {
    let world = world();
    match dataref.addr() {
        1 => world.engaged,
        // The view is that of the 3D cockpit.
        4 => 1_026,
        9 => world.paused,
        OTHERS => world.others,
        _ => {
            drop(world);
            check(false);
            0
        }
    }
}

/// The eye is a metre behind the origin, which is the centre of gravity, and looks forward at
/// 1.6 m by 1 m.
#[unsafe(no_mangle)]
unsafe extern "C" fn XPLMGetDatavf(
    dataref: *mut c_void,
    values: *mut f32,
    offset: c_int,
    room: c_int,
) -> c_int {
    let mut matrix = [0.0_f32; 16];
    let numbers = match dataref.addr() {
        5 => [(0, 1.0), (5, 1.0), (10, 1.0), (14, -1.0), (15, 1.0)],
        6 => [(0, 1.25), (5, 2.0), (10, -1.0), (11, -1.0), (14, -0.1)],
        _ => return 0,
    };
    for (place, number) in numbers {
        if let Some(value) = matrix.get_mut::<usize>(place) {
            *value = number;
        }
    }
    check(offset == 0 && room == 16);
    unsafe { std::ptr::copy_nonoverlapping(matrix.as_ptr(), values, matrix.len()) }
    16
}

#[unsafe(no_mangle)]
extern "C" fn XPLMSetDatai(dataref: *mut c_void, value: c_int) {
    check(dataref.addr() == 1);
    world().engaged = value;
}

/// The servos stand still here.
#[unsafe(no_mangle)]
extern "C" fn XPLMGetDataf(dataref: *mut c_void) -> f32 {
    check(matches!(dataref.addr(), 2 | 3 | 7 | 8));
    if dataref.addr() < 4 { 0.1 } else { 0.0 }
}
