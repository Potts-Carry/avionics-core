// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! From X-Plane's datarefs to what the units of the aircraft say.
//!
//! X-Plane tells some values as an instrument shows them, with the faults of what they are
//! measured by, and some as they are in its world. The first are taken where there are any:
//!
//! | Value | Stands for | As shown |
//! |---|---|---|
//! | pitch, bank, heading | attitude unit 1 | yes |
//! | rate of turn | its gyroscopes, by [`Lie::turn`] | no |
//! | side force | its accelerometer | no |
//! | airspeed | air data unit 1, a blocked or iced pitot probe in it | yes |
//! | pressure altitude | air data unit 1, by the standby altimeter | yes |
//! | vertical speed | air data unit 1, by [`Climb`] on that altitude, as a unit works it out | yes |
//! | track, speed over the ground | satellite receiver 1 | no |
//! | place, height and vertical speed over the sea | satellite receiver 1 | no |
//! | magnetic variation | the model of the field, no unit | no |
//! | frequencies | the radio itself | yes |
//! | volts and load | the bus | yes |
//! | on the ground | the switches on the wheels | yes |
//! | pitch trim | its own sensor | yes |
//! | engines, tanks, batteries | engine interface 1 | yes |
//!
//! X-Plane's failure of a unit makes its values fail here. The attitude unit fails with either
//! of two: the one that X-Plane's list calls the AHRS, and that of the pilot's horizon with a
//! needle. Both make the pitch and the bank for glass displays stand still, which looks sound.
//! The heading fails with both as well. Whether it stands still too was not measured; it is
//! taken to, since it comes from the same unit.
//!
//! X-Plane tells no place that its receiver has found, only where the aircraft is. It is assumed
//! that the receiver measures that without error. How sure the receiver is of it, and whether it
//! has checked its satellites, X-Plane does not tell, and so neither does the receiver here.
//! X-Plane sends latitude and longitude with 32 bits: the place moves in steps of about a metre,
//! and of up to two near 180 degrees of longitude.
//!
//! The engine interface is never told as failed as a whole, since that one failure of X-Plane is
//! not read (`datarefs::powerplant` says why). Its values go on then as X-Plane gives them.
//!
//! In which unit X-Plane tells the temperatures of the engines stands in the module `temperature`
//! alone, with what of it was measured in a flight. The sign of the current of a battery was
//! measured there too: it is below zero while the battery is drawn from.
//!
//! Two gaps are known. The pilot's altimeter follows a new setting with a lag, so its pressure altitude
//! would jump with every setting; the standby altimeter does not, but a static port that is
//! blocked on the pilot's side alone is not seen by it. And a unit without power is not
//! silent: X-Plane goes on telling its last attitude, which looks sound. Which unit hangs on
//! which bus is known to the deck, which has the volts here. X-Plane has a switch for its own
//! receiver, `gps_power`, which is not read: an aircraft that has no such receiver may well have
//! it off, and a deck with a receiver of its own would then lose its place. That was not measured.

mod powerplant;

use avionics_base::earth::{wrap_180, wrap_360};
use avionics_base::laws::{Climb, Lie, static_pressure};
use avionics_base::readings::{
    AirData, Airframe, Attitude, Bus, Failure, Feet, Heading, Kilohertz, Message, Part, Position,
    Quantity, Radio, Range, Reading, Readings, State, Track, Unit, UnitKind, Variation,
};
use avionics_base::step::Pacer;
use avionics_base::time::Time;

use crate::datarefs::{self, BUSES, RADIOS};
use crate::installation::Installation;
use crate::moments::{Moments, Went};
use crate::record::Record;

const KT_PER_M_S: f64 = 3_600.0 / 1_852.0;
const FT_PER_M: f64 = 1.0 / 0.304_8;
const RECEIVER: Unit = Unit {
    kind: UnitKind::SatelliteReceiver,
    number: 1,
};

/// What the units said last. Messages keep the instant they are of, so what is handed over
/// again only gets older.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sensed {
    attitude: Option<Message<Attitude>>,
    heading: Option<Message<Heading>>,
    air: Option<Message<AirData>>,
    track: Option<Message<Track>>,
    position: Option<Message<Position>>,
    variation: Option<Message<Variation>>,
    airframe: Option<Message<Airframe>>,
    radios: Vec<Message<Radio>>,
    buses: Vec<Message<Bus>>,
    powerplant: powerplant::Heard,
}

impl Sensed {
    /// The same for the avionics.
    #[must_use]
    pub fn readings(&self) -> Readings<'_> {
        Readings {
            attitude: self.attitude.as_slice(),
            heading: self.heading.as_slice(),
            air: self.air.as_slice(),
            variation: self.variation,
            track: self.track.as_slice(),
            position: self.position.as_slice(),
            airframe: self.airframe,
            radios: &self.radios,
            buses: &self.buses,
            engines: &self.powerplant.engines,
            cylinders: &self.powerplant.cylinders,
            tanks: &self.powerplant.tanks,
            batteries: &self.powerplant.batteries,
            ..Readings::NONE
        }
    }
}

/// The units of the aircraft, with what they remember between two records.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensors {
    installation: Installation,
    climb: Climb,
    moments: Moments,
}

impl Sensors {
    /// The units of `installation`, which have measured nothing yet.
    #[must_use]
    pub fn new(installation: Installation) -> Self {
        Self {
            installation,
            climb: Climb::default(),
            moments: Moments::default(),
        }
    }

    /// What the units say in `record`, at the instant that its clock has for `pacer`, which
    /// [went on](crate::Turn::go_on) to it. In another flight they begin anew. None when the
    /// record tells no time, or one before the start.
    pub fn sense(&mut self, record: &Record, pacer: &Pacer) -> Option<Sensed> {
        let clock = record.clock()?;
        let at = pacer.time_of(clock)?;
        if self.moments.hear(record, clock) == Went::Anew {
            self.climb = Climb::default();
        }
        Some(self.sense_at(record, at))
    }

    /// What the units say of the moment `at` that `record` tells of.
    pub(crate) fn sense_at(&mut self, record: &Record, at: Time) -> Sensed {
        let attitude = self.attitude(record);
        let heading = self.heading(record);
        let air = self.air(record, at);
        let track = self.track(record);
        let position = self.position(record);
        let on_ground = record.number(datarefs::ON_GROUND).map(|on| on != 0.0);
        let trim = record.value(datarefs::PITCH_TRIM);
        let airframe = Airframe {
            on_ground: on_ground.map_or_else(Reading::no_data, Reading::told),
            pitch_trim: Range::new(-1.0, 1.0)
                .map_or_else(Reading::no_data, |range| reading(false, trim, range)),
            ..Airframe::default()
        };
        let one = |kind| (at, kind, 1);
        let Installation {
            powerplant, ranges, ..
        } = &self.installation;
        Sensed {
            attitude: Some(message(one(UnitKind::Attitude), attitude)),
            heading: Some(message(one(UnitKind::Attitude), heading)),
            air: Some(message(one(UnitKind::AirData), air)),
            track: Some(message(one(RECEIVER.kind), track)),
            position: Some(message(one(RECEIVER.kind), position)),
            variation: Some(self.variation(record, at)),
            airframe: Some(message(one(UnitKind::Airframe), airframe)),
            radios: self.radios(record, at),
            buses: self.buses(record, at),
            powerplant: powerplant::hear(record, at, powerplant, ranges),
        }
    }

    fn attitude(&self, record: &Record) -> Attitude {
        let ranges = &self.installation.ranges;
        let failed = attitude_has_failed(record);
        let value = |path| record.value(path);
        Attitude {
            pitch: reading(failed, value(datarefs::PITCH), ranges.pitch),
            bank: reading(failed, value(datarefs::ROLL), ranges.bank),
            side_force: reading(failed, value(datarefs::SIDE_G), ranges.side_force),
            // It is not asked of X-Plane yet.
            load_factor: Reading::no_data(),
            turn: reading(failed, turn(record), ranges.turn),
        }
    }

    fn heading(&self, record: &Record) -> Heading {
        let magnetometer = record.has_failed(datarefs::MAGNETOMETER_FAILS);
        let failed = magnetometer || attitude_has_failed(record);
        let degrees = record.value(datarefs::HEADING).map(wrap_360);
        Heading {
            magnetic: reading(failed, degrees, self.installation.ranges.bearing),
            magnetometer: if magnetometer {
                State::Failed(Failure::Told)
            } else {
                State::Valid
            },
        }
    }

    fn air(&mut self, record: &Record, at: Time) -> AirData {
        let ranges = &self.installation.ranges;
        let unit = record.has_failed(datarefs::AIR_DATA_FAILS);
        let failed = |path| unit || record.has_failed(path);
        // Wind from behind is no airspeed and no fault, as in the law of airspeed indicators.
        let airspeed = record.value(datarefs::AIRSPEED);
        let airspeed = airspeed.map(|knots| if knots < 0.0 { 0.0 } else { knots });
        let altitude_ft = pressure_altitude_ft(record);
        let static_pa = altitude_ft.and_then(|feet| static_pressure(Feet(feet)));
        self.climb.measure(at, static_pa.filter(|_| !unit), None);
        let climb = match altitude_ft {
            Some(feet) if !feet.is_finite() => Some(feet),
            _ => self.climb.vertical_speed().map(Quantity::value),
        };
        AirData {
            airspeed: reading(failed(datarefs::AIRSPEED_FAILS), airspeed, ranges.airspeed),
            pressure_altitude: reading(
                failed(datarefs::ALTITUDE_FAILS),
                altitude_ft,
                ranges.pressure_altitude,
            ),
            vertical_speed: reading(failed(datarefs::CLIMB_FAILS), climb, ranges.vertical_speed),
            ..AirData::default()
        }
    }

    fn track(&self, record: &Record) -> Track {
        let ranges = &self.installation.ranges;
        let failed = record.has_failed(datarefs::RECEIVER_FAILS);
        let speed = record.value(datarefs::GROUND_SPEED);
        let speed = speed.map(|metres| metres * KT_PER_M_S);
        let least = self.installation.least_speed_for_track.0;
        let moves = speed.is_some_and(|knots| knots >= least);
        let track = record.value(datarefs::TRACK).map(wrap_360);
        Track {
            true_track: reading(failed, track.filter(|_| moves), ranges.bearing),
            ground_speed: reading(failed, speed, ranges.ground_speed),
        }
    }

    fn position(&self, record: &Record) -> Position {
        let ranges = &self.installation.ranges;
        let failed = record.has_failed(datarefs::RECEIVER_FAILS);
        let height = record.value(datarefs::HEIGHT);
        let climb = record.value(datarefs::CLIMB);
        Position {
            latitude: reading(failed, record.value(datarefs::LATITUDE), ranges.latitude),
            longitude: reading(failed, record.value(datarefs::LONGITUDE), ranges.longitude),
            height_above_sea: reading(
                failed,
                height.map(|metres| metres * FT_PER_M),
                ranges.height_above_sea,
            ),
            vertical_speed: reading(
                failed,
                climb.map(|metres| metres * FT_PER_M * 60.0),
                ranges.vertical_speed,
            ),
            ..Position::default()
        }
    }

    /// The model of the field knows it where the receiver knows the place.
    fn variation(&self, record: &Record, at: Time) -> Message<Variation> {
        let failed = record.has_failed(datarefs::RECEIVER_FAILS);
        let east = record
            .value(datarefs::TRUE_HEADING)
            .zip(record.value(datarefs::MAGNETIC_HEADING))
            .map(|(truly, magnetic)| wrap_180(truly - magnetic));
        let east = reading(failed, east, self.installation.ranges.variation);
        Message::worked_out(Part::FieldModel, RECEIVER, at, [], Variation { east })
    }

    fn radios(&self, record: &Record, at: Time) -> Vec<Message<Radio>> {
        use datarefs::Radio::{Com, Nav};
        let Installation { coms, navs, .. } = self.installation;
        let ranges = &self.installation.ranges;
        let tell = |radio, kind, range| {
            move |(index, number)| {
                message((at, kind, number), radio_of(record, radio, index, range))
            }
        };
        let coms = numbered(coms, RADIOS).map(tell(Com, UnitKind::Com, ranges.com));
        let navs = numbered(navs, RADIOS).map(tell(Nav, UnitKind::Nav, ranges.nav));
        coms.chain(navs).collect()
    }

    fn buses(&self, record: &Record, at: Time) -> Vec<Message<Bus>> {
        let ranges = &self.installation.ranges;
        let tell = |(index, number)| {
            let value = |part: datarefs::Bus| record.value(&part.of(index));
            let bus = Bus {
                volts: reading(false, value(datarefs::Bus::Volts), ranges.volts),
                load: reading(false, value(datarefs::Bus::Load), ranges.load),
            };
            message((at, UnitKind::Bus, number), bus)
        };
        numbered(self.installation.buses, BUSES).map(tell).collect()
    }
}

/// The places and the numbers of `fitted` units of a kind, of which X-Plane has `most`.
fn numbered(fitted: usize, most: usize) -> impl Iterator<Item = (usize, u8)> {
    (0..fitted.min(most)).zip(1..)
}

fn message<T>((at, kind, number): (Time, UnitKind, u8), body: T) -> Message<T> {
    Message::measured(at, kind, number, body)
}

fn attitude_has_failed(record: &Record) -> bool {
    let mut failures = datarefs::ATTITUDE_FAILS.iter();
    failures.any(|path| record.has_failed(path))
}

/// A unit that has failed says so; one that has no value has no data.
fn reading<Q: Quantity>(failed: bool, value: Option<f64>, range: Range<Q>) -> Reading<Q> {
    if failed {
        return Reading::failed(Failure::Told);
    }
    value.map_or_else(Reading::no_data, |value| Reading::measured(value, range))
}

/// Radio `index` of a kind. One that is switched off has no data and has not failed, and there
/// is no frequency of zero.
fn radio_of(
    record: &Record,
    radio: datarefs::Radio,
    index: usize,
    range: Range<Kilohertz>,
) -> Radio {
    use datarefs::Part::{Active, BoxFails, Fails, Power, Standby};
    let path = |part| radio.of(part, index);
    let failed = record.has_failed(&path(Fails)) || record.has_failed(&path(BoxFails));
    let is_off = record.number(&path(Power)) == Some(0.0);
    let tuned = |part| {
        let value = record.value(&path(part));
        let value = value.filter(|value| *value != 0.0 && !is_off);
        reading(failed, value.map(|value| value * radio.khz()), range)
    };
    Radio {
        active: tuned(Active),
        standby: tuned(Standby),
    }
}

/// The gyroscopes are fixed to the aircraft: in a bank part of the turn is felt as pitching.
fn turn(record: &Record) -> Option<f64> {
    let value = |path| record.value(path).map(f64::to_radians);
    let (pitch, bank) = (value(datarefs::PITCH)?, value(datarefs::ROLL)?);
    let rates = [
        0.0,
        value(datarefs::PITCH_RATE)?,
        value(datarefs::YAW_RATE)?,
    ];
    if ![pitch, bank]
        .iter()
        .chain(&rates)
        .all(|angle| angle.is_finite())
    {
        return Some(f64::NAN);
    }
    let ((pitch, level), (bank, upright)) = ((pitch / 2.0).sin_cos(), (bank / 2.0).sin_cos());
    // The rotation to an aircraft that heads north.
    let lie = Lie::of([
        level * upright,
        level * bank,
        pitch * upright,
        -pitch * bank,
    ])?;
    lie.turn(rates).map(Quantity::value)
}

/// The standby altimeter shows more than the pressure altitude by as much as its setting is
/// high in the standard atmosphere. That is taken off again by X-Plane's own law, which was
/// measured. None when it has no setting.
fn pressure_altitude_ft(record: &Record) -> Option<f64> {
    let share = record.value(datarefs::ALTITUDE_SETTING)? / 29.921_26;
    if share <= 0.0 {
        return None;
    }
    let shift = 145_366.45 * (1.0 - share.powf(0.190_284));
    Some(record.value(datarefs::ALTITUDE)? + shift)
}
