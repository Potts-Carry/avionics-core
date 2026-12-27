// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Orders and messages, byte by byte.

use super::*;

fn word(packet: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(packet[at..at + 4].try_into().unwrap())
}

fn message(kind: u32, body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(body.len() + 12).unwrap();
    let mut packet: Vec<u8> = [length, VERSION, kind]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    packet.extend(body);
    packet
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn read(bytes: &[u8]) -> Result<Option<Message>, WireError> {
    let mut inbox = Inbox::default();
    inbox.receive(bytes);
    inbox.next_message()
}

#[test]
fn the_first_order_tells_the_name_and_the_version() {
    let packet = Order::open("Deck").packet(0);
    assert_eq!(packet.len(), 16 + 256 + 4 + 1 + 3 + 16);
    assert_eq!(word(&packet, 0) as usize, packet.len());
    assert_eq!([word(&packet, 4), word(&packet, 8)], [6, 0xF000_0001]);
    assert_eq!(&packet[16..21], b"Deck\0");
    assert_eq!(&packet[272..280], b"\0\0\0\0\0RS\0");
    assert_eq!(
        [280, 284, 288, 292].map(|at| word(&packet, at)),
        [12, 2, 282_174, 999]
    );
}

#[test]
fn a_variable_is_defined_with_its_unit_its_kind_and_its_number() {
    let variable = ("AIRSPEED INDICATED", "knots");
    let packet = Order::define(1, 8, variable, Kind::Number).packet(7);
    assert_eq!(packet.len(), 16 + 4 + 256 + 256 + 12);
    assert_eq!([word(&packet, 8), word(&packet, 12)], [0xF000_000C, 7]);
    assert_eq!(word(&packet, 16), 1);
    assert_eq!(&packet[20..39], b"AIRSPEED INDICATED\0");
    assert_eq!(&packet[276..282], b"knots\0");
    assert_eq!([532, 536, 540].map(|at| word(&packet, at)), [4, 0, 8]);
}

#[test]
fn a_text_too_long_for_its_field_still_ends() {
    let packet = Order::name_event(1, &"x".repeat(400)).packet(0);
    assert_eq!(packet.len(), 16 + 4 + 256);
    assert_eq!(packet[274..], [b'x', 0]);
}

#[test]
fn messages_come_in_any_pieces() {
    let mut bytes = message(4, &words(&[u32::MAX, 102, 1]));
    bytes.extend(message(1, &words(&[7, 31, 2])));
    let mut inbox = Inbox::default();
    let mut read = Vec::new();
    for byte in bytes {
        inbox.receive(&[byte]);
        read.extend(inbox.next_message().unwrap());
    }
    let paused = Message::Event {
        event: 102,
        value: 1,
    };
    let refused = Message::Refused {
        reason: 7,
        sequence: 31,
    };
    assert_eq!(read, [paused, refused]);
}

#[test]
fn a_message_that_cannot_be_is_an_error() {
    assert_eq!(
        read(&words(&[8, 6, 3])),
        Err(WireError::Length { length: 8 })
    );
    let text = read(b"HTTP/1.1 400 Bad Request");
    assert!(matches!(text, Err(WireError::Length { .. })), "{text:?}");
    let short = read(&message(8, &words(&[1, 1])));
    assert_eq!(
        short,
        Err(WireError::CutOff {
            kind: 8,
            length: 20
        })
    );
    assert_eq!(read(&message(33, &[1, 2, 3])), Ok(Some(Message::Other(33))));
}

/// The first bytes that version 1.9.37 of the simulator answered with: it lets the program in,
/// refuses a variable that does not exist, and tells that the simulation runs.
#[test]
fn the_simulators_own_answers_are_understood() {
    let mut bytes = words(&[308, 6, 2]);
    bytes.extend(b"SunRise");
    bytes.resize(12 + 256, 0);
    bytes.extend(words(&[12, 2, 282_174, 999, 12, 2, 0, 0, 64, 0]));
    bytes.extend(words(&[24, 6, 1, 7, 92, 2]));
    bytes.extend(words(&[24, 6, 4, u32::MAX, 101, 1]));
    let mut inbox = Inbox::default();
    inbox.receive(&bytes);
    let mut next = || inbox.next_message().unwrap();
    let open = Message::Open {
        name: "SunRise".to_owned(),
        version: [12, 2, 282_174, 999],
    };
    assert_eq!(next(), Some(open));
    let refused = Message::Refused {
        reason: 7,
        sequence: 92,
    };
    assert_eq!(next(), Some(refused));
    let runs = Message::Event {
        event: 101,
        value: 1,
    };
    assert_eq!(next(), Some(runs));
    assert_eq!(next(), None);
}

#[test]
fn values_are_set_on_the_users_aircraft() {
    let packet = Order::set(4, &[0.25, -1.0], "the controls").packet(0);
    assert_eq!(word(&packet, 0) as usize, 16 + 20 + 16);
    assert_eq!(word(&packet, 8), 0xF000_0010);
    let head: Vec<u32> = (4..9).map(|n| word(&packet, n * 4)).collect();
    assert_eq!(head, [4, USER, 0, 1, 16]);
    let values = [&packet[36..44], &packet[44..]];
    let values = values.map(|bytes| f64::from_le_bytes(bytes.try_into().unwrap()));
    assert_eq!(values, [0.25, -1.0]);
}

#[test]
fn an_event_is_heard_in_a_group_that_takes_it_from_nobody() {
    let heard = Order::hear_event(1, 201, "HEADING_BUG_SET").packet(0);
    assert_eq!(heard.len(), 16 + 12);
    let numbers = [8, 16, 20, 24].map(|at| word(&heard, at));
    assert_eq!(numbers, [0xF000_0007, 1, 201, 0]);
    let ranked = Order::rank_group(1, HIGHEST).packet(0);
    assert_eq!(ranked.len(), 16 + 8);
    assert_eq!([8, 16, 20].map(|at| word(&ranked, at)), [0xF000_0009, 1, 1]);
}

#[test]
fn the_aircraft_around_are_asked_for_within_a_distance() {
    let packet = Order::request_aircraft(3, 5, 74_000).packet(0);
    assert_eq!(packet.len(), 16 + 16);
    let numbers = [8, 16, 20, 24, 28].map(|at| word(&packet, at));
    assert_eq!(numbers, [0xF000_000F, 3, 5, 74_000, 2]);
}

/// A program that sends an event with this priority does not hear it in a group of the highest.
#[test]
fn there_is_a_priority_between_the_highest_and_the_simulators_own() {
    let packet = Order::send_event(1, "AUTOPILOT_OFF", 0, BELOW).packet(0);
    assert_eq!(word(&packet, 28), 1_900_000_000);
    assert!(word(&packet, 28) > HIGHEST);
}
