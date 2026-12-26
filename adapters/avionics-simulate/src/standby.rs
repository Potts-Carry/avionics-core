// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The standby instrument, which measures by itself.

use avionics_base::laws::Climb;
use avionics_base::readings::{
    AirData, Attitude, Degrees, Heading, Message, State, Unit, UnitKind,
};
use avionics_base::step::{Event, Happening};
use glam::DQuat;
use sim_avionics_bay::{AirData as Air, Attitude as Turned, StandbyReadings};
use sim_core::{SimInstant, StampedReading};
use sim_geo::{LocalFrame, ecef_to_geodetic};

use crate::state::{Says, only, says};
use crate::{Ranges, flight, instant, variation};

/// What a standby instrument errs by. The simulator gives how the aircraft really moves, so an
/// instrument without errors would be better than any there is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StandbyErrors {
    /// It is mounted with its nose this much too high.
    pub pitch: Degrees,
    /// It is mounted with its right side this much too low.
    pub bank: Degrees,
    /// Its magnetometer points this much too far to the right.
    pub heading: Degrees,
    /// Its sensor for the static pressure gives this much too much, pascals.
    pub static_pa: f64,
    /// Its sensor for what the pitot probe has above that gives this much too much, pascals.
    pub impact_pa: f64,
}

impl StandbyErrors {
    /// None at all, for tests.
    pub const NONE: Self = Self {
        pitch: Degrees(0.0),
        bank: Degrees(0.0),
        heading: Degrees(0.0),
        static_pa: 0.0,
        impact_pa: 0.0,
    };
}

/// A standby instrument, with what it said last. A copy goes on from the same moment.
///
/// It is made of the true motion of the aircraft and of errors that stand still. No main
/// instrument may read it: the main ones have units whose errors the simulator works out.
#[derive(Debug, Clone, PartialEq)]
pub struct Standby {
    unit: Unit,
    ranges: Ranges,
    errors: StandbyErrors,
    climb: Climb,
    attitude: Option<Message<Attitude>>,
    heading: Option<Message<Heading>>,
    air: Option<Message<AirData>>,
}

impl Standby {
    /// Standby instrument `number`, from one, which measures within `ranges` and errs by
    /// `errors`. It has said nothing yet.
    #[must_use]
    pub fn new(number: u8, ranges: Ranges, errors: StandbyErrors) -> Self {
        Self {
            unit: Unit {
                kind: UnitKind::Standby,
                number,
            },
            ranges,
            errors,
            climb: Climb::default(),
            attitude: None,
            heading: None,
            air: None,
        }
    }

    /// Takes what there is for it to measure at the step of `now`. When there is nothing new it
    /// says the same again, with the same instant.
    pub fn sense(&mut self, now: SimInstant, reading: Option<&StampedReading<StandbyReadings>>) {
        let Unit { kind, number } = self.unit;
        match reading.map(says) {
            Some(Says::Measured(reading)) => self.measure(reading),
            Some(Says::Only(state)) => {
                let now = instant(now);
                self.climb = Climb::default();
                self.attitude = Some(only(now, kind, number, state));
                self.heading = Some(only(now, kind, number, state));
                self.air = Some(only(now, kind, number, state));
            }
            Some(Says::NothingNew) | None => {}
        }
    }

    fn measure(&mut self, reading: &StampedReading<StandbyReadings>) {
        let (turned, has_north) = self.turned(&reading.value);
        let turned = StampedReading::new(turned, reading.timestamp, reading.validity);
        let (attitude, heading) = flight::lie(self.unit, &turned, &self.ranges);
        self.attitude = Some(attitude);
        let Unit { kind, number } = self.unit;
        self.heading = Some(if has_north {
            heading
        } else {
            only(instant(reading.timestamp), kind, number, State::NoData)
        });
        let ports = reading.value.air.as_ref();
        let ports = StampedReading::new(self.ports(ports), reading.timestamp, reading.validity);
        let upward_m_s2 = flight::upward_m_s2(&turned);
        self.air = Some(flight::air(
            self.unit,
            &ports,
            upward_m_s2,
            // It hears no satellites.
            (&mut self.climb, None),
            &self.ranges,
        ));
    }

    /// How the instrument itself lies, turns and is pushed, and whether the magnetic field has
    /// a north where it is.
    fn turned(&self, reading: &StandbyReadings) -> (Turned, bool) {
        let motion = &reading.motion;
        let place = ecef_to_geodetic(motion.position_ecef);
        let to_earth = DQuat::from_mat3(&LocalFrame::at(&place).ned_to_ecef());
        let east_deg = variation::east_deg(&place);
        let StandbyErrors {
            pitch: Degrees(pitch_deg),
            bank: Degrees(bank_deg),
            heading: Degrees(heading_deg),
            ..
        } = self.errors;
        let to_north_deg = heading_deg - east_deg.unwrap_or(0.0);
        // From the axes of the instrument to those of the aircraft.
        let askew = DQuat::from_rotation_y(pitch_deg.to_radians())
            * DQuat::from_rotation_x(bank_deg.to_radians());
        let felt = askew.conjugate();
        let to_level = DQuat::from_rotation_z(to_north_deg.to_radians())
            * to_earth.conjugate()
            * motion.attitude
            * askew;
        let turned = Turned {
            body_to_level: to_level,
            rates_body_rad_s: felt * motion.angular_rate_body,
            specific_force_m_s2: reading.specific_force_m_s2.map(|force| felt * force),
        };
        (turned, east_deg.is_some())
    }

    /// The pressures as its own sensors give them. It has no probe for the temperature.
    fn ports(&self, air: Option<&Air>) -> Air {
        let StandbyErrors {
            static_pa,
            impact_pa,
            ..
        } = self.errors;
        Air {
            static_pa: air.and_then(|air| air.static_pa).map(|pa| pa + static_pa),
            impact_pa: air.and_then(|air| air.impact_pa).map(|pa| pa + impact_pa),
            temperature_k: None,
        }
    }

    /// How it lies and turns, as it said last.
    #[must_use]
    pub const fn attitude(&self) -> Option<Message<Attitude>> {
        self.attitude
    }

    /// Where its nose points, as it said last. Around the magnetic poles it has no data.
    #[must_use]
    pub const fn heading(&self) -> Option<Message<Heading>> {
        self.heading
    }

    /// What it said last of the air.
    #[must_use]
    pub const fn air(&self) -> Option<Message<AirData>> {
        self.air
    }

    /// Hears of an event, as [`Sensors::hear`](crate::Sensors::hear) does.
    pub fn hear(&mut self, event: &Event) {
        if event.what == Happening::Rewind {
            let Unit { number, .. } = self.unit;
            *self = Self::new(number, self.ranges, self.errors);
        }
    }
}
