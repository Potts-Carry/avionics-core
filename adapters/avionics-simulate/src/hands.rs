// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The keys and knobs of a deck in the cockpit of the simulator, and the hands on them.
//!
//! The simulator tells where each one stands at every step, and nothing of what was done. It keeps two
//! short presses apart, so that no more than one press or one release is between two steps.

use cockpit_link::{Hand, Movement, Part, Place, Way};
use sim_avionics_bay::{PanelControl, PanelUse, Signal, StepsTurned, Untold, Wanted};

/// A key or a knob of a deck, and where in the cockpit it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fitted {
    place: Place,
    part: Part,
    control: PanelControl,
}

impl Fitted {
    /// The `part` of the unit at `place`. The aircraft calls that unit `unit`, and a person calls the part
    /// `label`. The name of the part on its unit is that of [`Part`].
    #[must_use]
    pub fn new(place: Place, unit: &str, part: Part, label: &str) -> Self {
        let name = part.to_string();
        let control = match part.way {
            Way::Turn => PanelControl::knob(unit, &name, label),
            Way::Press | Way::Tilt(_) => PanelControl::key(unit, &name, label),
        };
        Self {
            place,
            part,
            control,
        }
    }

    /// The same one, which the keyboard of the simulator finds as `used_as`. A deck gives a use to one of
    /// its controls only, but for the softkeys, which each display has.
    #[must_use]
    pub fn used_as(mut self, used_as: PanelUse) -> Self {
        self.control = self.control.used_as(used_as);
        self
    }

    /// What the deck names to the simulator before it is switched on.
    #[must_use]
    pub const fn control(&self) -> &PanelControl {
        &self.control
    }
}

/// How a control stood at the last step.
#[derive(Debug, Clone, PartialEq)]
enum Stood {
    Key { is_in: bool },
    Knob(StepsTurned),
}

/// Tells the hands on the controls of a deck from how these stand. It is a part of the deck's state and is
/// copied with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Hands {
    controls: Vec<(Place, Part, Stood)>,
    wanted: Wanted,
}

impl Hands {
    /// For the controls `fitted`, whose signals are among those `told` when the deck is switched on. Then
    /// all of them are at rest.
    #[must_use]
    pub fn new(fitted: &[Fitted], told: &[Signal]) -> Self {
        let stood = |part: Part| match part.way {
            Way::Turn => {
                let mut turned = StepsTurned::default();
                // The count begins here, so that what is turned before the first step is not lost.
                turned.since_last(Some(0.0));
                Stood::Knob(turned)
            }
            Way::Press | Way::Tilt(_) => Stood::Key { is_in: false },
        };
        let controls = fitted.iter().map(|it| (it.place, it.part, stood(it.part)));
        let signals = fitted.iter().map(|it| it.control.signal()).collect();
        Self {
            controls: controls.collect(),
            wanted: Wanted::among(told, signals),
        }
    }

    /// What was done since the last step, when the signals have `values` at this one: in the order of the
    /// controls, since nobody knows which hand came first.
    pub fn since_last(&mut self, values: &[Option<f64>]) -> Vec<Hand> {
        let wanted = &self.wanted;
        let controls = self.controls.iter_mut().enumerate();
        let moved = controls.filter_map(|(nth, (place, part, stood))| {
            let movement = stood.moved(part.way, wanted.read(values, nth))?;
            Some(Hand {
                place: *place,
                control: part.control,
                movement,
            })
        });
        moved.collect()
    }

    /// The controls that the simulator does not have, for the log of the deck. No hand comes from them.
    #[must_use]
    pub fn untold(&self) -> &[Untold] {
        self.wanted.untold()
    }
}

impl Stood {
    /// How it was moved when it is `told` to stand so now. Of a key that is not told of nothing is known,
    /// and it counts as standing where it did.
    fn moved(&mut self, way: Way, told: Option<f64>) -> Option<Movement> {
        match self {
            Self::Knob(turned) => match turned.since_last(told) {
                0 => None,
                clicks => Some(Movement::Turn(near(clicks))),
            },
            Self::Key { is_in } => {
                // The states are `out` and `in`, in this order.
                let now = told? > 0.5;
                if std::mem::replace(is_in, now) == now {
                    return None;
                }
                Some(match way {
                    _ if !now => Movement::Release,
                    Way::Tilt(side) => Movement::Tilt(side),
                    Way::Press | Way::Turn => Movement::Press,
                })
            }
        }
    }
}

/// So many clicks, or as many as there can be in one movement.
fn near(clicks: i32) -> i16 {
    i16::try_from(clicks).unwrap_or(if clicks > 0 { i16::MAX } else { i16::MIN })
}
