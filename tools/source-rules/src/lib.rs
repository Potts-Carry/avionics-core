// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Rules about files that neither rustc nor Clippy can express: that they are text of a known kind,
//! names and sizes, the licence line, words of other makers, the lints of each crate, code that
//! hides from these rules, and loops without a limit in pure logic.
//!
//! It reads text, not types. A function that calls itself by way of a trait, a second function,
//! another value of its type or its bare name as a value is not seen as recursion.

pub mod args;
pub mod bounded;
pub mod code;
pub mod error;
pub mod finding;
pub mod hidden;
pub mod job;
pub mod manifest;
pub mod recursion;
pub mod sizes;
pub mod text;
pub mod unsafety;

pub use error::Error;
pub use finding::Finding;
