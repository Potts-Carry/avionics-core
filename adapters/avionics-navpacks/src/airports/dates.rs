// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How long the airports of a pack are good.

use alloc::format;
use alloc::string::String;

use avionics_base::navdata::{Edition, Holds};
use flightbag_core::airport::AirportRecord;
use flightbag_core::{AiracCycle, AuthoritySource};

const COVERAGE: &str = "Airports";
const DAY_S: i64 = 86_400;
const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// The dates of the oldest American airport in a pack. Those elsewhere have none that ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Dates {
    cycle: String,
    effective: String,
    expires: String,
    span_utc_s: (i64, i64),
}

/// Days from 1970 to the day `[year, month, day]` of the civil calendar.
fn days(ymd: [u16; 3]) -> i64 {
    let [year, month, day] = ymd.map(i64::from);
    // A year that begins in March has its leap day at the end.
    let year = if month <= 2 { year - 1 } else { year };
    let month = (month + 9) % 12;
    let of_year = (153 * month + 2) / 5 + day - 1;
    365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + of_year
        - 719_468
}

/// The civil calendar's day `days` after 1970: the reverse of [`days`].
fn civil(days: i64) -> [i64; 3] {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let (month, later) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    [era * 400 + year + later, month, day]
}

/// `26-NOV-2026`.
fn written(utc_s: i64) -> String {
    let [year, month, day] = civil(utc_s.div_euclid(DAY_S));
    let month = usize::try_from(month - 1)
        .ok()
        .and_then(|at| MONTHS.get(at));
    format!("{day:02}-{}-{year}", month.unwrap_or(&"???"))
}

impl Dates {
    /// Those of `records`. None where nobody can tell: without American airports, or if one
    /// has a day on which no edition begins.
    pub(super) fn of(records: &[AirportRecord]) -> Option<Self> {
        let american = records
            .iter()
            .filter(|record| record.authority == AuthoritySource::FaaNasr);
        let first = days(american.map(|record| record.effective_ymd).min()?);
        // An edition begins in the morning, so the one of a day is in force at its end.
        let cycle = AiracCycle::active_at_unix_seconds((first + 1) * DAY_S - 1);
        let span_utc_s = cycle.effective_unix_seconds();
        if span_utc_s.0.div_euclid(DAY_S) != first {
            return None;
        }
        let [year, _, _] = civil(first);
        let of_year = first - days([u16::try_from(year).ok()?, 1, 1]);
        Some(Self {
            cycle: format!("{:02}{:02}", year.rem_euclid(100), of_year / 28 + 1),
            effective: written(span_utc_s.0),
            expires: written(span_utc_s.1),
            span_utc_s,
        })
    }

    pub(super) fn edition(&self) -> Edition<'_> {
        Edition {
            holds: Holds::Navigation,
            coverage: COVERAGE,
            // bounded: a field with this name, not the iterator.
            cycle: &self.cycle,
            effective: &self.effective,
            effective_utc_s: Some(self.span_utc_s.0),
            expires: &self.expires,
            expires_utc_s: Some(self.span_utc_s.1),
        }
    }
}

/// The edition of a pack of which nobody can tell how long it is good.
pub(super) fn undated() -> Edition<'static> {
    Edition {
        coverage: COVERAGE,
        ..Edition::default()
    }
}
