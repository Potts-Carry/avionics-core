// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! X-Plane, as a stand-in, heard over the network of this computer.

use std::net::UdpSocket;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use avionics_base::readings::{Failure, Readings, State};
use avionics_base::step::{Events, Pacer};
use avionics_base::time::Time;

use super::{close, installation};
use crate::{Change, LinkError, Sensed, Sensors, Simulation, StandIn, StandInError, Turn, XPlane};

const FRAME: Duration = Duration::from_millis(20);

/// What a deck keeps of X-Plane.
struct Deck {
    pacer: Pacer,
    events: Events,
    /// All that has passed, as the steps have it.
    now: Time,
    sensors: Sensors,
    sensed: Sensed,
}

impl Deck {
    fn take(&mut self, turn: &Turn) {
        let (steps, _) = turn.go_on(&mut self.pacer, &mut self.events);
        self.now = steps.last().unwrap_or(self.now);
        let record = turn.record.as_ref();
        if let Some(sensed) = record.and_then(|record| self.sensors.sense(record, &self.pacer)) {
            self.sensed = sensed;
        }
    }

    const fn now(&self) -> Time {
        self.now
    }

    fn readings(&self) -> Readings<'_> {
        self.sensed.readings()
    }
}

/// The two, and a clock that goes as the test says.
struct Together {
    xplane: StandIn,
    link: XPlane,
    deck: Deck,
    now: Instant,
}

impl Together {
    fn start() -> Self {
        let xplane = StandIn::start().unwrap();
        let link = XPlane::open(xplane.address(), installation()).unwrap();
        let deck = Deck {
            pacer: Pacer::new(0),
            events: Events::new(),
            now: Time::START,
            sensors: Sensors::new(installation()),
            sensed: Sensed::default(),
        };
        let now = Instant::now();
        Self {
            xplane,
            link,
            deck,
            now,
        }
    }

    /// They have found each other, and X-Plane flies.
    fn flying() -> Self {
        let mut together = Self::start();
        together.meet();
        together
    }

    /// Turns until X-Plane is heard, and gives that turn.
    fn meet(&mut self) -> Turn {
        for _ in 0..400 {
            let turn = self.frame();
            if turn.simulation != Simulation::Silent {
                return turn;
            }
        }
        panic!("it was never heard: {:?}", self.xplane)
    }

    /// Time passes, and X-Plane says nothing.
    fn wait(&mut self, passed: Duration) -> Turn {
        self.now += passed;
        let turn = self.link.turn_blocking(self.now).unwrap();
        self.deck.take(&turn);
        turn
    }

    /// X-Plane sends what it has now.
    fn say(&mut self) -> Turn {
        self.xplane.take().unwrap();
        self.xplane.send().unwrap();
        self.wait(FRAME)
    }

    fn frame(&mut self) -> Turn {
        self.xplane.fly(FRAME.as_secs_f64());
        self.say()
    }

    fn pitch(&self) -> State {
        let attitude = self.deck.readings().attitude;
        let read = attitude.first().map(|told| told.read_at(self.deck.now()));
        read.map_or(State::NoData, |attitude| attitude.pitch.state())
    }
}

#[test]
fn a_flight_is_read_as_it_is_flown() {
    let mut together = Together::start();
    assert!(together.deck.readings().attitude.is_empty());
    let first = together.meet();
    assert_eq!(first.simulation, Simulation::Flies);
    assert!(!first.is_new_flight, "there was none before");
    assert!(matches!(first.changes[..], [Change::Heading(_), ..]));
    together.xplane.roll_deg = 15.0;
    let before = together.deck.now();
    for _ in 0..50 {
        let turn = together.frame();
        assert_eq!((turn.simulation, turn.changes), (Simulation::Flies, vec![]));
    }
    let now = together.deck.now();
    let passed = now.since(before).unwrap().as_secs_f64();
    assert!((passed - 1.0).abs() < 1e-3, "{passed}");
    let readings = together.deck.readings();
    let attitude = readings.attitude[0].read_at(now);
    close(attitude.bank, 15.0);
    // The tangent of 15 degrees by g over 105 knots of true airspeed.
    let turn = attitude.turn.valid().unwrap().0;
    assert!((turn - 2.79).abs() < 0.01, "{turn}");
    close(readings.air[0].read_at(now).airspeed, 100.0);
    close(readings.variation.unwrap().read_at(now).east, -11.0);
    assert_eq!(readings.air[0].at(), now);
}

#[test]
fn a_simulator_on_another_computer_is_refused() {
    for address in ["192.0.2.1:49000", "0.0.0.0:49000", "[2001:db8::1]:49000"] {
        let refused = XPlane::open(address.parse().unwrap(), installation());
        assert!(matches!(refused, Err(LinkError::Elsewhere { .. })));
    }
}

#[test]
fn a_silence_is_first_late_then_stands_still_and_then_ages() {
    let mut together = Together::flying();
    let before = together.deck.now();
    let mut silent = Duration::ZERO;
    let mut until = |together: &mut Together, millis| {
        let until = Duration::from_millis(millis);
        let turn = together.wait(until - silent);
        silent = until;
        turn.simulation
    };
    // Each wait is counted from the turn in which the last record came.
    assert_eq!(until(&mut together, 700), Simulation::Flies);
    assert_eq!(until(&mut together, 701), Simulation::StandsStill);
    assert_eq!(until(&mut together, 4_999), Simulation::StandsStill);
    assert_eq!(
        (together.deck.now(), together.pitch()),
        (before, State::Valid)
    );
    assert_eq!(until(&mut together, 5_000), Simulation::Silent);
    assert_eq!(together.deck.now(), before);
    until(&mut together, 5_300);
    let passed = together.deck.now().since(before);
    assert_eq!(passed, Some(Duration::from_millis(300)));
    assert_eq!(together.pitch(), State::NoData);
    until(&mut together, 5_600);
    assert_eq!(together.pitch(), State::Failed(Failure::Silent));
    let turn = together.meet();
    assert!(!turn.is_new_flight, "it is the same flight");
    assert_eq!(together.pitch(), State::Valid);
}

#[test]
fn a_pause_is_as_long_as_xplane_says() {
    let mut together = Together::flying();
    together.xplane.set("sim/time/paused", 1.0);
    let before = together.deck.now();
    for second in 0..20 {
        together.now += Duration::from_millis(600);
        assert_eq!(together.say().simulation, Simulation::Paused, "{second}");
    }
    assert_eq!(
        (together.deck.now(), together.pitch()),
        (before, State::Valid)
    );
    // A knob can be turned in it.
    together
        .xplane
        .set("sim/cockpit2/autopilot/altitude_dial_ft", 700.0);
    assert_eq!(together.say().changes.len(), 1);
}

/// It draws and sends, and its clock is stuck without a word of a pause.
#[test]
fn the_same_frame_again_and_again_is_a_silence() {
    let mut together = Together::flying();
    let mut last = together.say().simulation;
    for _ in 0..30 {
        assert_eq!(last, Simulation::Flies);
        last = together.say().simulation;
    }
    for _ in 0..230 {
        last = together.say().simulation;
    }
    assert_eq!(last, Simulation::Silent);
}

/// After 18 and after 36 hours X-Plane's clock has steps of 8 and 16 ms, and records that are
/// closer share a time.
#[test]
fn a_coarse_clock_is_no_pause_and_costs_no_time() {
    for clock_s in [66_000.0, 132_000.0] {
        let mut together = Together::flying();
        together.xplane.clock_s = clock_s;
        together.frame();
        let before = together.deck.now();
        for _ in 0..3_000 {
            together.xplane.altitude_ft += 0.045;
            together.xplane.fly(0.0045);
            together.xplane.take().unwrap();
            together.xplane.send().unwrap();
            let turn = together.wait(Duration::from_micros(4_500));
            assert_eq!(turn.simulation, Simulation::Flies);
        }
        let now = together.deck.now();
        let passed = now.since(before).unwrap().as_secs_f64();
        assert!((passed - 13.5).abs() < 0.02, "{passed}");
        let air = together.deck.readings().air[0].read_at(now);
        let climb = air.vertical_speed.valid().unwrap().0;
        assert!((climb - 600.0).abs() < 25.0, "{climb}");
    }
}

#[test]
fn a_replay_is_not_read() {
    let mut together = Together::flying();
    together.xplane.set("sim/time/is_in_replay", 1.0);
    let before = together.deck.now();
    let pitch = "sim/cockpit2/gauges/indicators/pitch_AHARS_deg_pilot";
    together.xplane.set(pitch, 33.0);
    assert_eq!(together.say().simulation, Simulation::Replays);
    assert_eq!(together.deck.now(), before);
    let attitude = together.deck.readings().attitude[0].read_at(before);
    close(attitude.pitch, 2.0);
}

#[test]
fn a_record_without_a_clock_is_none() {
    let mut together = Together::flying();
    let before = together.deck.now();
    let clock = "sim/time/total_flight_time_sec";
    for _ in 0..40 {
        together.xplane.set(clock, f32::NAN);
        let turn = together.say();
        assert_eq!((turn.record, turn.is_new_flight), (None, false));
    }
    assert_eq!(together.deck.now(), before);
    assert_eq!(together.wait(FRAME).simulation, Simulation::StandsStill);
}

#[test]
fn a_clock_that_goes_back_is_another_flight_and_the_time_goes_on() {
    let mut together = Together::flying();
    let climb = |together: &Together| {
        let air = together.deck.readings().air[0].read_at(together.deck.now());
        air.vertical_speed.state()
    };
    for _ in 0..30 {
        together.frame();
    }
    assert_eq!(climb(&together), State::Valid);
    let before = together.deck.now();
    together.xplane.clock_s = 0.5;
    let turn = together.frame();
    assert_eq!(
        (turn.simulation, turn.is_new_flight),
        (Simulation::Flies, true)
    );
    assert_eq!(together.deck.now(), before);
    assert_eq!(climb(&together), State::NoData, "it begins anew");
    assert!(!together.frame().is_new_flight);
    assert_eq!(together.deck.now().since(before), Some(FRAME));
    assert_eq!(together.pitch(), State::Valid);
}

/// A station that was tuned to in the flight before is not awaited in the next.
#[test]
fn in_another_flight_the_receivers_begin_anew() {
    let mut together = Together::flying();
    let heard = |together: &Together| {
        let signal = together.deck.readings().signals[0].read_at(together.deck.now());
        signal.heard.state()
    };
    let frequency = "sim/cockpit2/radios/actuators/nav1_frequency_hz";
    together.xplane.set(frequency, 11_395.0);
    let kind = "sim/cockpit2/radios/indicators/nav1_type";
    together.xplane.set(kind, 4.0);
    for _ in 0..150 {
        together.frame();
    }
    assert_eq!(heard(&together), State::Valid);
    together.xplane.set(frequency, 11_140.0);
    together.frame();
    assert_eq!(heard(&together), State::NoData);
    together.xplane.clock_s = 0.5;
    assert!(together.frame().is_new_flight);
    assert_eq!(heard(&together), State::Valid);
}

#[test]
fn an_xplane_that_is_started_again_is_asked_again() {
    let mut together = Together::flying();
    together.xplane.start_again();
    assert!(!together.xplane.is_asked());
    let mut turns = (0..400).map(|_| together.frame());
    assert!(turns.any(|turn| turn.is_new_flight));
    assert_eq!(together.pitch(), State::Valid);
}

#[test]
fn another_run_is_known_by_its_number_whatever_its_clock_says() {
    let run = "avionics/cockpit/run";
    let mut together = Together::flying();
    assert_eq!(together.link.run(), None, "there is no plugin");
    together.xplane.set(run, 7.0);
    assert!(!together.frame().is_new_flight, "the plugin came later");
    assert_eq!(together.link.run(), NonZeroU64::new(7));
    together.xplane.set(run, 8.0);
    assert!(together.frame().is_new_flight);
    assert_eq!(together.link.run(), NonZeroU64::new(8));
}

#[test]
fn requests_that_were_lost_are_sent_again() {
    let mut together = Together::start();
    together.xplane.loses = 25;
    together.meet();
    assert_eq!(together.xplane.loses, 0);
}

#[test]
fn xplane_is_told_when_nobody_listens_any_more() {
    let together = Together::flying();
    let Together {
        mut xplane, link, ..
    } = together;
    assert!(xplane.is_asked());
    drop(link);
    xplane.take().unwrap();
    assert!(!xplane.is_asked());
}

/// Whatever a program sends it by mistake is told, and the stand-in goes on.
#[test]
fn a_stand_in_refuses_what_is_no_request() {
    let mut xplane = StandIn::start().unwrap();
    let program = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut unended = b"RREF\0".to_vec();
    unended.resize(413, b'x');
    let short = b"RREF\0\x01\0\0\0\0\0\0\0sim/time/paused\0";
    for datagram in [&b"DREF\0"[..], b"RREF\0\x01", short, &unended] {
        program.send_to(datagram, xplane.address()).unwrap();
        let refused = xplane.take().unwrap_err();
        let StandInError::NoRequest { length } = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(length, datagram.len());
        xplane.take().unwrap();
        assert!(!xplane.is_asked());
    }
}

#[test]
fn a_stand_in_has_radios_and_buses_that_work() {
    let together = Together::flying();
    let now = together.deck.now();
    let readings = together.deck.readings();
    let tuned = |index: usize| readings.radios[index].read_at(now).active;
    close(tuned(0), 118_005.0);
    close(tuned(3), 109_950.0);
    close(readings.buses[0].read_at(now).volts, 28.0);
}
