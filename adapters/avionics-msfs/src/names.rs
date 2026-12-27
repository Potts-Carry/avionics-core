// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The variables that are asked for, each with its unit.
//!
//! The names and what they stand for are those of the public pages of the simulator's SDK for
//! developers. The units are asked for here; the simulator converts into them.

use avionics_base::readings::{Unit, UnitKind};

use crate::installation::{Installation, Powerplant};
use crate::simulator::Variable;

/// A name and its unit.
pub(crate) type Name = (&'static str, &'static str);

/// Radios of a kind that are read.
pub(crate) const RADIOS: usize = 2;
/// Engines, cylinders of each, tanks and batteries that are read.
pub(crate) const ENGINES: usize = 4;
pub(crate) const CYLINDERS: usize = 12;
pub(crate) const TANKS: usize = 2;
pub(crate) const BATTERIES: usize = 4;

/// How long the simulation has run. It hurries with it. The pages say that it counts from the start
/// of the simulator; that a new flight sets it back to zero was measured by others.
pub(crate) const CLOCK: Name = ("SIMULATION TIME", "seconds");
/// Which camera is used. Those of the menus have the larger numbers.
pub(crate) const CAMERA: Name = ("CAMERA STATE", "number");
/// The aircraft is moved about without flying.
pub(crate) const SLEWS: Name = ("IS SLEW ACTIVE", "bool");

/// How the aircraft itself lies: nose down and left wing down are above zero.
pub(crate) const PITCH: Name = ("PLANE PITCH DEGREES", "degrees");
pub(crate) const BANK: Name = ("PLANE BANK DEGREES", "degrees");
pub(crate) const HEADING: Name = ("PLANE HEADING DEGREES MAGNETIC", "degrees");
pub(crate) const TRUE_HEADING: Name = ("PLANE HEADING DEGREES TRUE", "degrees");
pub(crate) const TURN: Name = ("TURN INDICATOR RATE", "degrees per second");
/// How fast it becomes faster to the right, without gravity.
pub(crate) const TO_THE_RIGHT: Name = ("ACCELERATION BODY X", "feet per second squared");
/// The same towards its roof.
pub(crate) const TO_THE_ROOF: Name = ("ACCELERATION BODY Y", "feet per second squared");

pub(crate) const AIRSPEED: Name = ("AIRSPEED INDICATED", "knots");
pub(crate) const PRESSURE_ALTITUDE: Name = ("PRESSURE ALTITUDE", "feet");
pub(crate) const VERTICAL_SPEED: Name = ("VERTICAL SPEED", "feet per minute");
/// That of the air around the aircraft. The one at its front, which the flight warms, is another
/// variable, `TOTAL AIR TEMPERATURE`, and is not read.
pub(crate) const OUTSIDE_TEMPERATURE: Name = ("AMBIENT TEMPERATURE", "celsius");

pub(crate) const LATITUDE: Name = ("GPS POSITION LAT", "degrees");
pub(crate) const LONGITUDE: Name = ("GPS POSITION LON", "degrees");
pub(crate) const HEIGHT: Name = ("GPS POSITION ALT", "feet");
pub(crate) const GROUND_SPEED: Name = ("GPS GROUND SPEED", "knots");
pub(crate) const TRACK: Name = ("GPS GROUND TRUE TRACK", "degrees");
pub(crate) const CLIMB: Name = ("VELOCITY WORLD Y", "feet per second");

pub(crate) const ON_GROUND: Name = ("SIM ON GROUND", "bool");
pub(crate) const TRIM: Name = ("ELEVATOR TRIM POSITION", "degrees");
pub(crate) const TRIM_UP: Name = ("ELEVATOR TRIM UP LIMIT", "degrees");
pub(crate) const TRIM_DOWN: Name = ("ELEVATOR TRIM DOWN LIMIT", "degrees");

/// The faults: zero is none, one has failed, two is blank.
pub(crate) const ATTITUDE_FAILS: Name = ("PARTIAL PANEL ATTITUDE", "number");
pub(crate) const HEADING_FAILS: Name = ("PARTIAL PANEL HEADING", "number");
pub(crate) const AIRSPEED_FAILS: Name = ("PARTIAL PANEL AIRSPEED", "number");
pub(crate) const ALTITUDE_FAILS: Name = ("PARTIAL PANEL ALTIMETER", "number");
pub(crate) const CLIMB_FAILS: Name = ("PARTIAL PANEL VERTICAL VELOCITY", "number");
pub(crate) const COM_FAILS: Name = ("PARTIAL PANEL COMM", "number");
pub(crate) const ENGINE_FAILS: Name = ("PARTIAL PANEL ENGINE", "number");
pub(crate) const FUEL_FAILS: Name = ("PARTIAL PANEL FUEL INDICATOR", "number");

/// Of each radio, by its number.
pub(crate) const COM_ACTIVE: Name = ("COM ACTIVE FREQUENCY", "kilohertz");
pub(crate) const COM_STANDBY: Name = ("COM STANDBY FREQUENCY", "kilohertz");
pub(crate) const COM_STATUS: Name = ("COM STATUS", "number");
pub(crate) const NAV_ACTIVE: Name = ("NAV ACTIVE FREQUENCY", "kilohertz");
pub(crate) const NAV_STANDBY: Name = ("NAV STANDBY FREQUENCY", "kilohertz");
pub(crate) const NAV_FITTED: Name = ("NAV AVAILABLE", "bool");

/// The only transponder that the simulator has.
pub(crate) const TRANSPONDER: Unit = Unit {
    kind: UnitKind::Transponder,
    number: 1,
};
/// Whether there is one, and its fault, which is like the others.
pub(crate) const SQUAWKS: Name = ("TRANSPONDER AVAILABLE", "bool");
pub(crate) const SQUAWK_FAILS: Name = ("PARTIAL PANEL TRANSPONDER", "number");
/// Its code has an index and the rest has none.
pub(crate) const SQUAWK: Name = ("TRANSPONDER CODE:1", "Bco16");
pub(crate) const SQUAWK_STATE: Name = ("TRANSPONDER STATE", "number");
pub(crate) const IDENTIFIES: Name = ("TRANSPONDER IDENT", "bool");

/// Of each bus and each battery, by its number.
pub(crate) const BUS_VOLTS: Name = ("ELECTRICAL BUS VOLTAGE", "volts");
pub(crate) const BUS_LOAD: Name = ("ELECTRICAL BUS AMPS", "amperes");
pub(crate) const BATTERY_VOLTS: Name = ("ELECTRICAL BATTERY VOLTAGE", "volts");
pub(crate) const BATTERY_LOAD: Name = ("ELECTRICAL BATTERY LOAD", "amperes");

/// Of each engine, by its number.
pub(crate) const SPEED: Name = ("GENERAL ENG RPM", "rpm");
pub(crate) const FAN_SPEED: Name = ("TURB ENG N1", "percent");
pub(crate) const CORE_SPEED: Name = ("TURB ENG N2", "percent");
pub(crate) const MANIFOLD_PRESSURE: Name = ("ENG MANIFOLD PRESSURE", "inches of mercury");
pub(crate) const TURBINE_TEMPERATURE: Name = ("TURB ENG ITT", "celsius");
pub(crate) const OIL_PRESSURE: Name = ("ENG OIL PRESSURE", "psi");
pub(crate) const OIL_TEMPERATURE: Name = ("ENG OIL TEMPERATURE", "celsius");
pub(crate) const FUEL_PRESSURE: Name = ("GENERAL ENG FUEL PRESSURE", "psi");
pub(crate) const FUEL_FLOW: Name = ("ENG FUEL FLOW PPH", "pounds per hour");
pub(crate) const STARTER: Name = ("GENERAL ENG STARTER", "bool");
pub(crate) const IGNITION: Name = ("TURB ENG IS IGNITING", "bool");
pub(crate) const FIRE: Name = ("ENG ON FIRE", "bool");
pub(crate) const EXHAUST: Name = ("ENG EXHAUST GAS TEMPERATURE", "celsius");
pub(crate) const HEAD: Name = ("ENG CYLINDER HEAD TEMPERATURE", "celsius");

/// The fuel of all tanks on a side, and what a gallon of it weighs.
pub(crate) const FUEL: [Name; TANKS] = [
    ("FUEL LEFT QUANTITY", "gallons"),
    ("FUEL RIGHT QUANTITY", "gallons"),
];
pub(crate) const FUEL_WEIGHT: Name = ("FUEL WEIGHT PER GALLON", "pounds");

/// What every aircraft is asked for.
const ALWAYS: [Name; 27] = [
    CLOCK,
    CAMERA,
    SLEWS,
    PITCH,
    BANK,
    HEADING,
    TRUE_HEADING,
    TURN,
    TO_THE_RIGHT,
    TO_THE_ROOF,
    AIRSPEED,
    PRESSURE_ALTITUDE,
    VERTICAL_SPEED,
    LATITUDE,
    LONGITUDE,
    HEIGHT,
    GROUND_SPEED,
    TRACK,
    CLIMB,
    ON_GROUND,
    ATTITUDE_FAILS,
    HEADING_FAILS,
    AIRSPEED_FAILS,
    ALTITUDE_FAILS,
    CLIMB_FAILS,
    COM_FAILS,
    ENGINE_FAILS,
];

/// The name of number `number` of what `name` counts.
pub(crate) fn of(name: Name, number: u32) -> String {
    format!("{}:{number}", name.0)
}

/// All that is asked for of what is `fitted`, each once.
pub(crate) fn all(fitted: &Installation) -> Vec<Variable> {
    let mut asked: Vec<Variable> = Vec::new();
    let mut ask = |name: String, unit| {
        if asked.iter().all(|variable| variable.name != name) {
            asked.push(Variable { name, unit });
        }
    };
    for (name, unit) in ALWAYS {
        ask(name.to_owned(), unit);
    }
    if fitted.ranges.outside_temperature.is_some() {
        ask(OUTSIDE_TEMPERATURE.0.to_owned(), OUTSIDE_TEMPERATURE.1);
    }
    if fitted.pitch_trim {
        for (name, unit) in [TRIM, TRIM_UP, TRIM_DOWN] {
            ask(name.to_owned(), unit);
        }
    }
    if fitted.transponder {
        for (name, unit) in [SQUAWKS, SQUAWK_FAILS, SQUAWK, SQUAWK_STATE, IDENTIFIES] {
            ask(name.to_owned(), unit);
        }
    }
    let coms = up_to(fitted.coms, RADIOS);
    let coms = coms.flat_map(|n| [COM_ACTIVE, COM_STANDBY, COM_STATUS].map(|name| (name, n)));
    let navs = up_to(fitted.navs, RADIOS);
    let navs = navs.flat_map(|n| [NAV_ACTIVE, NAV_STANDBY, NAV_FITTED].map(|name| (name, n)));
    let buses = fitted.buses.iter();
    let buses = buses.flat_map(|n| [BUS_VOLTS, BUS_LOAD].map(|name| (name, *n)));
    let own = fitted.attitude.buses.into_iter().flatten();
    let own = own.map(|bus| (BUS_VOLTS, *bus));
    for (name, number) in coms.chain(navs).chain(buses).chain(own) {
        ask(of(name, number), name.1);
    }
    for (name, number) in powerplant(&fitted.powerplant) {
        let whole = number.map_or_else(|| name.0.to_owned(), |number| of(name, number));
        ask(whole, name.1);
    }
    asked
}

fn powerplant(fitted: &Powerplant) -> impl Iterator<Item = (Name, Option<u32>)> {
    let each = &fitted.each;
    let has_cylinders = each.cylinders > 0;
    let gauges = [
        (SPEED, each.speed.is_some()),
        (FAN_SPEED, each.fan_speed.is_some()),
        (CORE_SPEED, each.core_speed.is_some()),
        (MANIFOLD_PRESSURE, each.manifold_pressure.is_some()),
        (TURBINE_TEMPERATURE, each.turbine_temperature.is_some()),
        (OIL_PRESSURE, each.oil_pressure.is_some()),
        (OIL_TEMPERATURE, each.oil_temperature.is_some()),
        (FUEL_PRESSURE, each.fuel_pressure.is_some()),
        (FUEL_FLOW, each.fuel_flow.is_some()),
        (STARTER, each.starter),
        (IGNITION, each.ignition),
        (FIRE, each.fire),
        (EXHAUST, has_cylinders && each.exhaust.is_some()),
        (HEAD, has_cylinders && each.head.is_some()),
    ];
    let engines = up_to(fitted.engines, ENGINES).flat_map(move |number| {
        let fitted = gauges.into_iter().filter(|(_, is_fitted)| *is_fitted);
        fitted.map(move |(name, _)| (name, Some(number)))
    });
    let has_tanks = fitted.tanks > 0 && fitted.fuel.is_some();
    let tanks = [FUEL_FAILS, FUEL_WEIGHT].into_iter();
    let tanks = tanks.chain(FUEL.into_iter().take(fitted.tanks));
    let tanks = tanks.filter(move |_| has_tanks).map(|name| (name, None));
    let batteries = up_to(fitted.batteries, BATTERIES);
    let batteries =
        batteries.flat_map(|number| [BATTERY_VOLTS, BATTERY_LOAD].map(|name| (name, Some(number))));
    engines.chain(tanks).chain(batteries)
}

/// The numbers of `fitted` things, of which `most` are read. The simulator counts from one.
pub(crate) fn up_to(fitted: usize, most: usize) -> impl Iterator<Item = u32> + Clone {
    (1..=u32::MAX).take(fitted.min(most))
}
