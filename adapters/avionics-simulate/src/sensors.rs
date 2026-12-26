// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One step of all sensors.

use avionics_base::laws::Climb;
use avionics_base::readings::UnitKind;
use avionics_base::step::{Event, Happening};
use avionics_base::time::Time;
use sim_avionics_bay::{Readings, Units};
use sim_core::SimInstant;

use crate::sensed::keep;
use crate::state::{Says, measured, only, says};
use crate::{Powerplant, Ranges, Sensed, equipment, flight, powerplant, satellites, variation};

/// The sensors of an aircraft, with what they said last. A copy goes on from the same moment.
/// Two are equal when they say the same now and will, given the same from here on.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensors {
    ranges: Ranges,
    powerplant: Powerplant,
    /// The climb by each air data unit, the first first.
    climbs: Vec<Climb>,
    /// Whether they begin at the vertical speed of a satellite receiver.
    begins_by_satellites: bool,
    sensed: Sensed,
}

impl Sensors {
    /// The sensors of a set that has `units` and measures within `ranges`. They have said
    /// nothing yet.
    #[must_use]
    pub fn new(units: Units, ranges: Ranges) -> Self {
        Self {
            ranges,
            powerplant: Powerplant::NONE,
            climbs: vec![Climb::default(); usize::from(units.air)],
            begins_by_satellites: false,
            sensed: Sensed::default(),
        }
    }

    /// The same with a unit that listens to the engines and the tanks. Without it there is none.
    #[must_use]
    pub const fn with_powerplant(mut self, powerplant: Powerplant) -> Self {
        self.powerplant = powerplant;
        self
    }

    /// The same with air data units that begin at the vertical speed of the satellites, wherever
    /// a receiver has a valid one. So they tell a vertical speed at once at power-on, after a
    /// gap and after a jump, and not only after half a second. An air data unit by itself knows
    /// no satellites, so this is for a deck to ask for.
    #[must_use]
    pub const fn beginning_by_satellites(mut self) -> Self {
        self.begins_by_satellites = true;
        self
    }

    /// Takes what the units have at this step, and gives what each of them said last. A unit
    /// that has measured nothing new says the same again, with the same instant.
    pub fn sense(&mut self, readings: &Readings<'_>) -> &Sensed {
        let now = instant(readings.now);
        for (number, reading) in (1..=u8::MAX).zip(readings.attitudes) {
            let kind = UnitKind::Attitude;
            let (attitude, heading) = match reading.as_ref().map(says) {
                Some(Says::Measured(reading)) => flight::lie(number, reading, &self.ranges),
                Some(Says::Only(state)) => (
                    only(now, kind, number, state),
                    only(now, kind, number, state),
                ),
                Some(Says::NothingNew) | None => continue,
            };
            keep(&mut self.sensed.attitude, attitude);
            keep(&mut self.sensed.heading, heading);
        }
        // Only a receiver that has a fix at this step is asked for it.
        let (mut begins_at, mut variation) = (None, None);
        for (number, receiver) in (1..=u8::MAX).zip(readings.receivers) {
            if let Some(fix) = &receiver.fix {
                let geoid_m = readings.antenna.geoid_m;
                let (position, track) = satellites::fix(number, fix, geoid_m, &self.ranges);
                let climbs = position.read_at(now).vertical_speed;
                begins_at = begins_at.or(climbs.valid());
                variation = variation.or_else(|| Some(variation::variation(number, fix)));
                keep(&mut self.sensed.position, position);
                keep(&mut self.sensed.track, track);
                keep(&mut self.sensed.utc, satellites::utc(number, fix));
            }
        }
        // It rests on the first receiver that has a fix, and grows old when none has.
        self.sensed.variation = variation.or(self.sensed.variation);
        let begins_at = begins_at.filter(|_| self.begins_by_satellites);
        // The reference of the same number is the one beside an air data unit.
        let beside = readings.attitudes.iter();
        let beside = beside.map(|reading| reading.as_ref().and_then(measured));
        let beside = beside.chain(std::iter::repeat(None));
        let units = (1..=u8::MAX).zip(readings.air).zip(beside);
        for (((number, reading), beside), climb) in units.zip(&mut self.climbs) {
            let air = match reading.as_ref().map(says) {
                Some(Says::Measured(reading)) => {
                    let upward = beside.and_then(flight::upward_m_s2);
                    flight::air(number, reading, upward, (climb, begins_at), &self.ranges)
                }
                Some(Says::Only(state)) => {
                    *climb = Climb::default();
                    only(now, UnitKind::AirData, number, state)
                }
                Some(Says::NothingNew) | None => continue,
            };
            keep(&mut self.sensed.air, air);
        }
        let airframe_at = instant(readings.airframe_at);
        self.sensed.airframe = Some(equipment::airframe(airframe_at, readings.airframe));
        self.sensed.powerplant = powerplant::hear(airframe_at, readings.airframe, &self.powerplant);
        // An aircraft with systems moves the servos with them.
        let servos_at = readings.signals_at.map_or(airframe_at, instant);
        for servo in equipment::servos(servos_at, &readings.servos) {
            keep(&mut self.sensed.servos, servo);
        }
        &self.sensed
    }

    /// Hears of an event. When the simulator has gone back, what was said before belongs to
    /// another flight and is forgotten. Without the event nothing is: a message of an instant
    /// that has not come yet fails by itself where it is read.
    pub fn hear(&mut self, event: &Event) {
        if event.what == Happening::Rewind {
            self.sensed = Sensed::default();
            self.climbs.fill(Climb::default());
        }
    }
}

/// An instant of the simulator's clock on the clock of the avionics, which starts with it.
#[must_use]
pub fn instant(at: SimInstant) -> Time {
    Time::from_micros(at.to_nanos().unwrap_or(u64::MAX) / 1_000)
}
