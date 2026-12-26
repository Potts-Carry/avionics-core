// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is written to the simulator: the frequencies of its radios, and nothing else.

use avionics_base::readings::{Kilohertz, Range, Reading, UnitKind};
use avionics_base::tuning::Tune;

use crate::error::TuneError;
use crate::installation::Installation;
use crate::names::RADIOS;
use crate::simulator::Event;

/// The events that tune a radio, of the frequency in use and of the one waiting. Their value is in
/// hertz.
type Pair = [&'static str; 2];
const COM: [Pair; RADIOS] = [
    ["COM_RADIO_SET_HZ", "COM_STBY_RADIO_SET_HZ"],
    ["COM2_RADIO_SET_HZ", "COM2_STBY_RADIO_SET_HZ"],
];
const NAV: [Pair; RADIOS] = [
    ["NAV1_RADIO_SET_HZ", "NAV1_STBY_SET_HZ"],
    ["NAV2_RADIO_SET_HZ", "NAV2_STBY_SET_HZ"],
];

/// The names of the events that tune the radios that are `fitted`.
pub(crate) fn names(fitted: &Installation) -> Vec<&'static str> {
    let coms = COM.iter().take(fitted.coms);
    let all = coms.chain(NAV.iter().take(fitted.navs));
    all.flatten().copied().collect()
}

/// The events that tune a radio of `fitted` as `tune` asks. All of them are there or none.
pub(crate) fn events(tune: &Tune, fitted: &Installation) -> Result<Vec<Event>, TuneError> {
    let ranges = &fitted.ranges;
    let (radios, count, range) = match tune.radio.kind {
        UnitKind::Com => (COM, fitted.coms, ranges.com),
        UnitKind::Nav => (NAV, fitted.navs, ranges.nav),
        _ => return Err(TuneError::NoRadio),
    };
    let index = usize::from(tune.radio.number).checked_sub(1);
    let mut fitted = radios.iter().take(count);
    let radio = index.and_then(|index| fitted.nth(index));
    let [active, standby] = *radio.ok_or(TuneError::NoRadio)?;
    let asked = [(active, tune.active), (standby, tune.standby)];
    let asked = asked
        .into_iter()
        .filter_map(|(name, khz)| Some((name, khz?)));
    asked
        .map(|(name, khz)| {
            let value = hertz(khz, range).ok_or(TuneError::NoFrequency)?;
            Ok(Event { name, value })
        })
        .collect()
}

/// A frequency as the simulator takes it. None when the radio does not have it.
fn hertz(khz: Kilohertz, range: Range<Kilohertz>) -> Option<u32> {
    let khz = Reading::measured(khz.0, range).valid()?.0;
    let hertz = khz * 1_000.0;
    let is_whole = khz.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&hertz);
    is_whole.then_some(hertz as u32)
}
