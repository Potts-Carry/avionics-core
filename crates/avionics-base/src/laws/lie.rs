// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How an aircraft lies and turns, from its rotation, its gyroscopes and its accelerometers.
//! The axes of the aircraft are forward, right and down.

use libm::{asin, atan2, cos, sin, sqrt};

use super::GRAVITY_M_S2;
use crate::earth::wrap_360;
use crate::readings::{Bearing, Degrees, DegreesPerSecond, Gravities};

/// How far from one the length of a rotation may be.
const LENGTH: f64 = 1e-3;
/// Nearer to the vertical than this cosine of the pitch, about 84 degrees, the heading turns
/// too fast for its rate to mean anything.
const LEAST_COSINE: f64 = 0.1;

/// How an aircraft lies, radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lie {
    pitch: f64,
    bank: f64,
    heading: f64,
}

impl Lie {
    /// From the rotation that takes the axes of the aircraft to north, east and down: a
    /// quaternion, its real part first. None when it is no rotation.
    #[must_use]
    pub fn of(to_level: [f64; 4]) -> Option<Self> {
        let [w, x, y, z] = to_level;
        let length = sqrt(w * w + x * x + y * y + z * z);
        if !((1.0 - LENGTH)..=(1.0 + LENGTH)).contains(&length) {
            return None;
        }
        let [w, x, y, z] = [w / length, x / length, y / length, z / length];
        let nose = [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + w * z),
            2.0 * (x * z - w * y),
        ];
        let [north, east, down] = nose;
        Some(Self {
            pitch: asin((-down).clamp(-1.0, 1.0)),
            bank: atan2(2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)),
            heading: atan2(east, north),
        })
    }

    /// Pitch, nose up.
    #[must_use]
    pub fn pitch(self) -> Degrees {
        Degrees(self.pitch.to_degrees())
    }

    /// Bank, right wing down.
    #[must_use]
    pub fn bank(self) -> Degrees {
        Degrees(self.bank.to_degrees())
    }

    /// Where the nose points, against the north that the rotation is against.
    #[must_use]
    pub fn heading(self) -> Bearing {
        Bearing(wrap_360(self.heading.to_degrees()))
    }

    /// How fast the heading changes, to the right, when the gyroscopes feel `rates_rad_s` about
    /// the axes of the aircraft, radians a second. None near the vertical.
    #[must_use]
    pub fn turn(self, rates_rad_s: [f64; 3]) -> Option<DegreesPerSecond> {
        let [_, right, down] = rates_rad_s;
        let level = cos(self.pitch);
        let turn = (right * sin(self.bank) + down * cos(self.bank)) / level;
        let degrees = turn.to_degrees();
        (level >= LEAST_COSINE && degrees.is_finite()).then_some(DegreesPerSecond(degrees))
    }

    /// The acceleration upward with gravity removed, metres a second squared, when the
    /// accelerometers feel `force_m_s2` along the axes of the aircraft.
    #[must_use]
    pub fn upward_m_s2(self, force_m_s2: [f64; 3]) -> Option<f64> {
        let [forward, right, down] = force_m_s2;
        let level = cos(self.pitch);
        let down_m_s2 = -forward * sin(self.pitch)
            + right * sin(self.bank) * level
            + down * cos(self.bank) * level;
        let upward = -down_m_s2 - GRAVITY_M_S2;
        upward.is_finite().then_some(upward)
    }
}

/// The force that moves the ball of a slip indicator, to the right, when the accelerometers
/// feel `right_m_s2` along the wings. It is zero in a coordinated turn.
#[must_use]
pub fn side_force(right_m_s2: f64) -> Option<Gravities> {
    let force = right_m_s2 / GRAVITY_M_S2;
    force.is_finite().then_some(Gravities(force))
}

/// The load factor, when the accelerometers feel `down_m_s2` along the axis of the aircraft that
/// points down through its floor: one in level steady flight, and above zero while the crew is
/// pushed into the seats.
#[must_use]
pub fn load_factor(down_m_s2: f64) -> Option<Gravities> {
    let factor = -down_m_s2 / GRAVITY_M_S2;
    factor.is_finite().then_some(Gravities(factor))
}
