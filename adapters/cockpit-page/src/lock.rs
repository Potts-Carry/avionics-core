// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the threads of the pages have in common.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a mutex holds. A thread that has failed with it leaves nothing half done here.
pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
