// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The simulator as a host of avionics has it: its frames, its state and how the time goes on.

use std::time::{Duration, Instant};

use avionics_base::step::{Event, Events, Pacer, Steps};
use avionics_base::transponder::Squawk;
use avionics_base::tuning::Tune;

use crate::error::{SquawkError, TuneError};
use crate::installation::Installation;
use crate::moments::{Flown, Went};
use crate::names;
use crate::record::Record;
use crate::simulator::{self, Frame, Heard, Simulator};
use crate::standstill::{Frames, LATE};
use crate::{transponder, tuning};

/// The longest wait for a frame.
pub const PATIENCE: Duration = Duration::from_millis(20);

/// Twice as much as a way may hold. What is still waiting then is of the next turn.
const MOST_HEARD: usize = 128;
/// The cameras from this number on belong to the menus, and those before to a flight.
const MENUS: f64 = 11.0;
/// The clock that comes once a second is this much ahead of the last frame only when frames are
/// missing, seconds.
const MISSING_S: f64 = 1.0;

/// What the simulation does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Simulation {
    /// It goes on. A frame that is late by [`LATE`] at most changes nothing.
    Flies,
    /// It is paused, as the simulator itself says, or the aircraft is moved about without flying.
    Paused,
    /// The simulator is in its menus or loads a flight. None of what it tells is read.
    NoFlight,
    /// It says nothing new for longer than [`LATE`], and is taken for standing still. That it is for
    /// [`STANDS_STILL`](crate::STANDS_STILL), and for [`FLIES_ON`](crate::FLIES_ON) alone if its clock
    /// is seen to go on.
    StandsStill,
    /// It has said nothing new for longer than that, or never, or it has ended. So it is too when
    /// nothing comes from its menus, in which the frames go on. From then on time passes without
    /// it, and what the units said gets old.
    Silent,
}

/// What a turn brought.
#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    /// What the simulation does.
    pub simulation: Simulation,
    /// What was told of a new moment, for [`Sensors`](crate::Sensors). In a pause they go on
    /// reading the same moment.
    pub record: Option<Record>,
    /// The key events that came and that the installation listens to, the first one first. In the
    /// menus and while the simulator is silent there are none: nobody has a hand on this cockpit
    /// then.
    pub keys: Vec<simulator::Event>,
    /// Another flight begins with this record: the clock went back, or it is another aircraft. What
    /// the deck remembers of the one before is worth nothing.
    pub is_new_flight: bool,
    /// How far the time of the avionics goes on.
    passed: Duration,
    /// How long the flight has lasted, in microseconds, when that does not follow from before.
    clock: Option<u64>,
}

impl Turn {
    /// Moves the time of the avionics on by what this turn took, and sets the clock of the flight
    /// where it does not follow from before: at the first record, in a new flight, and after a
    /// silence through which the time went on without the simulator. Call it before the record is
    /// read. It gives the steps to take, and the event of a clock that was set.
    ///
    /// The time stands still in a pause, in the menus and while the simulator is taken for standing
    /// still, and never goes back.
    pub fn go_on(&self, pacer: &mut Pacer, events: &mut Events) -> (Steps, Option<Event>) {
        let steps = pacer.frame(self.passed);
        let set = self.clock.map(|micros| pacer.set_clock(micros, events));
        (steps, set)
    }
}

/// The simulator behind a way `S`.
///
/// ```
/// # use std::time::Instant;
/// # use avionics_base::{readings::Readings, step::{Events, Pacer}, time::Time};
/// # use avionics_msfs::{Installation, Msfs, Sensed, Sensors, Simulator};
/// # fn step(_: Time, _: Readings<'_>) {}
/// # fn run<S: Simulator>(way: S, fitted: Installation) -> Result<(), S::Error> {
/// let mut sensors = Sensors::new(fitted);
/// let mut msfs = Msfs::open(way, fitted);
/// let (mut pacer, mut events) = (Pacer::new(0), Events::new());
/// let mut sensed = Sensed::default();
/// loop {
///     let turn = msfs.turn_blocking(Instant::now())?;
///     let (steps, _set) = turn.go_on(&mut pacer, &mut events);
///     let record = turn.record.as_ref();
///     if let Some(new) = record.and_then(|record| sensors.sense(record, &pacer)) {
///         sensed = new;
///     }
///     for now in steps {
///         step(now, sensed.readings());
///     }
/// }
/// # }
/// ```
#[derive(Debug)]
pub struct Msfs<S> {
    way: S,
    fitted: Installation,
    flown: Flown,
    aircraft: Option<String>,
    /// Another flight has begun, and nothing of it has been read yet.
    begins: bool,
    /// What the last frame of use told, and when it came.
    told: Option<(Simulation, Instant)>,
    /// When its frames came.
    frames: Frames,
    /// The simulator's clock in the last frame, and as it was told beside the frames, seconds.
    framed_s: Option<f64>,
    seen_s: Option<f64>,
    /// When the last turn was.
    turned: Option<Instant>,
    /// Whether the time of the avionics goes by the clock of the flight.
    is_set: bool,
}

impl<S: Simulator> Msfs<S> {
    /// Asks for what is `fitted` over `way`. The simulator may be started later.
    pub fn open(mut way: S, fitted: Installation) -> Self {
        way.ask(fitted.wanted());
        Self {
            way,
            fitted,
            flown: Flown::default(),
            aircraft: None,
            begins: false,
            told: None,
            frames: Frames::default(),
            framed_s: None,
            seen_s: None,
            turned: None,
            is_set: false,
        }
    }

    /// The title of the aircraft that is flown, if it is known. The installation is that of one
    /// aircraft, so a deck looks here whether it is in it.
    #[must_use]
    pub fn aircraft(&self) -> Option<&str> {
        self.aircraft.as_deref()
    }

    /// Waits for the next frame, for [`PATIENCE`] at most, and takes all that have come. It is
    /// `now` as this begins.
    ///
    /// # Errors
    ///
    /// When the way cannot be used any more.
    pub fn turn_blocking(&mut self, now: Instant) -> Result<Turn, S::Error> {
        let mut turn = Turn {
            simulation: Simulation::Silent,
            record: None,
            keys: Vec::new(),
            is_new_flight: false,
            passed: Duration::ZERO,
            clock: None,
        };
        let mut patience = PATIENCE;
        for _ in 0..MOST_HEARD {
            match self.way.next_blocking(patience)? {
                Heard::Nothing => break,
                // The clock shows whether it is the same flight.
                Heard::Met => {}
                Heard::Frame(frame) => self.take(&frame, now, &mut turn),
                Heard::Clock(clock_s) => self.seen_s = Some(clock_s),
                Heard::Key(event) => turn.keys.push(event),
                Heard::Gone => {
                    self.told = None;
                    self.frames = Frames::default();
                    self.framed_s = None;
                    self.seen_s = None;
                    turn.record = None;
                    turn.keys.clear();
                }
            }
            patience = Duration::ZERO;
        }
        turn.simulation = self.simulation(now);
        if matches!(turn.simulation, Simulation::NoFlight | Simulation::Silent) {
            turn.keys.clear();
        }
        if turn.simulation == Simulation::Silent {
            turn.passed = turn.passed.saturating_add(self.silent_for(now));
            self.is_set = false;
        }
        if turn.record.is_some() {
            turn.is_new_flight = std::mem::take(&mut self.begins);
        }
        self.turned = Some(now);
        Ok(turn)
    }

    /// Sends the frequencies that `tune` asks for, once, to one of the radios that are fitted. It is
    /// `now` as this begins. Whether the radio has taken them the next records tell.
    ///
    /// # Errors
    ///
    /// When the simulation neither flies nor is paused, or there is no such radio or no such frequency:
    /// then nothing is sent. Also when the connection breaks. Nothing of it is sent later.
    pub fn tune(&mut self, tune: &Tune, now: Instant) -> Result<(), TuneError> {
        if !self.has_flight(now) {
            return Err(TuneError::NoFlight);
        }
        for event in tuning::events(tune, &self.fitted)? {
            self.way.send(event)?;
        }
        Ok(())
    }

    /// Sends the code and the identification that `squawk` asks for, once. It is `now` as this begins.
    /// Whether the transponder has taken them the next records tell.
    ///
    /// # Errors
    ///
    /// When the simulation neither flies nor is paused, there is no such transponder, or a mode is asked
    /// for, which the simulator does not take: then nothing is sent. Also when the connection
    /// breaks. Nothing of it is sent later.
    pub fn squawk(&mut self, squawk: &Squawk, now: Instant) -> Result<(), SquawkError> {
        if !self.has_flight(now) {
            return Err(SquawkError::NoFlight);
        }
        for event in transponder::events(squawk, &self.fitted)? {
            self.way.send(event)?;
        }
        Ok(())
    }

    /// Somebody flies, if only in a pause.
    fn has_flight(&self, now: Instant) -> bool {
        let simulation = self.simulation(now);
        matches!(simulation, Simulation::Flies | Simulation::Paused)
    }

    fn take(&mut self, frame: &Frame, now: Instant, turn: &mut Turn) {
        let mut record = Record::read(frame, &self.fitted);
        // Without a clock nobody knows what moment it is of.
        let clock_s = record.value(names::CLOCK);
        let Some(clock_s) = clock_s.filter(|clock_s| clock_s.is_finite() && *clock_s >= 0.0) else {
            return;
        };
        self.framed_s = Some(clock_s);
        let mut went = self.flown.hear(clock_s);
        if frame.aircraft.is_some() && self.aircraft != frame.aircraft {
            // The first is no other.
            if self.aircraft.is_some() {
                self.flown.begin();
                went = Went::Anew;
            }
            self.aircraft.clone_from(&frame.aircraft);
        }
        // It is told with the first record of it.
        self.begins |= went == Went::Anew;
        let camera = record.value(names::CAMERA);
        let is_in_menus = camera.is_none_or(|camera| camera.is_nan() || camera >= MENUS);
        if frame.runs == Some(false) || is_in_menus {
            self.tell(Simulation::NoFlight, now);
            return;
        }
        if record.value(names::SLEWS).is_some_and(|slews| slews != 0.0) {
            self.tell(Simulation::Paused, now);
            return;
        }
        let simulation = if frame.paused == Some(true) {
            Simulation::Paused
        } else if went == Went::On(Duration::ZERO) {
            // No time has gone by. It comes with the next frame.
            return;
        } else {
            Simulation::Flies
        };
        if let (Simulation::Flies, Went::On(passed)) = (simulation, went) {
            self.flown.fly(passed);
            if self.is_set {
                turn.passed = turn.passed.saturating_add(passed);
            }
        }
        if !self.is_set || self.begins {
            turn.clock = Some(self.flown.micros());
        }
        self.is_set = true;
        self.tell(simulation, now);
        record.is_of(self.flown.micros(), self.begins);
        turn.record = Some(record);
    }

    /// A frame of use came at `now`.
    fn tell(&mut self, simulation: Simulation, now: Instant) {
        self.told = Some((simulation, now));
        self.frames.hear(now, simulation != Simulation::NoFlight);
    }

    /// Whether the simulator's clock is seen to go on without a frame: it flies, and nothing is
    /// told of it.
    fn flies_on(&self) -> bool {
        let clocks = self.seen_s.zip(self.framed_s);
        clocks.is_some_and(|(seen_s, framed_s)| seen_s - framed_s > MISSING_S)
    }

    fn simulation(&self, now: Instant) -> Simulation {
        match self.told {
            Some((told, at)) if now.saturating_duration_since(at) <= LATE => told,
            _ if self.frames.stand_still(now, self.flies_on()) => Simulation::StandsStill,
            _ => Simulation::Silent,
        }
    }

    /// How long the simulator has been silent since the last turn. The time in which it was taken
    /// for standing still is not counted.
    fn silent_for(&self, now: Instant) -> Duration {
        let silent = self.frames.still_until(self.flies_on());
        let from = self.turned.max(silent).unwrap_or(now);
        now.saturating_duration_since(from)
    }
}
