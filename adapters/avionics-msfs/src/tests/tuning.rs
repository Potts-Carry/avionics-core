// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a deck asks of the radios.

use std::time::Instant;

use avionics_base::readings::{Kilohertz, Unit, UnitKind};
use avionics_base::tuning::Tune;

use super::*;
use crate::simulator::{Event, NotSent};
use crate::{LATE, Msfs, Simulation, TuneError};

fn tune(kind: UnitKind, number: u8, active: Option<f64>, standby: Option<f64>) -> Tune {
    Tune {
        radio: Unit { kind, number },
        active: active.map(Kilohertz),
        standby: standby.map(Kilohertz),
    }
}

/// The two, and the instant of the last turn.
pub(super) struct Both {
    pub(super) stand_in: StandIn,
    pub(super) msfs: Msfs<Way>,
    pub(super) now: Instant,
}

impl Both {
    pub(super) fn start(fitted: Installation) -> Self {
        let stand_in = StandIn::start();
        Self {
            msfs: Msfs::open(stand_in.way(), fitted),
            stand_in,
            now: Instant::now(),
        }
    }

    pub(super) fn flying() -> Self {
        let mut both = Self::start(installation());
        assert_eq!(both.frame(), Simulation::Flies);
        both
    }

    pub(super) fn frame(&mut self) -> Simulation {
        self.stand_in.fly(0.02);
        self.stand_in.send();
        self.msfs.turn_blocking(self.now).unwrap().simulation
    }

    fn ask(&mut self, asked: &Tune) -> Result<(), TuneError> {
        self.msfs.tune(asked, self.now)
    }

    /// What the next frame tells.
    pub(super) fn record(&mut self) -> Record {
        self.stand_in.fly(0.02);
        self.stand_in.send();
        self.msfs.turn_blocking(self.now).unwrap().record.unwrap()
    }

    /// What the first radio to talk with shows in the next frame.
    fn com_1(&mut self) -> [f64; 2] {
        let record = self.record();
        let sensed = Sensors::new(installation()).sense_at(&record, AT);
        let radio = sensed.readings().radios[0].read_at(AT);
        [radio.active, radio.standby].map(|khz| khz.valid().unwrap().0)
    }
}

#[test]
fn a_radio_is_tuned_in_hertz_and_says_so_a_frame_later() {
    let mut both = Both::flying();
    let com = tune(UnitKind::Com, 1, Some(121_505.0), Some(118_010.0));
    let nav = tune(UnitKind::Nav, 2, None, Some(113_950.0));
    for asked in [com, nav] {
        assert_eq!(both.ask(&asked), Ok(()));
    }
    let event = |name, value| Event { name, value };
    let sent = [
        event("COM_RADIO_SET_HZ", 121_505_000),
        event("COM_STBY_RADIO_SET_HZ", 118_010_000),
        event("NAV2_STBY_SET_HZ", 113_950_000),
    ];
    assert_eq!(both.stand_in.events(), sent);
    assert_eq!(both.com_1(), [118_005.0, 121_500.0]);
    assert_eq!(both.com_1(), [121_505.0, 118_010.0]);
    assert_eq!(both.stand_in.events(), sent, "nothing is sent twice");
}

#[test]
fn a_radio_that_is_not_turned_says_what_it_has() {
    let mut both = Both::flying();
    both.stand_in.turn_a_deaf_ear();
    let asked = tune(UnitKind::Com, 1, Some(121_505.0), None);
    assert_eq!(both.ask(&asked), Ok(()));
    for _ in 0..5 {
        assert_eq!(both.com_1(), [118_005.0, 121_500.0]);
    }
    assert_eq!(both.stand_in.events().len(), 1);
}

#[test]
fn every_radio_has_its_own_events() {
    let mut both = Both::flying();
    for (kind, khz) in [(UnitKind::Com, 120_000.0), (UnitKind::Nav, 110_000.0)] {
        for number in [1, 2] {
            let asked = tune(kind, number, Some(khz), Some(khz));
            assert_eq!(both.ask(&asked), Ok(()));
        }
    }
    let sent = both.stand_in.events();
    let names: Vec<_> = sent.iter().map(|event| event.name).collect();
    let expected = [
        "COM_RADIO_SET_HZ",
        "COM_STBY_RADIO_SET_HZ",
        "COM2_RADIO_SET_HZ",
        "COM2_STBY_RADIO_SET_HZ",
        "NAV1_RADIO_SET_HZ",
        "NAV1_STBY_SET_HZ",
        "NAV2_RADIO_SET_HZ",
        "NAV2_STBY_SET_HZ",
    ];
    assert_eq!(names, expected);
    let fitted = Installation {
        transponder: false,
        ..installation()
    };
    assert_eq!(fitted.wanted().events, expected);
}

#[test]
fn what_no_radio_has_is_refused_whole() {
    let mut both = Both::flying();
    let good = Some(121_500.0);
    let com = |number, standby| tune(UnitKind::Com, number, good, standby);
    for (asked, why) in [
        (com(0, None), TuneError::NoRadio),
        (com(3, None), TuneError::NoRadio),
        (tune(UnitKind::Bus, 1, good, None), TuneError::NoRadio),
        (com(1, Some(140_000.0)), TuneError::NoFrequency),
        (com(1, Some(f64::NAN)), TuneError::NoFrequency),
        (com(1, Some(118_000.5)), TuneError::NoFrequency),
        (tune(UnitKind::Nav, 1, good, None), TuneError::NoFrequency),
    ] {
        assert_eq!(both.ask(&asked), Err(why), "{asked:?}");
    }
    assert_eq!(both.stand_in.events(), []);
}

#[test]
fn a_radio_that_is_not_fitted_is_not_tuned() {
    let fitted = Installation {
        coms: 1,
        navs: 0,
        transponder: false,
        ..installation()
    };
    let named = ["COM_RADIO_SET_HZ", "COM_STBY_RADIO_SET_HZ"];
    assert_eq!(fitted.wanted().events, named);
    let mut both = Both::start(fitted);
    both.frame();
    for (kind, number, khz) in [(UnitKind::Com, 2, 121_500.0), (UnitKind::Nav, 1, 110_000.0)] {
        let asked = tune(kind, number, Some(khz), None);
        assert_eq!(both.ask(&asked), Err(TuneError::NoRadio));
    }
    assert_eq!(both.stand_in.events(), []);
}

#[test]
fn nothing_is_sent_while_nothing_is_flown() {
    let asked = tune(UnitKind::Com, 1, Some(121_500.0), None);
    let refused = Err(TuneError::NoFlight);
    let mut both = Both::start(installation());
    assert_eq!(both.ask(&asked), refused, "never heard");
    both.frame();
    let late = both.now + LATE * 2;
    assert_eq!(both.msfs.tune(&asked, late), refused, "silent since");
    both.stand_in.run(false);
    assert_eq!(both.frame(), Simulation::NoFlight);
    assert_eq!(both.ask(&asked), refused, "in the menus");
    assert_eq!(both.stand_in.events(), []);
    both.stand_in.run(true);
    both.stand_in.pause(true);
    assert_eq!(both.frame(), Simulation::Paused);
    assert_eq!(both.ask(&asked), Ok(()), "a pilot tunes in a pause too");
}

#[test]
fn a_connection_that_has_just_broken_says_so() {
    let mut both = Both::flying();
    both.stand_in.end();
    let asked = tune(UnitKind::Com, 1, Some(121_500.0), None);
    assert_eq!(both.ask(&asked), Err(TuneError::NotSent(NotSent)));
    // Nothing of it comes later.
    both.stand_in.come_again();
    both.frame();
    assert_eq!(both.stand_in.events(), []);
}
