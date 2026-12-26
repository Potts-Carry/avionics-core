// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the crew turns in the cockpit of X-Plane. These are no readings: they do not age, and
//! the deck takes them as if its own knob had been turned.

use avionics_base::earth::wrap_360;
use avionics_base::readings::{AltimeterSetting, Bearing, Feet};

use crate::datarefs::{ALTITUDE_DIAL, COURSES, HEADING_DIAL, PILOTS_SETTING, RADIOS};
use crate::record::Record;

/// Something was turned in X-Plane, to this.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// The setting of the pilot's altimeter. X-Plane has no setting "standard", only 29.92.
    Altimeter(AltimeterSetting),
    /// The selected magnetic heading, whole degrees.
    Heading(Bearing),
    /// The selected altitude, whole feet.
    Altitude(Feet),
    /// The selected magnetic course of a radio to navigate by.
    Course {
        /// The radio, from one.
        nav: u8,
        /// The course, whole degrees.
        course: Bearing,
    },
}

/// Where the knobs were at the last record.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Dials {
    altimeter: Option<AltimeterSetting>,
    heading: Option<Bearing>,
    altitude: Option<Feet>,
    courses: [Option<Bearing>; RADIOS],
}

impl Dials {
    /// What differs in `record` from the one before. After the start that is everything, so
    /// that the deck begins as the cockpit is set.
    pub(crate) fn turned(&mut self, record: &Record) -> Vec<Change> {
        let bearing = |path| {
            let degrees = record.number(path)?;
            Some(Bearing(wrap_360(degrees.round())))
        };
        let altitude = record.number(ALTITUDE_DIAL).map(|feet| Feet(feet.round()));
        let mut changes = Vec::new();
        changes.extend(changed(&mut self.altimeter, setting(record)).map(Change::Altimeter));
        changes.extend(changed(&mut self.heading, bearing(HEADING_DIAL)).map(Change::Heading));
        changes.extend(changed(&mut self.altitude, altitude).map(Change::Altitude));
        for ((before, path), nav) in self.courses.iter_mut().zip(COURSES).zip(1..) {
            let course = changed(before, bearing(path));
            changes.extend(course.map(|course| Change::Course { nav, course }));
        }
        changes
    }
}

/// What is `now`, if it is something else than `before`, which it takes the place of. What is
/// no number is no turn of a knob.
fn changed<T: Copy + PartialEq>(before: &mut Option<T>, now: Option<T>) -> Option<T> {
    let now = now.filter(|now| *before != Some(*now))?;
    *before = Some(now);
    Some(now)
}

/// The setting in the steps of an altimeter's knob; none where X-Plane has none.
fn setting(record: &Record) -> Option<AltimeterSetting> {
    let hundredths = (record.number(PILOTS_SETTING)? * 100.0).round();
    let turned = (1.0..=f64::from(u16::MAX)).contains(&hundredths);
    turned.then_some(AltimeterSetting::InchesOfMercury {
        hundredths: hundredths as u16,
    })
}
