// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Joins requirement rows, the steps of the work, the tags on tests and what a test run reported.
//!
//! A tag that cannot be joined to a test is reported, never dropped. Test names are derived from
//! source text and default cargo target paths, so renamed targets, `include!` and macros that
//! rename the tests they wrap are not recognised: their tagged tests show up as not run.

pub mod anchors;
pub mod args;
pub mod case;
pub mod check;
pub mod clock;
pub mod error;
pub mod finding;
pub mod hint;
pub mod ids;
pub mod job;
pub mod junit;
pub mod pictures;
pub mod reasons;
pub mod sources;
pub mod steps;
pub mod table;
pub mod tags;
pub mod tokens;

pub use error::Error;
pub use finding::{Finding, Place};
pub use ids::RowId;
