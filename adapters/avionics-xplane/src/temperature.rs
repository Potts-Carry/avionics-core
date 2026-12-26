// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! In which unit X-Plane tells the temperatures of an engine.
//!
//! **This is assumed and not measured.** X-Plane's `DataRefs.txt` says of all four that their
//! unit is that of the aircraft's own gauges, whatever their name says, and gives a dataref that
//! tells which. Of the cylinders another program of ours has it that they are in Celsius in every
//! aircraft. It stands here alone, in [`Temperature::told_in`], a line for each.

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
    /// The assumption. The next flight measures it.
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
