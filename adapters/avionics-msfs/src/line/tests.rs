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
        if let Some(message) = line.next_blocking(Duration::from_millis(20))? {
            return Ok(message);
        }
        assert!(began.elapsed() < Duration::from_secs(20), "nothing came");
    }
}

/// A message that tells of a refused order.
fn refusal(sequence: u32) -> Vec<u8> {
    let words = [20, 6, 1, 7, sequence];
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[test]
fn an_order_that_was_refused_is_told_once_by_its_name() {
    let variable = |name| Order::define(1, 0, (name, "feet"), crate::Kind::Number);
    let (mut line, mut simulator) = both(&[Order::open("Deck"), variable("A"), variable("B")]);
    for sequence in [2_u32, 2, 77] {
        simulator.write_all(&refusal(sequence)).unwrap();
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

#[test]
fn the_first_order_of_a_long_greeting_is_still_known_by_its_name() {
    let mut greeting = vec![Order::name_event(0, "FIRST")];
    greeting.extend((1..400).map(|event| Order::name_event(event, "OTHER")));
    let (mut line, mut simulator) = both(&greeting);
    simulator.write_all(&refusal(0)).unwrap();
    next(&mut line).unwrap();
    assert!(line.refused.contains("FIRST"), "{:?}", line.refused);
}

/// A wait as long as this would be seen.
const LONG: Duration = Duration::from_secs(10);

#[test]
fn without_patience_a_message_is_looked_for_and_not_waited_for() {
    let (mut line, mut simulator) = both(&[]);
    let began = Instant::now();
    assert_eq!(line.next_blocking(Duration::ZERO).unwrap(), None);
    // Two that came together are both there, one after the other.
    simulator
        .write_all(&[refusal(1), refusal(2)].concat())
        .unwrap();
    for sequence in [1, 2] {
        let told = loop {
            if let Some(told) = line.next_blocking(Duration::ZERO).unwrap() {
                break told;
            }
            assert!(began.elapsed() < LONG, "it is never seen");
        };
        assert_eq!(
            told,
            Message::Refused {
                reason: 7,
                sequence
            }
        );
    }
    assert!(began.elapsed() < LONG);
}

#[test]
fn with_patience_a_message_is_given_as_it_comes() {
    let (mut line, mut simulator) = both(&[]);
    let sends = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        simulator.write_all(&refusal(3)).unwrap();
        simulator
    });
    let began = Instant::now();
    assert!(line.next_blocking(LONG).unwrap().is_some());
    assert!(began.elapsed() < LONG / 2, "{:?}", began.elapsed());
    // The end does not wait as long as the last message was waited for, though nobody answers.
    let _simulator = sends.join().unwrap();
    let began = Instant::now();
    drop(line);
    assert!(began.elapsed() < LONG / 2, "{:?}", began.elapsed());
}

/// The simulator reads nothing, so at last it takes no more.
#[test]
fn an_order_is_not_waited_for_longer_than_the_caller_says() {
    let (mut line, _simulator) = both(&[]);
    let orders = vec![Order::name_event(1, "SOME_EVENT"); 1_000];
    let began = Instant::now();
    loop {
        assert!(began.elapsed() < LONG, "it takes everything");
        let sent = Instant::now();
        if line.send_blocking(&orders, Duration::ZERO).is_err() {
            // And nobody is said farewell to, who would not hear it.
            drop(line);
            assert!(sent.elapsed() < FAREWELL, "{:?}", sent.elapsed());
            break;
        }
    }
}
