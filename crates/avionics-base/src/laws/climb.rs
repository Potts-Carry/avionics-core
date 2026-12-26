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
/// How long it measures before it tells a vertical speed. The filter needs seconds to find a
/// rate from nothing, so it begins at the rate of this time. Basis: assumed; nothing that a
/// display is made after speaks of the start.
const START: Duration = Duration::from_millis(500);

/// The memory from which altitude and vertical speed are worked out.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Climb(Option<Memory>);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Memory {
    /// Too little is measured yet for a vertical speed.
    Starts(Start),
    Runs(Now),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Now {
    at: Time,
    height_m: f64,
    climb_m_s: f64,
}

/// The straight line through the heights since the first one, with what the accelerometer has
/// bent it by taken out. Times and heights in the sums count from the first.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Start {
    first: Time,
    first_m: f64,
    at: Time,
    last_m: f64,
    /// Speed and way by the accelerometer alone, from rest.
    pushed_m_s: f64,
    pushed_m: f64,
    count: f64,
    sum_s: f64,
    sum_m: f64,
    sum_s_s: f64,
    sum_s_m: f64,
}

impl Climb {
    /// Takes the pressure at the static port, pascals, measured at `at`, and the acceleration
    /// upward with gravity removed, if one is measured, metres a second squared.
    ///
    /// Time is that between two measurements, so one that is handed over again changes
    /// nothing.
    ///
    /// For its first half second it has an altitude and no vertical speed. It begins anew, and
    /// so has none for half a second more, after a gap of more than 500 ms, which is as long as
    /// air data may be old, when time goes back, when the altitude jumps by 150 m or more, and
    /// when an acceleration beyond all measure gets into it. Over a shorter gap it goes on.
    /// Without a pressure that has an altitude it forgets everything.
    ///
    /// Known, and calculated, not flown: over such a shorter gap it takes the climb of that
    /// time for an error. After 500 ms without a pressure in a steady climb of 984 ft/min it
    /// tells 151 ft/min too much, and within 50 ft/min again half a second later.
    ///
    /// Known, and calculated too: the start is right for a quiet sensor only. With a pressure
    /// error that wanders by 8 Pa (one sigma) with a memory of 5 s, the first vertical speed is
    /// off by 128 ft/min (one sigma), and that of the settled filter by 38.
    pub fn measure(&mut self, at: Time, static_pa: Option<f64>, upward_m_s2: Option<f64>) {
        self.measure_from(at, static_pa, upward_m_s2, None);
    }

    /// The same with a vertical speed `begins_at` that another unit has measured. Where the
    /// filter begins anew it takes that rate, and there is no half second without one. At every
    /// other measurement it takes no notice of it. A rate that was wrong dies out as every
    /// error of the filter does, in some seconds.
    pub fn measure_from(
        &mut self,
        at: Time,
        static_pa: Option<f64>,
        upward_m_s2: Option<f64>,
        begins_at: Option<FeetPerMinute>,
    ) {
        let Some(measured_m) = static_pa.and_then(height_m) else {
            self.0 = None;
            return;
        };
        let gap = Kind::AirData.limits().no_data_after;
        let since = |now: Memory| Some((now, at.since(now.at()).filter(|passed| *passed <= gap)?));
        let begins_at = begins_at.filter(|rate| rate.0.is_finite());
        let start = begins_at.map_or(Memory::Starts(Start::new(at, measured_m)), |rate| {
            Memory::Runs(Now {
                at,
                height_m: measured_m,
                climb_m_s: rate.0 / 60.0 / FEET_PER_METRE,
            })
        });
        self.0 = Some(match self.0.and_then(since) {
            Some((now, Duration::ZERO)) => now,
            Some((now, passed)) if (now.height_m() - measured_m).abs() < RESTART_M => {
                let upward_m_s2 = upward_m_s2.filter(|upward| upward.is_finite());
                let upward_m_s2 = upward_m_s2.unwrap_or(0.0);
                let dt_s = passed.as_secs_f64();
                let next = match now {
                    Memory::Starts(start) => start.after(dt_s, measured_m, upward_m_s2, at),
                    Memory::Runs(now) => Memory::Runs(now.after(dt_s, measured_m, upward_m_s2, at)),
                };
                if next.is_finite() { next } else { start }
            }
            _ => start,
        });
    }

    /// The pressure altitude, smoothed as the vertical speed is.
    #[must_use]
    pub fn pressure_altitude(&self) -> Option<Feet> {
        Some(Feet(self.0?.height_m() * FEET_PER_METRE))
    }

    /// Height and vertical speed of the filter, metres and seconds, once it runs.
    #[cfg(test)]
    pub(super) const fn running(&self) -> Option<[f64; 2]> {
        match self.0 {
            Some(Memory::Runs(now)) => Some([now.height_m, now.climb_m_s]),
            _ => None,
        }
    }

    /// The vertical speed, up; none in the first half second.
    #[must_use]
    pub fn vertical_speed(&self) -> Option<FeetPerMinute> {
        match self.0? {
            Memory::Starts(_) => None,
            Memory::Runs(now) => Some(FeetPerMinute(now.climb_fpm())),
        }
    }
}

impl Memory {
    const fn at(self) -> Time {
        match self {
            Self::Starts(start) => start.at,
            Self::Runs(now) => now.at,
        }
    }

    const fn height_m(self) -> f64 {
        match self {
            Self::Starts(start) => start.last_m,
            Self::Runs(now) => now.height_m,
        }
    }

    fn is_finite(self) -> bool {
        match self {
            Self::Starts(start) => [start.pushed_m_s, start.pushed_m, start.sum_m, start.sum_s_m]
                .into_iter()
                .all(f64::is_finite),
            Self::Runs(now) => {
                (now.height_m * FEET_PER_METRE).is_finite() && now.climb_fpm().is_finite()
            }
        }
    }
}

impl Start {
    /// The first measurement.
    const fn new(at: Time, measured_m: f64) -> Self {
        Self {
            first: at,
            first_m: measured_m,
            at,
            last_m: measured_m,
            pushed_m_s: 0.0,
            pushed_m: 0.0,
            count: 1.0,
            sum_s: 0.0,
            sum_m: 0.0,
            sum_s_s: 0.0,
            sum_s_m: 0.0,
        }
    }

    /// With one measurement more. When the start is over the filter goes on from the line.
    fn after(self, dt_s: f64, measured_m: f64, upward_m_s2: f64, at: Time) -> Memory {
        let pushed_m = self.pushed_m + (self.pushed_m_s + upward_m_s2 * dt_s / 2.0) * dt_s;
        let passed = at.since(self.first).unwrap_or_default();
        let (time_s, rise_m) = (passed.as_secs_f64(), measured_m - self.first_m - pushed_m);
        let next = Self {
            at,
            last_m: measured_m,
            pushed_m_s: self.pushed_m_s + upward_m_s2 * dt_s,
            pushed_m,
            count: self.count + 1.0,
            sum_s: self.sum_s + time_s,
            sum_m: self.sum_m + rise_m,
            sum_s_s: self.sum_s_s + time_s * time_s,
            sum_s_m: self.sum_s_m + time_s * rise_m,
            ..self
        };
        if passed < START {
            return Memory::Starts(next);
        }
        let [slope_m_s, line_m] = next.line(time_s);
        Memory::Runs(Now {
            at,
            height_m: self.first_m + line_m + pushed_m,
            climb_m_s: slope_m_s + next.pushed_m_s,
        })
    }

    /// The slope of the line, and its height at `time_s`. Two measurements of different times
    /// are in it at least.
    fn line(self, time_s: f64) -> [f64; 2] {
        let spread = self.count * self.sum_s_s - self.sum_s * self.sum_s;
        let slope_m_s = (self.count * self.sum_s_m - self.sum_s * self.sum_m) / spread;
        let middle_s = self.sum_s / self.count;
        [
            slope_m_s,
            self.sum_m / self.count + slope_m_s * (time_s - middle_s),
        ]
    }
}

impl Now {
    fn climb_fpm(self) -> f64 {
        self.climb_m_s * FEET_PER_METRE * 60.0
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
        }
    }
}
