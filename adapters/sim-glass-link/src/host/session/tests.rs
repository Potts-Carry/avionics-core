// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Who is on the computer of the host.

use super::is_near;

#[test]
fn a_station_is_near_when_it_calls_from_the_address_it_calls() {
    for (from, at, near) in [
        ("127.0.0.1", "127.0.0.1", true),
        ("::1", "::1", true),
        // The same computer by its address on the network, and another one there.
        ("192.168.1.20", "192.168.1.20", true),
        ("192.168.1.21", "192.168.1.20", false),
        ("fe80::21", "fe80::20", false),
    ] {
        let [from_ip, at_ip] = [from, at].map(|ip| ip.parse().unwrap());
        assert_eq!(is_near(from_ip, at_ip), near, "{from} calls {at}");
    }
}
