// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the unit says that hears the engines, the tanks and the batteries.

use std::num::NonZeroU8;

use avionics_base::readings::{
    Battery, Cylinder, Engine, Message, Quantity, Range, Reading, Tank, UnitKind,
};
use avionics_base::time::Time;

use super::reading;
use crate::installation::{Powerplant, Ranges};
use crate::names::{self, BATTERIES, CYLINDERS, ENGINES, FUEL, Name, TANKS, up_to};
use crate::record::{Condition, Record};

/// What it said last.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Heard {
    pub(super) engines: Vec<Message<Engine>>,
    pub(super) cylinders: Vec<Message<Cylinder>>,
    pub(super) tanks: Vec<Message<Tank>>,
    pub(super) batteries: Vec<Message<Battery>>,
}

/// The unit, as it is in a record.
struct Interface<'a> {
    record: &'a Record,
    fitted: &'a Powerplant,
    /// Of all gauges of the engines, of which the simulator has one fault.
    gauges: Condition,
}

/// What it says in `record`, all of the moment `at`.
pub(super) fn hear(record: &Record, at: Time, fitted: &Powerplant, ranges: &Ranges) -> Heard {
    let unit = Interface {
        record,
        fitted,
        gauges: record.condition(names::ENGINE_FAILS),
    };
    let engines = || counted(fitted.engines, ENGINES);
    let cylinders = engines().flat_map(|engine| {
        let cylinders = counted(fitted.each.cylinders, CYLINDERS);
        cylinders.map(move |(_, cylinder)| (engine, cylinder))
    });
    let tanks = counted(fitted.tanks, TANKS).zip(FUEL);
    Heard {
        engines: engines()
            .map(|engine| message(at, unit.engine(engine)))
            .collect(),
        cylinders: cylinders
            .map(|(engine, cylinder)| message(at, unit.cylinder(engine, cylinder)))
            .collect(),
        tanks: tanks
            .map(|((_, tank), name)| message(at, unit.tank(tank, name)))
            .collect(),
        batteries: counted(fitted.batteries, BATTERIES)
            .map(|battery| message(at, unit.battery(battery, ranges)))
            .collect(),
    }
}

fn message<T>(at: Time, body: T) -> Message<T> {
    Message::measured(at, UnitKind::EngineInterface, 1, body)
}

/// The numbers of `fitted` things, of which `most` are read, for the simulator and for a reading.
fn counted(fitted: usize, most: usize) -> impl Iterator<Item = (u32, NonZeroU8)> {
    let of = |number| Some((number, u8::try_from(number).ok().and_then(NonZeroU8::new)?));
    up_to(fitted, most).filter_map(of)
}

impl Interface<'_> {
    fn engine(&self, (index, engine): (u32, NonZeroU8)) -> Engine {
        let each = &self.fitted.each;
        Engine {
            engine,
            speed: self.gauge(names::SPEED, index, each.speed),
            fan_speed: self.gauge(names::FAN_SPEED, index, each.fan_speed),
            core_speed: self.gauge(names::CORE_SPEED, index, each.core_speed),
            manifold_pressure: self.gauge(names::MANIFOLD_PRESSURE, index, each.manifold_pressure),
            turbine_temperature: self.gauge(
                names::TURBINE_TEMPERATURE,
                index,
                each.turbine_temperature,
            ),
            oil_pressure: self.gauge(names::OIL_PRESSURE, index, each.oil_pressure),
            oil_temperature: self.gauge(names::OIL_TEMPERATURE, index, each.oil_temperature),
            fuel_pressure: self.gauge(names::FUEL_PRESSURE, index, each.fuel_pressure),
            fuel_flow: self.gauge(names::FUEL_FLOW, index, each.fuel_flow),
            starter: self.sign(names::STARTER, index),
            ignition: self.sign(names::IGNITION, index),
            fire: self.sign(names::FIRE, index),
        }
    }

    fn cylinder(&self, (index, engine): (u32, NonZeroU8), cylinder: NonZeroU8) -> Cylinder {
        let each = &self.fitted.each;
        Cylinder {
            engine,
            cylinder,
            exhaust: self.gauge(names::EXHAUST, index, each.exhaust),
            head: self.gauge(names::HEAD, index, each.head),
        }
    }

    fn tank(&self, tank: NonZeroU8, name: Name) -> Tank {
        let gallons = self.record.value(name);
        let pounds = gallons.zip(self.record.value(names::FUEL_WEIGHT));
        let pounds = pounds.map(|(gallons, each)| gallons * each);
        let condition = self.record.condition(names::FUEL_FAILS);
        Tank {
            fuel: sensor(condition, pounds, self.fitted.fuel),
            ..Tank::of(tank)
        }
    }

    /// A battery that is charged tells zero for both, and so does one that is not connected. Then
    /// nothing is known of it.
    fn battery(&self, (index, battery): (u32, NonZeroU8), ranges: &Ranges) -> Battery {
        let told = |name| self.record.of(name, index).filter(|value| *value != 0.0);
        // The simulator counts what the battery gives, the avionics what it gets.
        let current = told(names::BATTERY_LOAD).map(|amperes| -amperes);
        let volts = told(names::BATTERY_VOLTS);
        Battery {
            battery,
            volts: reading(Condition::Works, volts, ranges.volts),
            current: reading(Condition::Works, current, ranges.load),
        }
    }

    fn gauge<Q: Quantity>(&self, name: Name, engine: u32, range: Option<Range<Q>>) -> Reading<Q> {
        sensor(self.gauges, self.record.of(name, engine), range)
    }

    /// What an engine does. Of what is not fitted the record has nothing, since it is not asked for.
    fn sign(&self, name: Name, engine: u32) -> Reading<bool> {
        super::told(self.record.of(name, engine))
    }
}

/// What a sensor tells, if it is fitted.
fn sensor<Q: Quantity>(
    condition: Condition,
    value: Option<f64>,
    range: Option<Range<Q>>,
) -> Reading<Q> {
    range.map_or_else(Reading::no_data, |range| reading(condition, value, range))
}
