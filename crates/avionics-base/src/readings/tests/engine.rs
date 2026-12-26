// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is said of engines, tanks and batteries.

use core::num::NonZeroU8;

use super::*;

const ONE: NonZeroU8 = NonZeroU8::MIN;
const TWO: NonZeroU8 = ONE.saturating_add(1);

fn engine(engine: NonZeroU8) -> Engine {
    Engine {
        engine,
        speed: whole(),
        fan_speed: whole(),
        core_speed: whole(),
        manifold_pressure: whole(),
        turbine_temperature: whole(),
        oil_pressure: whole(),
        oil_temperature: whole(),
        fuel_pressure: whole(),
        fuel_flow: whole(),
        starter: Reading::told(true),
        ignition: Reading::told(true),
        fire: Reading::told(false),
    }
}

fn states(told: Engine) -> [State; 12] {
    [
        told.speed.state(),
        told.fan_speed.state(),
        told.core_speed.state(),
        told.manifold_pressure.state(),
        told.turbine_temperature.state(),
        told.oil_pressure.state(),
        told.oil_temperature.state(),
        told.fuel_pressure.state(),
        told.fuel_flow.state(),
        told.starter.state(),
        told.ignition.state(),
        told.fire.state(),
    ]
}

#[test]
fn every_reading_of_the_engines_grows_old() {
    grows_old(engine(TWO), states);
    let cylinder = Cylinder {
        engine: TWO,
        cylinder: ONE,
        exhaust: whole(),
        head: whole(),
    };
    grows_old(cylinder, |told| [told.exhaust.state(), told.head.state()]);
    let tank = Tank {
        tank: TWO,
        fuel: whole(),
        temperature: whole(),
    };
    grows_old(tank, |told| [told.fuel.state(), told.temperature.state()]);
    let battery = Battery {
        battery: TWO,
        volts: whole(),
        current: whole(),
    };
    grows_old(battery, |told| [told.volts.state(), told.current.state()]);
}

#[test]
fn nothing_is_known_of_one_that_was_only_named() {
    assert_eq!(states(Engine::of(TWO)), [State::NoData; 12]);
    let cylinder = Cylinder::of(TWO, ONE);
    let of_cylinder = [cylinder.exhaust, cylinder.head];
    assert_eq!(of_cylinder, [Reading::no_data(); 2]);
    let (tank, battery) = (Tank::of(TWO), Battery::of(TWO));
    assert_eq!((tank.fuel.valid(), tank.temperature.valid()), (None, None));
    let of_battery = (battery.volts.valid(), battery.current.valid());
    assert_eq!(of_battery, (None, None));
}

/// One unit hears both engines of a light twin, and two units hear one engine of a jet. A silent
/// one is still known to be about its engine.
#[test]
fn which_engine_it_is_does_not_hang_on_who_hears_it_nor_on_its_age() {
    let heard = |unit, number| {
        let kind = UnitKind::EngineInterface;
        Message::measured(AT, kind, unit, engine(number))
    };
    let engines = [heard(1, ONE), heard(1, TWO), heard(2, TWO)];
    let readings = Readings {
        engines: &engines,
        ..Readings::NONE
    };
    let late = after(Duration::from_secs(60));
    let of_two = |now| {
        let told = readings.engines.iter();
        told.filter(|told| told.read_at(now).engine == TWO)
            .map(|told| told.from().unit().number)
            .eq([1, 2])
    };
    assert!(of_two(AT) && of_two(late));
    let cylinder = message(Cylinder::of(TWO, ONE)).read_at(late);
    assert_eq!((cylinder.engine, cylinder.cylinder), (TWO, ONE));
    assert_eq!(message(Tank::of(TWO)).read_at(late).tank, TWO);
    assert_eq!(message(Battery::of(TWO)).read_at(late).battery, TWO);
}
