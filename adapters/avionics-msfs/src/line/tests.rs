// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a connection takes for the simulator, and what it says of orders that were refused.

use std::net::TcpListener;

use super::*;

/// A connection, and the other end of it.
fn both(greeting: &[Order]) -> (Line, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let line = call_blocking(listener.local_addr().unwrap(), greeting).unwrap();
    (line, listener.accept().unwrap().0)
}

/// Goes on until a message comes, or the connection ends.
fn next(line: &mut Line) -> Result<Message, Broken> {
    let began = Instant::now();
    loop {
        if let Some(message) = line.next_blocking()? {
            return Ok(message);
        }
        assert!(began.elapsed() < Duration::from_secs(20), "nothing came");
    }
}

#[test]
fn an_order_that_was_refused_is_told_once_by_its_name() {
    let variable = |name| Order::define(1, 0, (name, "feet"), crate::Kind::Number);
    let (mut line, mut simulator) = both(&[Order::open("Deck"), variable("A"), variable("B")]);
    for sequence in [2_u32, 2, 77] {
        let words = [20, 6, 1, 7, sequence];
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        simulator.write_all(&bytes).unwrap();
        let refused = Message::Refused {
            reason: 7,
            sequence,
        };
        assert_eq!(next(&mut line).unwrap(), refused);
    }
    let named: Vec<&str> = line.refused.iter().map(String::as_str).collect();
    assert_eq!(named, ["B", "an order"]);
}

#[test]
fn what_is_not_the_simulator_is_not_listened_to() {
    let (mut line, mut stranger) = both(&[]);
    stranger.write_all(b"HTTP/1.1 400 Bad Request").unwrap();
    let ended = next(&mut line);
    assert!(matches!(ended, Err(Broken::Stranger(_))), "{ended:?}");
}

#[test]
fn a_simulator_that_ends_ends_the_connection() {
    let (mut line, simulator) = both(&[]);
    drop(simulator);
    assert!(matches!(next(&mut line), Err(Broken::Closed)));
}
