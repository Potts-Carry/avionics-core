// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How the avionics go on: a step at a time, by an instant that comes from outside.
//!
//! Each part has one [`Clock`] and ticks it every [`STEP`](crate::time::STEP), before it changes
//! anything. Slower work inside a part is given the part's [`Tick`] and a [`Timer`], never a
//! clock of its own. Where the instants lie farther apart than a step nobody has seen what was
//! between them. After such a gap a timer goes on by the true difference, while [`Held`] and
//! [`Rate`] begin anew and [`Sum`] goes on for a short time only. What a law of control has
//! added up keeps its value and needs nothing here.

mod clock;
mod event;
mod held;
mod pacer;
mod rate;
mod sum;
#[cfg(test)]
mod tests;

pub use clock::{Clock, StepError, Tick};
pub use event::{Event, EventNumber, Events, Gate, HandedOver, Happening, Of, OtherNumber};
pub use held::{Held, Timer};
pub use pacer::{MOST_STEPS, Pacer, Steps};
pub use rate::Rate;
pub use sum::Sum;

/// What made-up noise begins with. The core draws no random number: whoever makes a part that
/// needs one gives it, and a recording holds it. So there is no default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seed(pub u64);
