// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the deck says of the aircraft it is in.

use std::time::Duration;

use avionics_base::readings::{
    Amperes, Bearing, Celsius, Degrees, DegreesPerSecond, Feet, FeetPerMinute, Gravities,
    InchesOfMercury, Kilohertz, Knots, Mach, Percent, Pounds, PoundsPerHour, PoundsPerSquareInch,
    Range, RevolutionsPerMinute, Volts,
};

use crate::names;
use crate::simulator::Wanted;
use crate::{transponder, tuning};

/// What each unit can measure. These are figures of the units that the deck has, not of the
/// simulator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranges {
    /// Pitch.
    pub pitch: Range<Degrees>,
    /// Bank.
    pub bank: Range<Degrees>,
    /// Side force.
    pub side_force: Range<Gravities>,
    /// The load factor, in standard gravity: one in level flight.
    pub load_factor: Range<Gravities>,
    /// Rate of turn.
    pub turn: Range<DegreesPerSecond>,
    /// The magnetic heading, and the true track.
    pub bearing: Range<Bearing>,
    /// Airspeed.
    pub airspeed: Range<Knots>,
    /// Mach number, which is reckoned out of the airspeed and the pressure altitude.
    pub mach: Range<Mach>,
    /// Temperature of the still air outside, where a thermometer is fitted.
    pub outside_temperature: Option<Range<Celsius>>,
    /// Pressure altitude.
    pub pressure_altitude: Range<Feet>,
    /// Vertical speed, of the air data unit and of the satellite receiver.
    pub vertical_speed: Range<FeetPerMinute>,
    /// Speed over the ground.
    pub ground_speed: Range<Knots>,
    /// Latitude of the place that the satellite receiver finds.
    pub latitude: Range<Degrees>,
    /// Longitude of that place.
    pub longitude: Range<Degrees>,
    /// Its height above the mean sea level.
    pub height_above_sea: Range<Feet>,
    /// Magnetic variation.
    pub variation: Range<Degrees>,
    /// What a radio to talk with can be tuned to.
    pub com: Range<Kilohertz>,
    /// What a radio to navigate by can be tuned to.
    pub nav: Range<Kilohertz>,
    /// The voltage of a bus or a battery.
    pub volts: Range<Volts>,
    /// The current drawn from a bus, and that of a battery.
    pub load: Range<Amperes>,
}

/// What is measured of each engine. A sensor that is fitted has a range, which is what it can
/// measure and not what a gauge shows: beyond the gauge a value is still a value. Of what is not
/// fitted there is no data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineSensors {
    /// The speed of the crankshaft.
    pub speed: Option<Range<RevolutionsPerMinute>>,
    /// The speed of the fan.
    pub fan_speed: Option<Range<Percent>>,
    /// The speed of the core.
    pub core_speed: Option<Range<Percent>>,
    /// The pressure in the intake.
    pub manifold_pressure: Option<Range<InchesOfMercury>>,
    /// The temperature between the stages of the turbine.
    pub turbine_temperature: Option<Range<Celsius>>,
    /// The pressure of the oil.
    pub oil_pressure: Option<Range<PoundsPerSquareInch>>,
    /// The temperature of the oil.
    pub oil_temperature: Option<Range<Celsius>>,
    /// The pressure of the fuel.
    pub fuel_pressure: Option<Range<PoundsPerSquareInch>>,
    /// The fuel that the engine takes.
    pub fuel_flow: Option<Range<PoundsPerHour>>,
    /// Whether the starter is told of.
    pub starter: bool,
    /// Whether the ignition is told of.
    pub ignition: bool,
    /// Whether there is a detector of fire.
    pub fire: bool,
    /// Cylinders with sensors, twelve at most. The simulator has one temperature for all of an
    /// engine.
    pub cylinders: usize,
    /// The temperature of the exhaust gas of each cylinder.
    pub exhaust: Option<Range<Celsius>>,
    /// The temperature of the head of each cylinder.
    pub head: Option<Range<Celsius>>,
}

impl EngineSensors {
    /// Nothing is measured.
    pub const NONE: Self = Self {
        speed: None,
        fan_speed: None,
        core_speed: None,
        manifold_pressure: None,
        turbine_temperature: None,
        oil_pressure: None,
        oil_temperature: None,
        fuel_pressure: None,
        fuel_flow: None,
        starter: false,
        ignition: false,
        fire: false,
        cylinders: 0,
        exhaust: None,
        head: None,
    };
}

/// What the unit hears that listens to the engines, the tanks and the batteries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Powerplant {
    /// Engines, four at most.
    pub engines: usize,
    /// What is measured of each of them.
    pub each: EngineSensors,
    /// Fuel tanks, two at most: all on the left side, and all on the right.
    pub tanks: usize,
    /// The fuel in each of them.
    pub fuel: Option<Range<Pounds>>,
    /// Batteries whose voltage and current are measured, four at most.
    pub batteries: usize,
}

impl Powerplant {
    /// There is no such unit.
    pub const NONE: Self = Self {
        engines: 0,
        each: EngineSensors::NONE,
        tanks: 0,
        fuel: None,
        batteries: 0,
    };
}

/// The smallest difference that a unit tells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resolution(f64);

impl Resolution {
    /// Steps of `degrees`; none unless that is a number above zero.
    #[must_use]
    pub const fn new(degrees: f64) -> Option<Self> {
        if degrees.is_finite() && degrees > 0.0 {
            Some(Self(degrees))
        } else {
            None
        }
    }

    /// The step that is nearest to `degrees`.
    pub(crate) fn nearest(self, degrees: f64) -> f64 {
        (degrees / self.0).round() * self.0
    }
}

/// The unit that measures how the aircraft lies. This crate is that unit, since the simulator has
/// none whose reading is known to be usable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttitudeUnit {
    /// The smallest difference of pitch, bank and heading that it tells.
    pub resolution: Resolution,
    /// The numbers that the simulator gives the buses that feed it, one of which is enough. When the
    /// deck does not know them it has power whenever the aircraft flies.
    pub buses: Option<&'static [u32]>,
    /// With less than this on each of them it does not work.
    pub least: Volts,
    /// How long it takes to align after its power has come back, or after it has failed.
    pub alignment: Duration,
}

/// What is fitted and what it can measure. The simulator tells of some things that an aircraft does
/// not have, so the deck has to say it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Installation {
    /// What each unit can measure.
    pub ranges: Ranges,
    /// What measures pitch, bank and heading.
    pub attitude: AttitudeUnit,
    /// Radios to talk with, two at most.
    pub coms: usize,
    /// Radios to navigate by, two at most.
    pub navs: usize,
    /// Whether it has a transponder. The simulator has one at most. The code that is read of it is not
    /// certain yet, so no deck shows it.
    pub transponder: bool,
    /// The simulator's key events that the deck listens to, each once, as those of the knobs in the
    /// cockpit. Some send every click, and some the finished value.
    pub keys: &'static [&'static str],
    /// The numbers that the simulator gives the buses of the electric system, 255 at most. The first
    /// is bus 1 for the avionics.
    pub buses: &'static [u32],
    /// Displays. Which bus feeds which of them is not known, so their supply has no data.
    pub displays: u8,
    /// The engines, the tanks and the batteries.
    pub powerplant: Powerplant,
    /// Whether the airframe tells where the pitch trim stands.
    pub pitch_trim: bool,
    /// Slower than this over the ground the satellite receiver tells no track.
    pub least_speed_for_track: Knots,
}

impl Installation {
    /// What the simulator is asked for, and nothing that is not fitted.
    #[must_use]
    pub fn wanted(&self) -> Wanted {
        Wanted {
            variables: names::all(self),
            events: [tuning::names(self), transponder::names(self)].concat(),
            keys: self.keys.to_vec(),
        }
    }
}
