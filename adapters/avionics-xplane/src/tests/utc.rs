// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The time that the satellite receiver gives.

use avionics_base::readings::{Failure, State, Unit, UnitKind, Utc};
use avionics_base::step::{Events, Pacer};
use avionics_base::time::Time;

use super::{Datarefs, close, installation};
use crate::Sensors;

const AT: Time = Time::from_micros(5_000_000);
const UTC: &str = "sim/time/zulu_time_sec";
const CLOCK: &str = "sim/time/total_flight_time_sec";

fn told(datarefs: &Datarefs) -> Utc {
    let sensed = Sensors::new(installation()).sense_at(&datarefs.record(), AT);
    let [utc] = sensed.readings().utc else {
        panic!("one receiver has one clock");
    };
    let unit = Unit {
        kind: UnitKind::SatelliteReceiver,
        number: 1,
    };
    assert_eq!((utc.from().unit(), utc.at()), (unit, AT));
    utc.read_at(AT)
}

#[test]
fn the_receiver_tells_the_time_of_day_and_no_date() {
    let utc = told(&Datarefs::flying());
    close(utc.time, 54_321.5);
    // X-Plane has no year.
    assert_eq!(utc.date.state(), State::NoData);
    assert_eq!(utc.unix_s(), None);
}

#[test]
fn a_day_goes_over_into_the_next() {
    let mut datarefs = Datarefs::flying();
    // The third is the nearest to 86399.999 that goes into 32 bits.
    for (says, is) in [
        (86_399.0, 86_399.0),
        (0.0, 0.0),
        (86_400.0, 0.0),
        (0.5, 0.5),
    ] {
        datarefs.set(UTC, says);
        close(told(&datarefs).time, is);
    }
    for (nonsense, why) in [
        (-1.0, Failure::OutOfRange),
        (86_401.0, Failure::OutOfRange),
        (f32::NAN, Failure::NotFinite),
    ] {
        datarefs.set(UTC, nonsense);
        assert_eq!(told(&datarefs).time.state(), State::Failed(why));
    }
}

#[test]
fn a_receiver_that_has_failed_has_neither() {
    let mut datarefs = Datarefs::flying();
    datarefs.set("sim/operation/failures/rel_gps", 6.0);
    let utc = told(&datarefs);
    let failed = State::Failed(Failure::Told);
    assert_eq!([utc.time.state(), utc.date.state()], [failed; 2]);
}

/// Another flight may begin at any time of the day, also at an earlier one.
#[test]
fn another_flight_has_its_own_time() {
    let mut datarefs = Datarefs::flying();
    let mut sensors = Sensors::new(installation());
    let (mut pacer, mut events) = (Pacer::new(0), Events::new());
    for (clock, says) in [(81.25, 54_321.5), (2.0, 21_600.0)] {
        datarefs.set(CLOCK, clock);
        datarefs.set(UTC, says);
        let record = datarefs.record();
        let set = pacer.set_clock(record.clock().unwrap(), &mut events);
        let sensed = sensors.sense(&record, &pacer).unwrap();
        let utc = sensed.readings().utc[0];
        assert_eq!(utc.at(), set.at);
        close(utc.read_at(utc.at()).time, f64::from(says));
    }
}
