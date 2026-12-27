// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::Dates;

#[test]
fn the_edition_ends_28_days_after_it_begins() {
    let dates = Dates::beginning([2026, 11, 26]).unwrap();
    let edition = dates.edition("Somewhere");
    assert_eq!(edition.coverage, "Somewhere");
    assert_eq!(edition.cycle, "2612");
    assert_eq!(edition.effective, "26-NOV-2026");
    assert_eq!(edition.expires, "24-DEC-2026");
    // 09:01 of that day in universal time.
    assert_eq!(edition.effective_utc_s, Some(1_795_683_660));
    let end = 1_795_683_660.0 + 28.0 * 86_400.0;
    assert!(!edition.expired(end - 1.0));
    assert!(edition.expired(end));
    let leap = Dates::beginning([2024, 2, 22]).unwrap();
    assert_eq!(leap.edition("").expires, "21-MAR-2024");
}

#[test]
fn no_edition_begins_on_any_other_day() {
    for ymd in [[2026, 11, 25], [2026, 11, 27], [2026, 0, 0]] {
        assert_eq!(Dates::beginning(ymd), None);
    }
}
