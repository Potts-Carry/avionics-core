// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A stand-in for the simulator, with a simple aircraft in it, and the way to it.
//!
//! There are no bytes here. It keeps to what [`simulator`](crate::simulator) says of a way, so that
//! a program behind it cannot tell the two apart. It is itself no proof of how the simulator behaves.

use std::collections::{BTreeMap, VecDeque};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::simulator::{Event, Frame, Heard, NotSent, Simulator, Wanted};

/// Knots of airspeed it keeps, indicated and true.
const IAS_KT: f64 = 100.0;
const TAS_KT: f64 = 105.0;
const VARIATION_DEG: f64 = -11.0;
/// It flies level with the nose this far up, degrees.
const LEVEL_DEG: f64 = 2.0;
const FEET_PER_S2: f64 = 32.174;
const FEET_PER_NM: f64 = 6_076.12;
/// As many frames as a way may hold.
const MOST_HELD: usize = 64;

/// What does not follow from the flight: name, unit, value. A unit that is not this one it refuses.
const STEADY: [(&str, &str, f64); 45] = [
    ("CAMERA STATE", "number", 2.0),
    ("IS SLEW ACTIVE", "bool", 0.0),
    ("SIM ON GROUND", "bool", 0.0),
    ("ELEVATOR TRIM POSITION", "degrees", 2.0),
    ("ELEVATOR TRIM UP LIMIT", "degrees", 16.0),
    ("ELEVATOR TRIM DOWN LIMIT", "degrees", 20.0),
    ("PARTIAL PANEL ATTITUDE", "number", 0.0),
    ("PARTIAL PANEL HEADING", "number", 0.0),
    ("PARTIAL PANEL AIRSPEED", "number", 0.0),
    ("PARTIAL PANEL ALTIMETER", "number", 0.0),
    ("PARTIAL PANEL VERTICAL VELOCITY", "number", 0.0),
    ("PARTIAL PANEL COMM", "number", 0.0),
    ("PARTIAL PANEL ENGINE", "number", 0.0),
    ("PARTIAL PANEL FUEL INDICATOR", "number", 0.0),
    ("COM ACTIVE FREQUENCY:1", "kilohertz", 118_005.0),
    ("COM STANDBY FREQUENCY:1", "kilohertz", 121_500.0),
    ("COM STATUS:1", "number", 0.0),
    ("COM ACTIVE FREQUENCY:2", "kilohertz", 124_350.0),
    ("COM STANDBY FREQUENCY:2", "kilohertz", 119_100.0),
    ("COM STATUS:2", "number", 0.0),
    ("NAV ACTIVE FREQUENCY:1", "kilohertz", 113_950.0),
    ("NAV STANDBY FREQUENCY:1", "kilohertz", 112_300.0),
    ("NAV AVAILABLE:1", "bool", 1.0),
    ("NAV ACTIVE FREQUENCY:2", "kilohertz", 109_950.0),
    ("NAV STANDBY FREQUENCY:2", "kilohertz", 111_700.0),
    ("NAV AVAILABLE:2", "bool", 1.0),
    ("TRANSPONDER AVAILABLE", "bool", 1.0),
    ("PARTIAL PANEL TRANSPONDER", "number", 0.0),
    // The code 1200.
    ("TRANSPONDER CODE:1", "Bco16", 4_608.0),
    ("TRANSPONDER STATE", "number", 4.0),
    ("TRANSPONDER IDENT", "bool", 0.0),
    ("ELECTRICAL BUS VOLTAGE:1", "volts", 28.0),
    ("ELECTRICAL BUS AMPS:1", "amperes", 17.5),
    ("ELECTRICAL BATTERY VOLTAGE:1", "volts", 0.0),
    ("ELECTRICAL BATTERY LOAD:1", "amperes", 0.0),
    ("GENERAL ENG RPM:1", "rpm", 2_300.0),
    ("ENG FUEL FLOW PPH:1", "pounds per hour", 55.0),
    ("ENG OIL PRESSURE:1", "psi", 72.0),
    ("ENG OIL TEMPERATURE:1", "celsius", 82.0),
    ("ENG EXHAUST GAS TEMPERATURE:1", "celsius", 740.0),
    ("ENG CYLINDER HEAD TEMPERATURE:1", "celsius", 185.0),
    ("GENERAL ENG STARTER:1", "bool", 0.0),
    ("FUEL LEFT QUANTITY", "gallons", 20.0),
    ("FUEL RIGHT QUANTITY", "gallons", 21.5),
    ("FUEL WEIGHT PER GALLON", "pounds", 6.0),
];

/// The events that tune a radio, and the frequency that each sets.
const TUNES: [(&str, &str); 8] = [
    ("COM_RADIO_SET_HZ", "COM ACTIVE FREQUENCY:1"),
    ("COM_STBY_RADIO_SET_HZ", "COM STANDBY FREQUENCY:1"),
    ("COM2_RADIO_SET_HZ", "COM ACTIVE FREQUENCY:2"),
    ("COM2_STBY_RADIO_SET_HZ", "COM STANDBY FREQUENCY:2"),
    ("NAV1_RADIO_SET_HZ", "NAV ACTIVE FREQUENCY:1"),
    ("NAV1_STBY_SET_HZ", "NAV STANDBY FREQUENCY:1"),
    ("NAV2_RADIO_SET_HZ", "NAV ACTIVE FREQUENCY:2"),
    ("NAV2_STBY_SET_HZ", "NAV STANDBY FREQUENCY:2"),
];

/// How the aircraft flies.
#[derive(Debug, Clone, Copy)]
struct Flight {
    clock_s: f64,
    altitude_ft: f64,
    latitude_deg: f64,
    longitude_deg: f64,
    heading_deg: f64,
    pitch_deg: f64,
    bank_deg: f64,
}

#[derive(Debug)]
struct Inside {
    /// By name: the unit and the value.
    variables: BTreeMap<String, (&'static str, f64)>,
    flight: Flight,
    /// What it says of itself, if it says it.
    says_state: bool,
    runs: bool,
    paused: bool,
    aircraft: String,
    wanted: Wanted,
    /// What the way has heard and not told yet.
    waiting: VecDeque<Heard>,
    is_met: bool,
    sent: Vec<Event>,
    /// What it has not done yet of that.
    to_do: Vec<Event>,
    is_deaf: bool,
}

/// A stand-in for the simulator, whose aircraft keeps its pitch and its bank over a windless country
/// at sea level's pressure. One bus, one engine, two tanks, two radios of each kind and
/// a transponder work.
///
/// It does nothing by itself: a test lets it fly and send. So a test does not hang on the clock of
/// the computer. How the aircraft lies can be set and not be asked for.
#[derive(Debug)]
pub struct StandIn(Arc<Mutex<Inside>>);

/// The way to a [`StandIn`].
#[derive(Debug)]
pub struct Way(Arc<Mutex<Inside>>);

fn locked(inside: &Mutex<Inside>) -> MutexGuard<'_, Inside> {
    inside.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for StandIn {
    fn default() -> Self {
        Self::start()
    }
}

impl StandIn {
    /// It runs, with the aircraft in the air.
    #[must_use]
    pub fn start() -> Self {
        let steady = STEADY.map(|(name, unit, value)| (name.to_owned(), (unit, value)));
        let mut inside = Inside {
            variables: steady.into(),
            flight: Flight {
                clock_s: 40.0,
                altitude_ft: 3_000.0,
                latitude_deg: 39.13,
                longitude_deg: -75.47,
                heading_deg: 45.0,
                pitch_deg: LEVEL_DEG,
                bank_deg: 0.0,
            },
            says_state: true,
            runs: true,
            paused: false,
            aircraft: "A light single".to_owned(),
            wanted: Wanted::default(),
            waiting: VecDeque::new(),
            is_met: false,
            sent: Vec::new(),
            to_do: Vec::new(),
            is_deaf: false,
        };
        inside.fly(0.0);
        Self(Arc::new(Mutex::new(inside)))
    }

    /// The way to it. There is one connection for all of them.
    #[must_use]
    pub fn way(&self) -> Way {
        Way(Arc::clone(&self.0))
    }

    /// Lets the aircraft lie like this, degrees: nose up and right wing down are above zero. With
    /// a pitch of 2 degrees it flies level, and it turns by its bank.
    pub fn lie(&mut self, pitch_deg: f64, bank_deg: f64) {
        let mut inside = locked(&self.0);
        inside.flight.pitch_deg = pitch_deg;
        inside.flight.bank_deg = bank_deg;
        inside.fly(0.0);
    }

    /// Gives a variable that the simulator has a `value`. Those that follow from the flight, such as
    /// the airspeed, are written anew with every [`fly`](Self::fly). It is `false` for one that
    /// the simulator does not have.
    pub fn set(&mut self, name: &str, value: f64) -> bool {
        let mut inside = locked(&self.0);
        let place = inside.variables.get_mut(name);
        place.map(|(_, is)| *is = value).is_some()
    }

    /// Takes a variable away: the simulator does not know it any more.
    pub fn forget(&mut self, name: &str) {
        locked(&self.0).variables.remove(name);
    }

    /// Flies for `dt_s`.
    pub fn fly(&mut self, dt_s: f64) {
        locked(&self.0).fly(dt_s);
    }

    /// Pauses the flight, or lets it go on. In some pauses of the simulator its clock goes on, so
    /// this holds nobody back who [flies](Self::fly).
    pub fn pause(&mut self, paused: bool) {
        locked(&self.0).paused = paused;
    }

    /// Says that a flight runs, or that none does.
    pub fn run(&mut self, runs: bool) {
        locked(&self.0).runs = runs;
    }

    /// Begins another flight: its clock is at zero.
    pub fn begin(&mut self) {
        let mut inside = locked(&self.0);
        inside.flight.clock_s = 0.0;
        inside.fly(0.0);
    }

    /// Puts another aircraft in the place of this one.
    pub fn load(&mut self, title: &str) {
        title.clone_into(&mut locked(&self.0).aircraft);
    }

    /// Says nothing more of itself: whether it runs or is paused, and which aircraft it has.
    pub fn keep_state_quiet(&mut self) {
        locked(&self.0).says_state = false;
    }

    /// The connection breaks. What was sent and not read is lost.
    pub fn end(&mut self) {
        let mut inside = locked(&self.0);
        inside.is_met = false;
        inside.waiting.clear();
        inside.waiting.push_back(Heard::Gone);
    }

    /// There is a connection again.
    pub fn come_again(&mut self) {
        let mut inside = locked(&self.0);
        inside.is_met = true;
        inside.waiting.push_back(Heard::Met);
    }

    /// Something in its cockpit sends the key event `name` with a `value`. It tells those who listen,
    /// and does nothing by it itself.
    pub fn press(&mut self, name: &str, value: u32) {
        let mut inside = locked(&self.0);
        let mut keys = inside.wanted.keys.iter().copied();
        let heard = keys.find(|key| *key == name);
        if let Some(name) = heard.filter(|_| inside.is_met) {
            inside.waiting.push_back(Heard::Key(Event { name, value }));
        }
    }

    /// Tells its clock, as it does once a second, also when it sends no frames.
    pub fn tell_clock(&mut self) {
        let mut inside = locked(&self.0);
        if inside.is_met {
            let clock_s = inside.flight.clock_s;
            inside.waiting.push_back(Heard::Clock(clock_s));
        }
    }

    /// Sends a frame.
    pub fn send(&mut self) {
        locked(&self.0).send();
    }

    /// Takes events from now on and does nothing of what they ask.
    pub fn turn_a_deaf_ear(&mut self) {
        locked(&self.0).is_deaf = true;
    }

    /// What was sent to it, in the order in which it came.
    #[must_use]
    pub fn events(&self) -> Vec<Event> {
        locked(&self.0).sent.clone()
    }
}

impl Inside {
    fn fly(&mut self, dt_s: f64) {
        let flight = &mut self.flight;
        let speed = TAS_KT * FEET_PER_NM / 3_600.0;
        let turn = (FEET_PER_S2 * flight.bank_deg.to_radians().tan() / speed).to_degrees();
        flight.heading_deg = (flight.heading_deg + turn * dt_s).rem_euclid(360.0);
        let climb = speed * (flight.pitch_deg - LEVEL_DEG).to_radians().sin();
        flight.altitude_ft += climb * dt_s;
        let (east, north) = flight.heading_deg.to_radians().sin_cos();
        let miles = TAS_KT * dt_s / 3_600.0;
        flight.latitude_deg += north * miles / 60.0;
        flight.longitude_deg += east * miles / 60.0 / flight.latitude_deg.to_radians().cos();
        flight.clock_s += dt_s;
        let Flight {
            clock_s,
            altitude_ft,
            latitude_deg,
            longitude_deg,
            heading_deg,
            pitch_deg,
            bank_deg,
        } = *flight;
        // In a turn without slip the aircraft gets faster to the right as gravity pulls it there.
        let slipless = FEET_PER_S2 * bank_deg.to_radians().sin() * pitch_deg.to_radians().cos();
        // It keeps its height or its climb, so the wings carry more than its weight by the bank.
        let level = bank_deg.to_radians().cos();
        let to_the_roof = FEET_PER_S2 * (1.0 / level - level * pitch_deg.to_radians().cos());
        let magnetic = (heading_deg - VARIATION_DEG).rem_euclid(360.0);
        for (name, unit, value) in [
            ("SIMULATION TIME", "seconds", clock_s),
            ("PLANE PITCH DEGREES", "degrees", -pitch_deg),
            ("PLANE BANK DEGREES", "degrees", -bank_deg),
            ("PLANE HEADING DEGREES MAGNETIC", "degrees", magnetic),
            ("PLANE HEADING DEGREES TRUE", "degrees", heading_deg),
            ("TURN INDICATOR RATE", "degrees per second", turn),
            ("ACCELERATION BODY X", "feet per second squared", slipless),
            (
                "ACCELERATION BODY Y",
                "feet per second squared",
                to_the_roof,
            ),
            ("AIRSPEED INDICATED", "knots", IAS_KT),
            ("PRESSURE ALTITUDE", "feet", altitude_ft),
            ("VERTICAL SPEED", "feet per minute", climb * 60.0),
            // That of the standard atmosphere.
            (
                "AMBIENT TEMPERATURE",
                "celsius",
                15.0 - 0.001_981_2 * altitude_ft,
            ),
            ("GPS POSITION LAT", "degrees", latitude_deg),
            ("GPS POSITION LON", "degrees", longitude_deg),
            ("GPS POSITION ALT", "feet", altitude_ft),
            ("GPS GROUND SPEED", "knots", TAS_KT),
            ("GPS GROUND TRUE TRACK", "degrees", heading_deg),
            ("VELOCITY WORLD Y", "feet per second", climb),
        ] {
            self.variables.insert(name.to_owned(), (unit, value));
        }
    }

    /// It does only what tunes a radio or is for the transponder. An identification does not end.
    fn obey(&mut self, event: Event) {
        let (name, value) = match event.name {
            "XPNDR_SET" => ("TRANSPONDER CODE:1", f64::from(event.value)),
            "XPNDR_IDENT_ON" => ("TRANSPONDER IDENT", 1.0),
            _ => return self.tune(event),
        };
        if let Some((_, is)) = self.variables.get_mut(name) {
            *is = value;
        }
    }

    fn tune(&mut self, event: Event) {
        let tuned = TUNES.iter().find(|(name, _)| *name == event.name);
        let place = tuned.and_then(|(_, name)| self.variables.get_mut(*name));
        if let Some((_, khz)) = place {
            *khz = f64::from(event.value) / 1_000.0;
        }
    }

    /// Nobody hears it who has not asked.
    fn send(&mut self) {
        if !self.is_met {
            return;
        }
        let told = self.wanted.variables.iter().map(|asked| {
            let (unit, value) = self.variables.get(&asked.name)?;
            (*unit == asked.unit).then_some(*value)
        });
        let mut frame = Frame::new(told.collect());
        if self.says_state {
            frame.runs = Some(self.runs);
            frame.paused = Some(self.paused);
            frame.aircraft = Some(self.aircraft.clone());
        }
        self.waiting.push_back(Heard::Frame(frame));
        // What was asked for shows a frame later.
        for event in std::mem::take(&mut self.to_do) {
            self.obey(event);
        }
        if self.waiting.len() > MOST_HELD {
            let mut heard = self.waiting.iter();
            let oldest = heard.position(|heard| matches!(heard, Heard::Frame(_)));
            oldest.and_then(|oldest| self.waiting.remove(oldest));
        }
    }
}

impl Simulator for Way {
    type Error = Infallible;

    fn ask(&mut self, wanted: Wanted) {
        let mut inside = locked(&self.0);
        inside.wanted = wanted;
        inside.is_met = true;
        inside.waiting.push_back(Heard::Met);
    }

    /// It never waits: what is to come, only the test can send.
    fn next_blocking(&mut self, _: Duration) -> Result<Heard, Infallible> {
        let next = locked(&self.0).waiting.pop_front();
        Ok(next.unwrap_or(Heard::Nothing))
    }

    fn send(&mut self, event: Event) -> Result<(), NotSent> {
        let mut inside = locked(&self.0);
        if !inside.is_met || !inside.wanted.events.contains(&event.name) {
            return Err(NotSent);
        }
        inside.sent.push(event);
        if !inside.is_deaf {
            inside.to_do.push(event);
        }
        Ok(())
    }
}
