// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What still waits when a newer picture is in a texture.

use std::net::TcpListener;

use avionics_base::memory::Name;
use cockpit_link::{Form, Place};

use super::*;

#[test]
fn what_waits_is_dropped_for_a_newer_picture_in_a_texture() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let greeting = CockpitGreeting {
        place: Place::LEFT,
        size: Some([4, 2]),
        form: Form::Pixels,
        run: None,
        plays_sound: false,
        simulator: Name::new("a simulator").unwrap(),
    };
    let viewer = Viewer::new(stream, &greeting);
    let device = [7; 16];
    {
        let mut lending = locked(&viewer.lending);
        lending.named(device);
        lending.offered(2);
        lending.answered(true);
    }
    // Nothing writes, so all of this waits.
    for texture in 0..2 {
        viewer.send(Next::Picture(1, Arc::default()));
        viewer.post(|outbox| outbox.again = true);
        assert_eq!(viewer.turn(1, Some(device)), Turn::Into(texture));
        assert!(viewer.send_lent(texture, 2));
    }
    // Each picture in a texture is told of, for the cockpit has to wait on it.
    assert!(matches!(viewer.job(), Job::Lent(2, 0)));
    assert!(matches!(viewer.job(), Job::Lent(2, 1)));
    let outbox = locked(&viewer.outbox);
    assert!(outbox.next.is_none(), "an older picture comes after it");
    assert!(!outbox.again, "an older picture comes once more");
}
