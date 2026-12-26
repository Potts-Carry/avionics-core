// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Datagrams as X-Plane sends and takes them.

use crate::datarefs::all;
use crate::{Record, RecordError, requests, silences};

/// The datagram that X-Plane sends when it has taken all the requests.
fn datagram() -> Vec<u8> {
    let mut datagram = b"RREF,".to_vec();
    for request in requests() {
        assert!(request.starts_with(b"RREF\0") && request.len() == 413);
        datagram.extend(&request[9..13]);
        datagram.extend(1.5_f32.to_le_bytes());
    }
    datagram
}

#[test]
fn all_is_asked_for_once_and_fits_one_datagram() {
    let paths = all();
    // X-Plane 12.4.4 sends up to 183 in one, and the rest in another.
    assert!(paths.len() <= 183, "{}", paths.len());
    let mut once = paths.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), paths.len());
    let [asked, ended] = [requests(), silences()].map(|all| all.concat());
    assert_eq!(asked.len(), paths.len() * 413);
    assert_eq!(asked[5..9], 150_u32.to_le_bytes());
    assert_eq!(ended[5..9], 0_u32.to_le_bytes());
}

#[test]
fn a_datagram_that_is_not_whole_or_not_ours_is_refused() {
    let whole = datagram();
    let without = [&whole[..5], &whole[21..]].concat();
    let refused = Record::read(&without);
    let missing = vec![0, 1];
    assert_eq!(refused, Err(RecordError::Incomplete { missing }));
    for foreign in [&b"BECN\0"[..], b"RREF,", &whole[..whole.len() - 3]] {
        let refused = Record::read(foreign);
        assert!(matches!(refused, Err(RecordError::Foreign { .. })));
    }
}
