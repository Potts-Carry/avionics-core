// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is asked for, and what is a record.

use std::num::NonZeroU64;

use super::{Datarefs, installation};
use crate::datarefs::all;
use crate::record::{requests, silences};
use crate::{Record, RecordError};

#[test]
fn all_is_asked_for_once_and_fits_one_datagram() {
    let paths = all(&installation());
    // X-Plane 12.4.4 sends up to 183 in one, and the rest in another.
    assert!(paths.len() <= 183, "{}", paths.len());
    let mut once = paths.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), paths.len());
    let [asked, ended] = [requests, silences].map(|all| all(&installation()).concat());
    assert_eq!(asked.len(), paths.len() * 413);
    assert_eq!(asked[5..9], 150_u32.to_le_bytes());
    assert_eq!(ended[5..9], 0_u32.to_le_bytes());
}

#[test]
fn a_datagram_that_is_not_whole_or_not_ours_is_refused() {
    let whole = Datarefs::flying().datagram();
    let without = [&whole[..5], &whole[21..]].concat();
    let refused = Record::read(&without, &installation());
    let missing = vec![0, 1];
    assert_eq!(refused, Err(RecordError::Incomplete { missing }));
    for foreign in [&b"BECN\0"[..], b"RREF,", &whole[..whole.len() - 3]] {
        let refused = Record::read(foreign, &installation());
        assert!(matches!(refused, Err(RecordError::Foreign { .. })));
    }
}

#[test]
fn a_run_is_a_whole_number_that_the_datagram_can_hold() {
    let run = |sent: f32| {
        let mut datarefs = Datarefs::flying();
        datarefs.set("avionics/cockpit/run", sent);
        datarefs.record().run()
    };
    for (sent, number) in [(1.0, 1), (4_711.0, 4_711), (16_777_215.0, 16_777_215)] {
        assert_eq!(run(sent), NonZeroU64::new(number));
    }
    for sent in [0.0, -3.0, 2.5, 16_777_216.0, f32::NAN, f32::INFINITY] {
        assert_eq!(run(sent), None, "{sent}");
    }
}
