// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::net::TcpListener;

use super::*;

/// The two ends of a connection: a browser, and the socket of the deck.
fn ends() -> (TcpStream, Socket) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let browser = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let patience = Some(Duration::from_secs(5));
    browser.set_read_timeout(patience).unwrap();
    (browser, Socket::new(listener.accept().unwrap().0))
}

fn read(said: &[u8]) -> Result<Message, End> {
    let (mut browser, socket) = ends();
    browser.write_all(said).unwrap();
    browser.shutdown(Shutdown::Write).unwrap();
    socket.read(Instant::now() + Duration::from_secs(5))
}

/// A message in one piece whose mask changes nothing.
fn message(kind: u8, length: &[u8], body: &[u8]) -> Vec<u8> {
    [&[kind], length, &[0; 4], body].concat()
}

#[test]
fn the_masked_example_of_the_standard_is_read() {
    let hello = [
        0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58,
    ];
    assert_eq!(read(&hello).unwrap(), Message::Text("Hello".to_owned()));
}

#[test]
fn a_message_in_pieces_is_put_together_with_a_ping_between() {
    let (mut browser, socket) = ends();
    let said = [
        message(TEXT, &[MASKED | 3], b"Hel"),
        message(FIN | PING, &[MASKED | 2], b"ok"),
        message(FIN | CONTINUED, &[MASKED | 2], b"lo"),
    ];
    browser.write_all(&said.concat()).unwrap();
    let read = socket.read(Instant::now() + Duration::from_secs(5));
    assert_eq!(read.unwrap(), Message::Text("Hello".to_owned()));
    let mut pong = [0; 4];
    browser.read_exact(&mut pong).unwrap();
    assert_eq!(pong, [FIN | PONG, 2, b'o', b'k']);
}

#[test]
fn the_longest_message_is_read_and_no_longer_one() {
    let longest = u16::try_from(LONGEST).unwrap();
    let length = |length: u16| [[MASKED | 126].as_slice(), &length.to_be_bytes()].concat();
    let body = vec![7; LONGEST + 1];
    let fits = message(FIN | BINARY, &length(longest), &body[1..]);
    assert_eq!(read(&fits).unwrap(), Message::Bytes(body[1..].to_vec()));
    let too_long = message(FIN | BINARY, &length(longest + 1), &body);
    assert!(matches!(read(&too_long), Err(End::Foreign(_))));
    // Nor one that only says so, for which no memory is taken.
    let huge = [[MASKED | 127].as_slice(), &u64::MAX.to_be_bytes()].concat();
    let huge = message(FIN | BINARY, &huge, &[]);
    assert!(matches!(read(&huge), Err(End::Foreign(_))));
    // Nor pieces that are too long together.
    let pieces = [
        message(BINARY, &length(longest), &body[1..]),
        message(FIN | CONTINUED, &[MASKED | 1], &[1]),
    ];
    assert!(matches!(read(&pieces.concat()), Err(End::Foreign(_))));
}

#[test]
fn what_a_browser_never_says_is_refused() {
    let long_ping = [MASKED | 126, 0, 126];
    for (what, said) in [
        ("no mask", vec![FIN | TEXT, 0]),
        (
            "a form of its own",
            message(FIN | 0x40 | TEXT, &[MASKED], &[]),
        ),
        (
            "the end of nothing",
            message(FIN | CONTINUED, &[MASKED], &[]),
        ),
        ("an unknown kind", message(FIN | 3, &[MASKED], &[])),
        ("a ping in pieces", message(PING, &[MASKED], &[])),
        ("a long ping", message(FIN | PING, &long_ping, &[0; 126])),
        ("no text", message(FIN | TEXT, &[MASKED | 1], &[0xFF])),
        (
            "two begins",
            [message(TEXT, &[MASKED], &[]), message(TEXT, &[MASKED], &[])].concat(),
        ),
    ] {
        let read = read(&said);
        assert!(matches!(read, Err(End::Foreign(_))), "{what}: {read:?}");
    }
}

#[test]
fn an_end_is_heard() {
    let closed = read(&message(FIN | CLOSE, &[MASKED], &[]));
    assert!(matches!(closed, Err(End::Gone)), "{closed:?}");
    assert!(matches!(read(&[]), Err(End::Broken(_))));
}

#[test]
fn one_that_says_a_letter_now_and_then_is_not_waited_for() {
    let (mut browser, socket) = ends();
    let begun = Instant::now();
    let slow = std::thread::spawn(move || {
        for byte in message(FIN | BINARY, &[MASKED | 125], &[0; 125]) {
            if browser.write_all(&[byte]).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let read = socket.read(begun + Duration::from_millis(200));
    assert!(matches!(read, Err(End::Broken(_))), "{read:?}");
    assert!(
        begun.elapsed() < Duration::from_secs(1),
        "{:?}",
        begun.elapsed()
    );
    socket.hang_up();
    slow.join().unwrap();
}

#[test]
fn a_message_has_the_shortest_head_that_tells_its_length() {
    for (length, head) in [
        (125, vec![0x82, 125]),
        (126, vec![0x82, 126, 0, 126]),
        (65_535, vec![0x82, 126, 255, 255]),
        (65_536, vec![0x82, 127, 0, 0, 0, 0, 0, 1, 0, 0]),
    ] {
        let (mut browser, socket) = ends();
        let body: Vec<u8> = (0..length).map(|at| (at % 251) as u8).collect();
        let theirs = body.clone();
        let sending = std::thread::spawn(move || {
            socket.write(&theirs[..20], &theirs[20..]).unwrap();
        });
        let mut read = Vec::new();
        browser.read_to_end(&mut read).unwrap();
        sending.join().unwrap();
        assert_eq!(read, [head, body].concat(), "{length}");
    }
}
