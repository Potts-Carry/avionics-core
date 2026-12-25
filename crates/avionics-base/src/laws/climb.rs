// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Vertical speed from pressures and the instants they were measured at.

use core::time::Duration;

use super::air::height_m;
use crate::earth::FEET_PER_METRE;
use crate::readings::{Feet, FeetPerMinute, Kind};
use crate::time::Time;

/// Bandwidth, radians a second, and damping of the filter that joins the pressure altitude,
/// true over a long time, to the accelerometer, true over a short one.
const BANDWIDTH_RAD_S: f64 = 0.8;
const DAMPING: f64 = 0.8;
/// A pressure altitude this far from the filter's is a new start and no climb, metres.
const RESTART_M: f64 = 150.0;

/// The memory from which altitude and vertical speed are worked out.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Climb(Option<Now>);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Now {
    at: Time,
    height_m: f64,
    climb_m_s: f64,
    /// Whether it rests on two measurements at least.
    known: bool,
}

impl Climb {
    /// Takes the pressure at the static port, pascals, measured at `at`, and the acceleration
    /// upward with gravity removed, if one is measured, metres a second squared.
    ///
    /// Time is that between two measurements, so one that is handed over again changes
    /// nothing. It begins anew after a gap as long as air data may be old, when time goes
    /// back, after a jump, and when an acceleration beyond all measure gets into it. Without
    /// a pressure that has an altitude it forgets everything.
    pub fn measure(&mut self, at: Time, static_pa: Option<f64>, upward_m_s2: Option<f64>) {
        let Some(measured_m) = static_pa.and_then(height_m) else {
            self.0 = None;
            return;
        };
        let start = Now {
            at,
            height_m: measured_m,
            climb_m_s: 0.0,
            known: false,
        };
        let gap = Kind::AirData.limits().no_data_after;
        let since = |now: Now| Some((now, at.since(now.at).filter(|passed| *passed <= gap)?));
        self.0 = Some(match self.0.and_then(since) {
            Some((now, Duration::ZERO)) => now,
            Some((now, passed)) if (now.height_m - measured_m).abs() < RESTART_M => {
                let upward_m_s2 = upward_m_s2.filter(|upward| upward.is_finite());
                let upward_m_s2 = upward_m_s2.unwrap_or(0.0);
                let next = now.after(passed.as_secs_f64(), measured_m, upward_m_s2, at);
                if next.is_finite() { next } else { start }
            }
            _ => start,
        });
    }

    /// The pressure altitude, smoothed as the vertical speed is.
    #[must_use]
    pub fn pressure_altitude(&self) -> Option<Feet> {
        Some(Feet(self.0?.height_m * FEET_PER_METRE))
    }

    /// The vertical speed, up; none before the second measurement.
    #[must_use]
    pub fn vertical_speed(&self) -> Option<FeetPerMinute> {
        let now = self.0.filter(|now| now.known)?;
        Some(FeetPerMinute(now.climb_fpm()))
    }
}

impl Now {
    fn climb_fpm(self) -> f64 {
        self.climb_m_s * FEET_PER_METRE * 60.0
    }

    fn is_finite(self) -> bool {
        (self.height_m * FEET_PER_METRE).is_finite() && self.climb_fpm().is_finite()
    }

    fn after(self, dt_s: f64, measured_m: f64, upward_m_s2: f64, at: Time) -> Self {
        let error_m = measured_m - self.height_m;
        let pull_m_s2 = upward_m_s2 + BANDWIDTH_RAD_S * BANDWIDTH_RAD_S * error_m;
        let climb_m_s = self.climb_m_s + pull_m_s2 * dt_s;
        let height_m =
            self.height_m + (climb_m_s + 2.0 * DAMPING * BANDWIDTH_RAD_S * error_m) * dt_s;
        Self {
            at,
            height_m,
            climb_m_s,
            known: true,
        }
    }
}
