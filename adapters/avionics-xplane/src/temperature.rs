// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! In which unit X-Plane tells the temperatures of an engine.
//!
//! X-Plane's `DataRefs.txt` says of all four that their unit is that of the aircraft's own gauges,
//! whatever their name says, and gives a dataref that tells which. That is not so for the
//! cylinders. It stands here alone, in [`Temperature::told_in`], a line for each.
//!
//! **Measured** in a flight with X-Plane 12.4.4, in one piston aircraft whose four datarefs all say
//! that its gauges are not in Celsius: the exhaust and the heads of the cylinders came in Celsius
//! all the same, within a degree of what X-Plane's world has, and the oil in Fahrenheit, as its
//! gauge showed it.
//!
//! **Assumed:** the turbine, since that aircraft has none, the oil of an aircraft whose dataref
//! says Celsius, and that other aircraft are told alike.

use crate::installation::Powerplant;
use crate::record::Record;

/// A temperature of an engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Temperature {
    /// Between the stages of the turbine.
    Turbine,
    /// Of the oil.
    Oil,
    /// Of the exhaust gas of a cylinder.
    Exhaust,
    /// Of the head of a cylinder.
    Head,
}

/// In what it is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToldIn {
    /// Degrees Celsius in every aircraft.
    Celsius,
    /// What the aircraft's gauges show: Celsius when this dataref is set, else Fahrenheit.
    AsTheGauge(&'static str),
}

impl Temperature {
    /// What was measured, and for the turbine what is assumed: see the module.
    const fn told_in(self) -> ToldIn {
        match self {
            Self::Turbine => ToldIn::AsTheGauge("sim/aircraft/engine/acf_ITT_is_C"),
            Self::Oil => ToldIn::AsTheGauge("sim/aircraft/engine/acf_oilT_is_C"),
            Self::Exhaust => ToldIn::Celsius,
            Self::Head => ToldIn::Celsius,
        }
    }

    /// Degrees Celsius of what was `told` for it in `record`.
    pub(crate) fn celsius(self, told: f64, record: &Record) -> Option<f64> {
        let is_celsius = match self.told_in() {
            ToldIn::Celsius => true,
            // Without the answer the unit is not known.
            ToldIn::AsTheGauge(path) => record.number(path)? != 0.0,
        };
        Some(if is_celsius {
            told
        } else {
            (told - 32.0) / 1.8
        })
    }
}

/// The datarefs that tell the units of what is `fitted`.
pub(crate) fn asks(fitted: &Powerplant) -> impl Iterator<Item = &'static str> {
    let each = &fitted.each;
    let has_cylinders = each.cylinders > 0;
    let all = [
        (Temperature::Turbine, each.turbine_temperature.is_some()),
        (Temperature::Oil, each.oil_temperature.is_some()),
        (
            Temperature::Exhaust,
            has_cylinders && each.exhaust.is_some(),
        ),
        (Temperature::Head, has_cylinders && each.head.is_some()),
    ];
    let any = fitted.engines > 0;
    let all = all
        .into_iter()
        .filter(move |(_, is_fitted)| any && *is_fitted);
    all.filter_map(|(temperature, _)| match temperature.told_in() {
        ToldIn::Celsius => None,
        ToldIn::AsTheGauge(path) => Some(path),
    })
}
