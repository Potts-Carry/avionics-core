// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How the aircraft lies, and what the air says.

use avionics_base::laws::{Climb, Lie, airspeed, load_factor, mach, side_force};
use avionics_base::readings::{
    AirData, Attitude, Failure, FeetPerMinute, Heading, Message, Quantity, Reading, State, UnitKind,
};
use sim_avionics_bay::{AirData as Air, Attitude as Turned};
use sim_core::StampedReading;

use crate::ranges::{made, within};
use crate::{Ranges, instant};

const FREEZING_K: f64 = 273.15;

fn lie_of(turned: &Turned) -> Option<Lie> {
    let level = turned.body_to_level;
    Lie::of([level.w, level.x, level.y, level.z])
}

/// What unit `number` says of how the aircraft lies.
pub(crate) fn lie(
    number: u8,
    reading: &StampedReading<Turned>,
    ranges: &Ranges,
) -> (Message<Attitude>, Message<Heading>) {
    let (at, turned) = (instant(reading.timestamp), &reading.value);
    let lie = lie_of(turned);
    // Near the vertical there is no rate of turn, and nothing is broken.
    let turn = lie.map(|lie| lie.turn(turned.rates_body_rad_s.to_array()));
    let attitude = Attitude {
        pitch: angle(lie.map(|lie| lie.pitch().0), -90.0, 90.0),
        bank: angle(lie.map(|lie| lie.bank().0), -180.0, 180.0),
        side_force: turned
            .specific_force_m_s2
            .map_or(Reading::no_data(), |force| {
                made(side_force(force.y), ranges.side_force)
            }),
        load_factor: turned
            .specific_force_m_s2
            .map_or(Reading::no_data(), |force| {
                made(load_factor(force.z), ranges.load_factor)
            }),
        turn: match turn {
            Some(None) => Reading::no_data(),
            turn => made(turn.flatten(), ranges.turn),
        },
    };
    let heading = Heading {
        magnetic: angle(lie.map(|lie| lie.heading().0), 0.0, 360.0),
        magnetometer: State::Valid,
    };
    let kind = UnitKind::Attitude;
    (
        Message::measured(at, kind, number, attitude),
        Message::measured(at, kind, number, heading),
    )
}

/// An angle, if the aircraft lies in any way at all.
fn angle<Q: Quantity>(value: Option<f64>, least: f64, greatest: f64) -> Reading<Q> {
    value.map_or(Reading::failed(Failure::OutOfRange), |value| {
        within(value, least, greatest)
    })
}

/// The acceleration upward with gravity removed, where accelerometers feel one.
pub(crate) fn upward_m_s2(reading: &StampedReading<Turned>) -> Option<f64> {
    let force = reading.value.specific_force_m_s2?;
    lie_of(&reading.value)?.upward_m_s2(force.to_array())
}

/// What air data unit `number` says. The altitude and the vertical speed come from one filter,
/// `climb`, so they go together.
pub(crate) fn air(
    number: u8,
    reading: &StampedReading<Air>,
    upward_m_s2: Option<f64>,
    (climb, begins_at): (&mut Climb, Option<FeetPerMinute>),
    ranges: &Ranges,
) -> Message<AirData> {
    let (at, air) = (instant(reading.timestamp), &reading.value);
    climb.measure_from(at, air.static_pa, upward_m_s2, begins_at);
    let pressures = air.impact_pa.zip(air.static_pa);
    let body = AirData {
        airspeed: air.impact_pa.map_or(Reading::no_data(), |impact_pa| {
            made(airspeed(impact_pa), ranges.airspeed)
        }),
        mach: pressures.map_or(Reading::no_data(), |(impact_pa, static_pa)| {
            made(mach(impact_pa, static_pa), ranges.mach)
        }),
        pressure_altitude: air.static_pa.map_or(Reading::no_data(), |_| {
            made(climb.pressure_altitude(), ranges.pressure_altitude)
        }),
        vertical_speed: match (climb.pressure_altitude(), climb.vertical_speed()) {
            // The filter has not measured for long enough yet.
            (Some(_), None) => Reading::no_data(),
            (None, _) if air.static_pa.is_none() => Reading::no_data(),
            (_, climb) => made(climb, ranges.vertical_speed),
        },
        outside_temperature: air.temperature_k.map_or(Reading::no_data(), |kelvin| {
            Reading::measured(kelvin - FREEZING_K, ranges.outside_temperature)
        }),
    };
    Message::measured(at, UnitKind::AirData, number, body)
}
