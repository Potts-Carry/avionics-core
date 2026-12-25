// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Parts of the flight instruments that the decks have in common, drawn on a
//! [`Canvas`](sim_glass::Canvas).
//!
//! A deck says where everything stands, how large it is, which colours it has and which marks its
//! scales have. What is here is only how such a part is put together: nothing here knows a deck or
//! chooses a layer, and nothing remembers what it drew before, so that the same values give the same
//! picture on every screen. Angles are in degrees, clockwise from the top of the screen.

mod compass;
mod crossed_out;
mod marks;
#[cfg(test)]
mod seen;
mod tape;

pub use compass::{Arrowhead, Card, Letters, Tick, Trend, TurnScale, letters_of, whole_degrees};
pub use crossed_out::CrossedOut;
pub use marks::Scales;
pub use tape::{Outer, Window, plate};
