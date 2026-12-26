// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Altitude and speed from pressures.

use libm::{exp, log, pow, sqrt};

use crate::earth::FEET_PER_METRE;
use crate::readings::{AltimeterSetting, Celsius, Feet, Knots, Mach};

/// The air at sea level in the standard atmosphere, ICAO Doc 7488: pascals, kelvin, and the
/// speed of sound in metres a second.
const SEA_PA: f64 = 101_325.0;
const SEA_K: f64 = 288.15;
const SEA_SOUND_M_S: f64 = 340.294;
/// Up to the tropopause it gets colder by this with each metre, and no more from there on.
const LAPSE_K_M: f64 = 0.006_5;
const TROPOPAUSE_M: f64 = 11_000.0;
const TROPOPAUSE_K: f64 = 216.65;
/// Gravity over the gas constant of air, kelvin a metre.
const COLUMN_K_M: f64 = super::GRAVITY_M_S2 / 287.052_87;
/// The pressures of that atmosphere at 20 km and 2 km below the sea, between which its two
/// lowest layers are used.
const LEAST_PA: f64 = 5_474.88;
const GREATEST_PA: f64 = 127_774.5;

/// The altimeter setting of the standard atmosphere, inches of mercury, and the law of the
/// weather services for settings: feet and an exponent (Smithsonian Meteorological Tables).
const STANDARD_INHG: f64 = 29.92;
const SETTING_FT: f64 = 145_366.45;
const SETTING_EXPONENT: f64 = 0.190_284;
pub(crate) const HPA_PER_INHG: f64 = 33.863_89;
/// The settings for which that law is in the lowest layer, inches of mercury.
const SETTINGS_INHG: [f64; 2] = [6.69, 37.73];

const M_S_PER_KNOT: f64 = 1_852.0 / 3_600.0;
/// What a pitot probe has above the static pressure at the speed of sound, as a part of that
/// pressure: 1.2 to the power of 3.5, less one.
const SONIC: f64 = 0.892_929_2;
/// A pitot probe may have this much less than the static pressure, pascals: wind from behind on
/// the ground and the noise of a sensor. With still less it is blocked. Basis: assumed.
const BEHIND_PA: f64 = -250.0;

/// The freezing point of water, kelvin, and the temperatures that air can have where an aircraft
/// flies, degrees Celsius: beyond them the probe is wrong. Basis of the limits: assumed.
const FREEZING_K: f64 = 273.15;
const AIR_C: [f64; 2] = [-100.0, 70.0];

/// The pressure at the tropopause of the standard atmosphere, pascals.
fn tropopause_pa() -> f64 {
    SEA_PA * pow(TROPOPAUSE_K / SEA_K, COLUMN_K_M / LAPSE_K_M)
}

/// The height in the standard atmosphere, metres, where the pressure is `static_pa`; none out
/// of its two lowest layers.
pub(super) fn height_m(static_pa: f64) -> Option<f64> {
    if !(LEAST_PA..=GREATEST_PA).contains(&static_pa) {
        return None;
    }
    let tropopause_pa = tropopause_pa();
    Some(if static_pa >= tropopause_pa {
        let ratio = pow(static_pa / SEA_PA, LAPSE_K_M / COLUMN_K_M);
        SEA_K / LAPSE_K_M * (1.0 - ratio)
    } else {
        TROPOPAUSE_M + TROPOPAUSE_K / COLUMN_K_M * log(tropopause_pa / static_pa)
    })
}

/// The altitude in the standard atmosphere where the pressure is `static_pa` pascals: from 2 km
/// below the sea to 20 km.
#[must_use]
pub fn pressure_altitude(static_pa: f64) -> Option<Feet> {
    Some(Feet(height_m(static_pa)? * FEET_PER_METRE))
}

/// The pressure at the static port, pascals, where the pressure altitude is `altitude`: the way
/// back from [`pressure_altitude`], for a source that tells the altitude alone. None out of the
/// same range.
#[must_use]
pub fn static_pressure(altitude: Feet) -> Option<f64> {
    let metres = altitude.0 / FEET_PER_METRE;
    let static_pa = if metres <= TROPOPAUSE_M {
        let ratio = 1.0 - metres * LAPSE_K_M / SEA_K;
        SEA_PA * pow(ratio, COLUMN_K_M / LAPSE_K_M)
    } else {
        tropopause_pa() * exp((TROPOPAUSE_M - metres) * COLUMN_K_M / TROPOPAUSE_K)
    };
    (LEAST_PA..=GREATEST_PA)
        .contains(&static_pa)
        .then_some(static_pa)
}

/// What an altimeter set to `setting` shows at the pressure altitude `pressure`; none for a
/// setting that no air at the ground can have.
#[must_use]
pub fn altitude(pressure: Feet, setting: AltimeterSetting) -> Option<Feet> {
    let inhg = match setting {
        AltimeterSetting::Standard => STANDARD_INHG,
        AltimeterSetting::InchesOfMercury { hundredths } => f64::from(hundredths) / 100.0,
        AltimeterSetting::Hectopascals { whole } => f64::from(whole) / HPA_PER_INHG,
    };
    let [least, greatest] = SETTINGS_INHG;
    if !(least..=greatest).contains(&inhg) || !pressure.0.is_finite() {
        return None;
    }
    let shift_ft = SETTING_FT * (1.0 - pow(STANDARD_INHG / inhg, SETTING_EXPONENT));
    Some(Feet(pressure.0 + shift_ft))
}

/// The Mach number at which a pitot probe has `impact_pa` more than the static pressure
/// `static_pa`; none beyond the speed of sound.
fn subsonic(impact_pa: f64, static_pa: f64) -> Option<f64> {
    if !(BEHIND_PA..=SONIC * static_pa).contains(&impact_pa) {
        return None;
    }
    let ratio = impact_pa.max(0.0) / static_pa + 1.0;
    Some(sqrt(5.0 * (pow(ratio, 2.0 / 7.0) - 1.0)))
}

/// The airspeed that an indicator shows when a pitot probe has `impact_pa` pascals more than
/// the static port, up to the speed of sound at sea level. The error of the port is still in it.
#[must_use]
pub fn airspeed(impact_pa: f64) -> Option<Knots> {
    let mach = subsonic(impact_pa, SEA_PA)?;
    Some(Knots(mach * SEA_SOUND_M_S / M_S_PER_KNOT))
}

/// What a pitot probe has above the static port, pascals, where an indicator shows `airspeed`: the
/// way back from [`airspeed`](fn@airspeed), for a source that tells the airspeed alone. None below
/// zero and beyond the speed of sound at sea level.
#[must_use]
pub fn impact_pressure(airspeed: Knots) -> Option<f64> {
    let mach = airspeed.0 * M_S_PER_KNOT / SEA_SOUND_M_S;
    let impact_pa = SEA_PA * (pow(1.0 + 0.2 * mach * mach, 3.5) - 1.0);
    (0.0..=1.0).contains(&mach).then_some(impact_pa)
}

/// The Mach number at `impact_pa` pascals over the static pressure `static_pa`, up to one.
#[must_use]
pub fn mach(impact_pa: f64, static_pa: f64) -> Option<Mach> {
    height_m(static_pa)?;
    subsonic(impact_pa, static_pa).map(Mach)
}

/// How much warmer the still air `outside` is than the standard atmosphere at the pressure
/// altitude `pressure`, degrees; colder below zero. None where [`static_pressure`] has none.
#[must_use]
pub fn above_standard(pressure: Feet, outside: Celsius) -> Option<Celsius> {
    static_pressure(pressure)?;
    let [least, greatest] = AIR_C;
    if !(least..=greatest).contains(&outside.0) {
        return None;
    }
    let metres = (pressure.0 / FEET_PER_METRE).min(TROPOPAUSE_M);
    let standard_c = SEA_K - LAPSE_K_M * metres - FREEZING_K;
    Some(Celsius(outside.0 - standard_c))
}

/// The speed through the air at the Mach number `mach`, up to one, in still air of the
/// temperature `outside`: that of the air, not that at a probe which the flight warms.
#[must_use]
pub fn true_airspeed(mach: Mach, outside: Celsius) -> Option<Knots> {
    let [least, greatest] = AIR_C;
    if !(0.0..=1.0).contains(&mach.0) || !(least..=greatest).contains(&outside.0) {
        return None;
    }
    let sound_m_s = SEA_SOUND_M_S * sqrt((outside.0 + FREEZING_K) / SEA_K);
    Some(Knots(mach.0 * sound_m_s / M_S_PER_KNOT))
}
