// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The datarefs of the engines, the tanks and the batteries, by what is fitted of them.
//!
//! The names are those of X-Plane's `DataRefs.txt`. The values of indicators that have failed go
//! on, but that of the engine speed, which is zero then: so the failures are read by themselves.
//! What the failure of the unit that hears all of them does to the values has not been measured.

use crate::installation::{EngineSensors, Powerplant};
use crate::names::ENGINE_INTERFACE_FAILS;

/// Engines, their cylinders, tanks and batteries that X-Plane has in every aircraft, as rel_g_gea.
pub(crate) const ENGINES: usize = 16;
pub(crate) const CYLINDERS: usize = 12;
pub(crate) const TANKS: usize = 9;
pub(crate) const BATTERIES: usize = 8;
/// Engines whose indicators can fail by themselves, and engines of which a fire is told.
const INDICATORS_FAIL: usize = 2;
const FIRES: usize = 8;

/// The failure of the sensors in the tanks, all at once.
pub(crate) const FUEL_FAILS: &str = "sim/operation/failures/rel_g_fuel";

/// What is read of an engine, or of its cylinders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gauge {
    Speed,
    FanSpeed,
    CoreSpeed,
    ManifoldPressure,
    TurbineTemperature,
    OilPressure,
    OilTemperature,
    FuelPressure,
    /// Kilograms a second.
    FuelFlow,
    Exhaust,
    Head,
}

impl Gauge {
    /// The name of its dataref, and the beginning of that of its failure.
    const fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Speed => ("engine_speed_rpm", "RPM_ind_"),
            Self::FanSpeed => ("N1_percent", "N1_ind"),
            Self::CoreSpeed => ("N2_percent", "N2_ind"),
            Self::ManifoldPressure => ("MPR_in_hg", "MP_ind_"),
            Self::TurbineTemperature => ("ITT_deg_cel", "ITTind"),
            Self::OilPressure => ("oil_pressure_psi", "oilp_ind_"),
            Self::OilTemperature => ("oil_temperature_deg_C", "oilt_ind_"),
            Self::FuelPressure => ("fuel_pressure_psi", "fp_ind_"),
            Self::FuelFlow => ("fuel_flow_kg_sec", "FF_ind"),
            Self::Exhaust => ("EGT_CYL_deg_cel", "EGT_ind_"),
            Self::Head => ("CHT_CYL_deg_cel", "CHT_ind_"),
        }
    }

    /// Its dataref for `engine`, counted from none.
    pub(crate) fn of(self, engine: usize) -> String {
        let (name, _) = self.names();
        format!("sim/cockpit2/engine/indicators/{name}[{engine}]")
    }

    /// Its dataref for a `cylinder` of `engine`. X-Plane counts those of all engines through.
    pub(crate) fn of_cylinder(self, engine: usize, cylinder: usize) -> String {
        self.of(engine.saturating_mul(CYLINDERS).saturating_add(cylinder))
    }

    /// The failure of the indicator for `engine`. X-Plane has none for the third engine and on,
    /// so there it does not fail by itself.
    pub(crate) fn fails(self, engine: usize) -> Option<String> {
        let (_, name) = self.names();
        let has = engine < INDICATORS_FAIL;
        has.then(|| format!("sim/operation/failures/rel_{name}{engine}"))
    }

    /// Those that are fitted to an engine, without those of the cylinders.
    fn fitted(each: &EngineSensors) -> impl Iterator<Item = Self> {
        let all = [
            (Self::Speed, each.speed.is_some()),
            (Self::FanSpeed, each.fan_speed.is_some()),
            (Self::CoreSpeed, each.core_speed.is_some()),
            (Self::ManifoldPressure, each.manifold_pressure.is_some()),
            (Self::TurbineTemperature, each.turbine_temperature.is_some()),
            (Self::OilPressure, each.oil_pressure.is_some()),
            (Self::OilTemperature, each.oil_temperature.is_some()),
            (Self::FuelPressure, each.fuel_pressure.is_some()),
            (Self::FuelFlow, each.fuel_flow.is_some()),
        ];
        all.into_iter().filter_map(only_fitted)
    }

    /// Those that are fitted to a cylinder.
    fn of_cylinders(each: &EngineSensors) -> impl Iterator<Item = Self> {
        let all = [
            (Self::Exhaust, each.exhaust.is_some()),
            (Self::Head, each.head.is_some()),
        ];
        let any = each.cylinders > 0;
        all.into_iter().filter(move |_| any).filter_map(only_fitted)
    }
}

/// What an engine does or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sign {
    Starter,
    Ignition,
    Fire,
}

impl Sign {
    /// Its dataref for `engine`. X-Plane tells of no fire in the ninth engine and on.
    pub(crate) fn of(self, engine: usize) -> Option<String> {
        let (name, most) = match self {
            Self::Starter => ("engine/actuators/starter_hit", ENGINES),
            Self::Ignition => ("engine/indicators/igniter_sparking", ENGINES),
            Self::Fire => ("annunciators/engine_fires", FIRES),
        };
        (engine < most).then(|| format!("sim/cockpit2/{name}[{engine}]"))
    }

    fn fitted(each: &EngineSensors) -> impl Iterator<Item = Self> {
        let all = [
            (Self::Starter, each.starter),
            (Self::Ignition, each.ignition),
            (Self::Fire, each.fire),
        ];
        all.into_iter().filter_map(only_fitted)
    }
}

/// What is read of a tank or a battery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Store {
    /// Kilograms.
    Fuel,
    FuelTemperature,
    BatteryVolts,
    /// Taken to be above zero while the battery is charged. Not measured yet.
    BatteryAmperes,
}

impl Store {
    /// Its dataref for the tank or battery `index`, counted from none.
    pub(crate) fn of(self, index: usize) -> String {
        let name = match self {
            Self::Fuel => "fuel/fuel_quantity",
            Self::FuelTemperature => "fuel/fuel_temp_at_fuel_tank",
            Self::BatteryVolts => "electrical/battery_voltage_indicated_volts",
            Self::BatteryAmperes => "electrical/battery_amps",
        };
        format!("sim/cockpit2/{name}[{index}]")
    }
}

fn only_fitted<T>((what, is_fitted): (T, bool)) -> Option<T> {
    is_fitted.then_some(what)
}

/// All that is read of what is fitted.
pub(crate) fn all(fitted: &Powerplant) -> Vec<String> {
    let Powerplant { each, .. } = fitted;
    let mut paths = Vec::new();
    if fitted.engines.max(fitted.tanks).max(fitted.batteries) > 0 {
        paths.push(ENGINE_INTERFACE_FAILS.to_owned());
    }
    for engine in 0..fitted.engines.min(ENGINES) {
        paths.extend(Gauge::fitted(each).map(|gauge| gauge.of(engine)));
        for cylinder in 0..each.cylinders.min(CYLINDERS) {
            let gauges = Gauge::of_cylinders(each);
            paths.extend(gauges.map(|gauge| gauge.of_cylinder(engine, cylinder)));
        }
        let gauges = Gauge::fitted(each).chain(Gauge::of_cylinders(each));
        paths.extend(gauges.filter_map(|gauge| gauge.fails(engine)));
        paths.extend(Sign::fitted(each).filter_map(|sign| sign.of(engine)));
    }
    let tanks = 0..fitted.tanks.min(TANKS);
    if fitted.fuel.is_some() && !tanks.is_empty() {
        paths.push(FUEL_FAILS.to_owned());
        paths.extend(tanks.clone().map(|tank| Store::Fuel.of(tank)));
    }
    if fitted.fuel_temperature.is_some() {
        paths.extend(tanks.map(|tank| Store::FuelTemperature.of(tank)));
    }
    let batteries = 0..fitted.batteries.min(BATTERIES);
    let of_battery = [Store::BatteryVolts, Store::BatteryAmperes];
    paths.extend(batteries.flat_map(|battery| of_battery.map(|what| what.of(battery))));
    paths.extend(crate::temperature::asks(fitted).map(str::to_owned));
    paths
}
