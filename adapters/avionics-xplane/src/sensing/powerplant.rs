// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the unit says that hears the engines, the tanks and the batteries.

use std::num::NonZeroU8;

use avionics_base::readings::{
    Battery, Celsius, Cylinder, Engine, Failure, Message, Quantity, Range, Reading, Tank, UnitKind,
};
use avionics_base::time::Time;

use super::{message, numbered, reading};
use crate::datarefs::powerplant::{
    BATTERIES, CYLINDERS, ENGINES, FUEL_FAILS, Gauge, Sign, Store, TANKS,
};
use crate::installation::{Powerplant, Ranges};
use crate::names::ENGINE_INTERFACE_FAILS;
use crate::record::Record;
use crate::temperature::Temperature;

const KG_PER_POUND: f64 = 0.453_592_37;
const S_PER_HOUR: f64 = 3_600.0;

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
    has_failed: bool,
}

/// What it says in `record`, all of the moment `at`.
pub(super) fn hear(record: &Record, at: Time, fitted: &Powerplant, ranges: &Ranges) -> Heard {
    let unit = Interface {
        record,
        fitted,
        has_failed: record.has_failed(ENGINE_INTERFACE_FAILS.trim_end_matches('a')),
    };
    let says = (at, UnitKind::EngineInterface, 1);
    let engines = || counted(fitted.engines, ENGINES);
    let cylinders = engines().flat_map(|engine| {
        let cylinders = counted(fitted.each.cylinders, CYLINDERS);
        cylinders.map(move |cylinder| (engine, cylinder))
    });
    Heard {
        engines: engines()
            .map(|engine| message(says, unit.engine(engine)))
            .collect(),
        cylinders: cylinders
            .map(|(engine, cylinder)| message(says, unit.cylinder(engine, cylinder)))
            .collect(),
        tanks: counted(fitted.tanks, TANKS)
            .map(|tank| message(says, unit.tank(tank)))
            .collect(),
        batteries: counted(fitted.batteries, BATTERIES)
            .map(|battery| message(says, unit.battery(battery, ranges)))
            .collect(),
    }
}

/// The places and the numbers of `fitted` things, of which X-Plane has `most`.
fn counted(fitted: usize, most: usize) -> impl Iterator<Item = (usize, NonZeroU8)> {
    let all = numbered(fitted, most);
    all.filter_map(|(index, number)| Some((index, NonZeroU8::new(number)?)))
}

impl Interface<'_> {
    fn engine(&self, (index, number): (usize, NonZeroU8)) -> Engine {
        use Gauge::{
            CoreSpeed, FanSpeed, FuelFlow, FuelPressure, ManifoldPressure, OilPressure,
            OilTemperature, Speed, TurbineTemperature,
        };
        let each = &self.fitted.each;
        let told = |gauge: Gauge| self.record.value(&gauge.of(index));
        let hot = |gauge, of: Temperature| of.celsius(told(gauge)?, self.record);
        let flow = told(FuelFlow).map(|kg_s| kg_s * S_PER_HOUR / KG_PER_POUND);
        let turbine = hot(TurbineTemperature, Temperature::Turbine);
        let oil = hot(OilTemperature, Temperature::Oil);
        Engine {
            engine: number,
            speed: self.gauge(Speed, index, told(Speed), each.speed),
            fan_speed: self.gauge(FanSpeed, index, told(FanSpeed), each.fan_speed),
            core_speed: self.gauge(CoreSpeed, index, told(CoreSpeed), each.core_speed),
            manifold_pressure: self.gauge(
                ManifoldPressure,
                index,
                told(ManifoldPressure),
                each.manifold_pressure,
            ),
            turbine_temperature: self.gauge(
                TurbineTemperature,
                index,
                turbine,
                each.turbine_temperature,
            ),
            oil_pressure: self.gauge(OilPressure, index, told(OilPressure), each.oil_pressure),
            oil_temperature: self.gauge(OilTemperature, index, oil, each.oil_temperature),
            fuel_pressure: self.gauge(FuelPressure, index, told(FuelPressure), each.fuel_pressure),
            fuel_flow: self.gauge(FuelFlow, index, flow, each.fuel_flow),
            starter: self.sign(Sign::Starter, index),
            ignition: self.sign(Sign::Ignition, index),
            fire: self.sign(Sign::Fire, index),
        }
    }

    fn cylinder(
        &self,
        (engine, of_engine): (usize, NonZeroU8),
        (index, number): (usize, NonZeroU8),
    ) -> Cylinder {
        let each = &self.fitted.each;
        let hot = |gauge: Gauge, of: Temperature, range: Option<Range<Celsius>>| {
            let told = self.record.value(&gauge.of_cylinder(engine, index));
            let celsius = told.and_then(|told| of.celsius(told, self.record));
            self.gauge(gauge, engine, celsius, range)
        };
        Cylinder {
            engine: of_engine,
            cylinder: number,
            exhaust: hot(Gauge::Exhaust, Temperature::Exhaust, each.exhaust),
            head: hot(Gauge::Head, Temperature::Head, each.head),
        }
    }

    fn tank(&self, (index, tank): (usize, NonZeroU8)) -> Tank {
        let value = |what: Store| self.record.value(&what.of(index));
        let pounds = value(Store::Fuel).map(|kg| kg / KG_PER_POUND);
        let fails = self.has_failed || self.record.has_failed(FUEL_FAILS);
        Tank {
            tank,
            fuel: sensor(fails, pounds, self.fitted.fuel),
            temperature: sensor(
                self.has_failed,
                value(Store::FuelTemperature),
                self.fitted.fuel_temperature,
            ),
        }
    }

    fn battery(&self, (index, battery): (usize, NonZeroU8), ranges: &Ranges) -> Battery {
        let value = |what: Store| self.record.value(&what.of(index));
        Battery {
            battery,
            volts: sensor(
                self.has_failed,
                value(Store::BatteryVolts),
                Some(ranges.volts),
            ),
            current: sensor(
                self.has_failed,
                value(Store::BatteryAmperes),
                Some(ranges.load),
            ),
        }
    }

    /// What a gauge of `engine` tells, which can fail by itself.
    fn gauge<Q: Quantity>(
        &self,
        gauge: Gauge,
        engine: usize,
        value: Option<f64>,
        range: Option<Range<Q>>,
    ) -> Reading<Q> {
        let fails = gauge.fails(engine);
        let fails = self.has_failed || fails.is_some_and(|path| self.record.has_failed(&path));
        sensor(fails, value, range)
    }

    /// What an engine does. Of what is not fitted the record has nothing, since it is not asked for.
    fn sign(&self, sign: Sign, engine: usize) -> Reading<bool> {
        let number = sign.of(engine).and_then(|path| self.record.number(&path));
        match number {
            Some(_) if self.has_failed => Reading::failed(Failure::Told),
            Some(number) => Reading::told(number != 0.0),
            None => Reading::no_data(),
        }
    }
}

/// What a sensor tells, if it is fitted.
fn sensor<Q: Quantity>(fails: bool, value: Option<f64>, range: Option<Range<Q>>) -> Reading<Q> {
    range.map_or_else(Reading::no_data, |range| reading(fails, value, range))
}
