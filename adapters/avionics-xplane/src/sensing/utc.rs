// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The time that the satellite receiver gives.

use avionics_base::calendar::DAY_S;
use avionics_base::readings::{Failure, Range, Reading, Utc};

use super::reading;
use crate::datarefs;
use crate::record::Record;

/// The time of day, and never the date: X-Plane has a day and a month, and no year.
pub(super) fn utc(record: &Record) -> Utc {
    let failed = record.has_failed(datarefs::RECEIVER_FAILS);
    let since_midnight = record.value(datarefs::UTC);
    // The last hundredth of a second before midnight may be rounded to it, on the way in 32 bits.
    let of_day = since_midnight.map(|seconds| if seconds == DAY_S { 0.0 } else { seconds });
    let range = Range::new(0.0, DAY_S);
    Utc {
        time: range.map_or_else(Reading::no_data, |range| reading(failed, of_day, range)),
        date: if failed {
            Reading::failed(Failure::Told)
        } else {
            Reading::no_data()
        },
    }
}
