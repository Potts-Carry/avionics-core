// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the sensors of the engines, the tanks and the batteries say.
//!
//! One unit can hear several engines, and two units the same one. So each of these says itself
//! which one it is about, and a rate is taken only between two messages of the same source that
//! are about the same one. They have no default, since there is none without a number.

use core::num::NonZeroU8;

use super::{
    Amperes, Celsius, InchesOfMercury, Kind, Percent, Pounds, PoundsPerHour, PoundsPerSquareInch,
    Reading, RevolutionsPerMinute, State, Told, Volts,
};

/// What the sensors of an engine say. An aircraft has only some of them; the others have no data.
///
/// ```
/// use core::num::NonZeroU8;
/// use avionics_base::readings::{Engine, Reading};
///
/// let starting = Engine {
///     starter: Reading::told(true),
///     ..Engine::of(NonZeroU8::MIN)
/// };
/// assert_eq!(starting.speed.valid(), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Engine {
    /// Which engine it is, from one, from the left.
    pub engine: NonZeroU8,
    /// The speed of the crankshaft.
    pub speed: Reading<RevolutionsPerMinute>,
    /// The speed of the fan and what turns with it, of the greatest it is made for.
    pub fan_speed: Reading<Percent>,
    /// The speed of the core, of the greatest it is made for.
    pub core_speed: Reading<Percent>,
    /// The pressure in the intake, behind the throttle.
    pub manifold_pressure: Reading<InchesOfMercury>,
    /// The temperature of the gas between the stages of the turbine.
    pub turbine_temperature: Reading<Celsius>,
    /// The pressure of the oil.
    pub oil_pressure: Reading<PoundsPerSquareInch>,
    /// The temperature of the oil.
    pub oil_temperature: Reading<Celsius>,
    /// The pressure of the fuel.
    pub fuel_pressure: Reading<PoundsPerSquareInch>,
    /// The fuel that it takes.
    pub fuel_flow: Reading<PoundsPerHour>,
    /// The starter turns it.
    pub starter: Reading<bool>,
    /// What ignites the fuel has power.
    pub ignition: Reading<bool>,
    /// A fire is detected.
    pub fire: Reading<bool>,
}

/// What the sensors of a cylinder say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cylinder {
    /// Which engine it belongs to, from one, from the left.
    pub engine: NonZeroU8,
    /// Which of its cylinders it is, from one.
    pub cylinder: NonZeroU8,
    /// The temperature of its exhaust gas.
    pub exhaust: Reading<Celsius>,
    /// The temperature of its head.
    pub head: Reading<Celsius>,
}

/// What the sensors of a fuel tank say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tank {
    /// Which tank it is, from one.
    pub tank: NonZeroU8,
    /// The fuel in it by weight. A deck that shows gallons knows what one weighs. A host that is
    /// told gallons weighs them by that same figure, so that the deck shows them again.
    pub fuel: Reading<Pounds>,
    /// The temperature of the fuel.
    pub temperature: Reading<Celsius>,
}

/// What is measured of a battery.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Battery {
    /// Which battery it is, from one.
    pub battery: NonZeroU8,
    /// Its voltage.
    pub volts: Reading<Volts>,
    /// Its current: above zero it is charged, below it gives.
    pub current: Reading<Amperes>,
}

impl Engine {
    /// The one of this number, of which nothing is known.
    #[must_use]
    pub const fn of(engine: NonZeroU8) -> Self {
        Self {
            engine,
            speed: Reading::no_data(),
            fan_speed: Reading::no_data(),
            core_speed: Reading::no_data(),
            manifold_pressure: Reading::no_data(),
            turbine_temperature: Reading::no_data(),
            oil_pressure: Reading::no_data(),
            oil_temperature: Reading::no_data(),
            fuel_pressure: Reading::no_data(),
            fuel_flow: Reading::no_data(),
            starter: Reading::no_data(),
            ignition: Reading::no_data(),
            fire: Reading::no_data(),
        }
    }
}

impl Cylinder {
    /// The one of this number in that `engine`, of which nothing is known.
    #[must_use]
    pub const fn of(engine: NonZeroU8, cylinder: NonZeroU8) -> Self {
        Self {
            engine,
            cylinder,
            exhaust: Reading::no_data(),
            head: Reading::no_data(),
        }
    }
}

impl Tank {
    /// The one of this number, of which nothing is known.
    #[must_use]
    pub const fn of(tank: NonZeroU8) -> Self {
        Self {
            tank,
            fuel: Reading::no_data(),
            temperature: Reading::no_data(),
        }
    }
}

impl Battery {
    /// The one of this number, of which nothing is known.
    #[must_use]
    pub const fn of(battery: NonZeroU8) -> Self {
        Self {
            battery,
            volts: Reading::no_data(),
            current: Reading::no_data(),
        }
    }
}

impl Told for Engine {
    const KIND: Kind = Kind::Equipment;

    fn outdated(self, state: State) -> Self {
        Self {
            engine: self.engine,
            speed: self.speed.outdated(state),
            fan_speed: self.fan_speed.outdated(state),
            core_speed: self.core_speed.outdated(state),
            manifold_pressure: self.manifold_pressure.outdated(state),
            turbine_temperature: self.turbine_temperature.outdated(state),
            oil_pressure: self.oil_pressure.outdated(state),
            oil_temperature: self.oil_temperature.outdated(state),
            fuel_pressure: self.fuel_pressure.outdated(state),
            fuel_flow: self.fuel_flow.outdated(state),
            starter: self.starter.outdated(state),
            ignition: self.ignition.outdated(state),
            fire: self.fire.outdated(state),
        }
    }
}

impl Told for Cylinder {
    const KIND: Kind = Kind::Equipment;

    fn outdated(self, state: State) -> Self {
        Self {
            exhaust: self.exhaust.outdated(state),
            head: self.head.outdated(state),
            ..self
        }
    }
}

impl Told for Tank {
    const KIND: Kind = Kind::Equipment;

    fn outdated(self, state: State) -> Self {
        Self {
            fuel: self.fuel.outdated(state),
            temperature: self.temperature.outdated(state),
            ..self
        }
    }
}

impl Told for Battery {
    const KIND: Kind = Kind::Equipment;

    fn outdated(self, state: State) -> Self {
        Self {
            volts: self.volts.outdated(state),
            current: self.current.outdated(state),
            ..self
        }
    }
}
