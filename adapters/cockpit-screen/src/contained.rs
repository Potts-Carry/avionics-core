// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Keeping a panic out of the simulator.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// Does `work`, or answers `None` if it panics. A panic must not go through to the simulator that
/// called a plugin: what `work` used may be half done then, and is not to be used again.
pub fn contained<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_goes_no_further() {
        assert_eq!(contained(|| 3), Some(3));
        assert_eq!(contained(|| -> u8 { panic!("a fault of ours") }), None);
    }
}
