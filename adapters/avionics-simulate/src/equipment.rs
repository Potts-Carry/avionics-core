// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Wheels, flaps and servos.

use avionics_base::readings::{Airframe, Axis, Failure, Message, Reading, Servo, UnitKind};
use avionics_base::time::Time;
use sim_avionics_bay::{ServoReport, ServoState};
use sim_core::AirframeArticulation;

use crate::ranges::within;

/// From this share of its way on a leg of the landing gear is down and locked. Basis: assumed;
/// the simulator tells no lock.
const LOCKED: f64 = 0.999;

/// What the switches on the wheels and the flaps say.
pub(crate) fn airframe(at: Time, now: &AirframeArticulation) -> Message<Airframe> {
    let body = Airframe {
        on_ground: Reading::told(now.gear_wow.contains(&true)),
        gear_down: Reading::told((0..3).all(|leg| now.gear_leg_pos(leg) >= LOCKED)),
        flaps: within(now.flap_deg, 0.0, 90.0),
        // The simulator tells the angle of the tab, and not of how much way that is.
        pitch_trim: Reading::no_data(),
    };
    Message::measured(at, UnitKind::Airframe, 1, body)
}

/// What each servo says that is fitted. One that has failed says so in all it has.
pub(crate) fn servos(at: Time, report: &ServoReport) -> impl Iterator<Item = Message<Servo>> {
    [
        (Axis::Roll, report.roll),
        (Axis::Pitch, report.pitch),
        (Axis::Yaw, report.yaw),
        (Axis::PitchTrim, report.trim),
    ]
    .into_iter()
    .filter_map(move |(axis, state)| {
        let kind = UnitKind::Servo(axis);
        Some(Message::measured(at, kind, 1, servo(state?)))
    })
}

fn servo(state: ServoState) -> Servo {
    if state.failed {
        return Servo {
            is_ready: Reading::failed(Failure::Told),
            effort: Reading::failed(Failure::Told),
        };
    }
    Servo {
        is_ready: Reading::told(state.ready),
        effort: state
            .effort
            .map_or(Reading::no_data(), |share| within(share, -1.0, 1.0)),
    }
}
