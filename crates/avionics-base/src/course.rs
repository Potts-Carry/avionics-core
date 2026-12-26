// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How the aircraft lies to a course that the crew has selected, worked out of what a radio to
//! navigate by hears. A display and an autopilot take the same answer.

use crate::earth::wrap_180;
use crate::readings::{
    Deflection, Degrees, FullScales, Heard, NavSignal, Quantity, Range, Reading, State,
};

#[cfg(test)]
mod tests;

/// Where a selected course leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    /// To the station.
    To,
    /// Away from the station.
    From,
    /// The same way as the course published for flying in along the localizer.
    Inbound,
    /// Against that course: so the back course is flown in, or the front course out. The deflection
    /// is that from the selected course all the same. Whether a needle is drawn the other way round
    /// there, as one that follows the bare beam would be, is up to the deck.
    Against,
    /// Neither of the two: the selected course runs across, or the receiver itself says so.
    Neither,
}

/// What a deck lays down for a selected course.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// How far beside the course along a radial a needle stands at the end of its scale.
    pub full: Degrees,
    /// A course that lies within so much of a right angle to the radial or to the localizer leads
    /// neither way.
    pub across: Degrees,
}

/// How the aircraft lies to a selected course.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Along {
    /// The deflection by the course. Above zero the course lies to the right of the aircraft, for
    /// one that faces along the course. It is not cut off: whoever draws a needle stops it at its
    /// end.
    ///
    /// Along a radial one is [`Rule::full`], so it is a true angle. Along a localizer it is that of
    /// the [`beam`](NavSignal::beam) and no angle. Across a localizer there is no data, as neither
    /// side is the right one.
    pub deflection: Deflection,
    /// Where the course leads; nothing while that cannot be said.
    pub way: Option<Way>,
}

/// How the aircraft lies to the course `selected`, magnetic, by what `signal` says. There is no
/// data without a station, and none when `selected` is no number or `rule` has an angle that cannot
/// be.
///
/// It takes the signal as it is. That it belongs to the frequency in use is for the caller to
/// ask: [`NavSignal::is_of`].
#[must_use]
pub fn along(signal: &NavSignal, selected: Degrees, rule: Rule) -> Along {
    let is_rule = rule.full.0.is_finite() && rule.full.0 > 0.0;
    if !selected.0.is_finite() || !is_rule || !(0.0..=90.0).contains(&rule.across.0) {
        return Along::default();
    }
    match signal.heard.known() {
        Some(Heard::Vor) => along_radial(signal, selected.0, rule),
        Some(Heard::Localizer) => along_localizer(signal, selected.0, rule.across.0),
        Some(Heard::Nothing) => Along::default(),
        None => Along {
            deflection: without(signal.heard.state()),
            way: None,
        },
    }
}

fn along_radial(signal: &NavSignal, selected: f64, rule: Rule) -> Along {
    let beside = |radial: f64| wrap_180(radial - selected);
    let way = signal.radial.valid().map(|radial| {
        let angle = beside(radial.0).abs();
        if signal.is_ambiguous.known() == Some(true) || (angle - 90.0).abs() <= rule.across.0 {
            Way::Neither
        } else if angle < 90.0 {
            Way::From
        } else {
            Way::To
        }
    });
    let by = turned(signal.radial, |radial| {
        let angle = beside(radial.0);
        let right = if angle.abs() < 90.0 {
            -angle
        } else {
            wrap_180(angle + 180.0)
        };
        right / rule.full.0
    });
    Along {
        deflection: Deflection {
            by,
            is_least: false,
        },
        way,
    }
}

fn along_localizer(signal: &NavSignal, selected: f64, across: f64) -> Along {
    let Some(inbound) = signal.inbound.valid() else {
        return Along {
            deflection: without(signal.inbound.state()),
            way: None,
        };
    };
    let angle = wrap_180(selected - inbound.0).abs();
    let (way, deflection) = if (angle - 90.0).abs() <= across {
        (Way::Neither, Deflection::default())
    } else if angle < 90.0 {
        (Way::Inbound, signal.beam)
    } else {
        let by = turned(signal.beam.by, |beam| -beam.0);
        (Way::Against, Deflection { by, ..signal.beam })
    };
    Along {
        deflection,
        way: Some(way),
    }
}

/// A deflection worked out of `reading`.
fn turned<Q: Quantity>(reading: Reading<Q>, work: impl FnOnce(Q) -> f64) -> Reading<FullScales> {
    let any = Range::new(-f64::MAX, f64::MAX);
    any.map_or_else(Reading::no_data, |any| reading.map(any, work))
}

/// No deflection, because what it would be worked out of is in `state`.
fn without(state: State) -> Deflection {
    let by = match state {
        State::Failed(why) => Reading::failed(why),
        State::Valid | State::NoData | State::Test => Reading::no_data(),
    };
    Deflection {
        by,
        is_least: false,
    }
}
