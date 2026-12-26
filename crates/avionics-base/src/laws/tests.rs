// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use core::time::Duration;

use super::*;
use crate::readings::{AltimeterSetting, Bearing, Celsius, Feet, Knots, Mach};
use crate::time::Time;

fn close(value: f64, wanted: f64, by: f64) {
    assert!((value - wanted).abs() <= by, "{value} is not {wanted}");
}

mod air;
mod climb;
mod lie;
mod wind;
