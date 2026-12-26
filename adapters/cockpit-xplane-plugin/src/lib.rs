// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Shows a deck on the displays of X-Plane's own 3D cockpit.
//!
//! The plugin has no avionics in it, and none of a deck's code: the same file serves every deck. The
//! deck is a program of its own, whose pictures a [`Screen`](cockpit_screen::Screen) for each display
//! brings here. X-Plane asks a plugin to draw a display that it has itself, so no aircraft has to be
//! changed. While there is no present picture, X-Plane draws its own instrument there and has all of
//! its keys.
//!
//! Besides `glass-shared` this is the only crate in which unsafe code is allowed, and nothing may
//! depend on it. `raw` declares what is used of X-Plane's SDK, `sim` and `gl` make safe calls of it, `shared`
//! opens textures of the deck, `entry` is what X-Plane calls, and the rest has no unsafe code. A
//! panic ends in `entry` and leaves the plugin idle.
//!
//! It is built for Windows, with
//! `cargo build --release -p cockpit-xplane-plugin --features plugin`. For a deck called `A deck` it
//! goes to `Resources/plugins/A deck/win_x64/A deck.xpl` in X-Plane's folder, and beside it lies
//! `deck.txt` with the deck's [settings](cockpit_xplane::Settings).
//! `cargo test -p cockpit-xplane-plugin --features plugin` loads it into a stand-in for X-Plane.

// With `panic = "abort"` nothing could be contained: a panic would end X-Plane, and the flight.
#[cfg(all(feature = "plugin", not(panic = "unwind")))]
compile_error!("the plugin has to unwind, or a panic in it ends X-Plane");

#[cfg(all(windows, feature = "plugin"))]
mod aim;
#[cfg(all(windows, feature = "plugin"))]
mod display;
#[cfg(all(windows, feature = "plugin"))]
mod entry;
#[cfg(all(windows, feature = "plugin"))]
mod given_way;
#[cfg(all(windows, feature = "plugin"))]
mod gl;
#[cfg(all(windows, feature = "plugin"))]
mod instants;
#[cfg(all(windows, feature = "plugin"))]
mod plugin;
#[cfg(all(windows, feature = "plugin"))]
mod raw;
#[cfg(all(windows, feature = "plugin"))]
mod servos;
#[cfg(all(windows, feature = "plugin"))]
mod shared;
#[cfg(all(windows, feature = "plugin"))]
mod sim;
#[cfg(all(windows, feature = "plugin"))]
mod yoke;
