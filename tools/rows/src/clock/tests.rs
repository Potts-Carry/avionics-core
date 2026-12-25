// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn seconds(text: &str) -> Option<u64> {
    Some(rfc3339(text)?.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

#[test]
fn known_instants() {
    assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(seconds("2000-03-01T00:00:00Z"), Some(951_868_800));
    assert_eq!(seconds("2000-02-29T19:00:00-05:00"), Some(951_868_800));
    assert_eq!(seconds("2000-03-01T05:30:00.250+05:30"), Some(951_868_800));
    let fraction = rfc3339("1970-01-01T00:00:00.457Z").unwrap();
    assert_eq!(fraction, UNIX_EPOCH + Duration::from_millis(457));
}

#[test]
fn what_is_not_a_time_is_refused() {
    for bad in [
        "",
        "2000-03-01",
        "2000-13-01T00:00:00Z",
        "2000-03-01T00:00:00",
    ] {
        assert_eq!(rfc3339(bad), None, "{bad}");
    }
}
