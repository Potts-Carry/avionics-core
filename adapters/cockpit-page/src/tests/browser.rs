// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a browser does, by the standard and not by the code of this crate.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use cockpit_link::{
    CockpitGreeting, End, Form, FromCockpit, FromDeck, HEAD, Head, Label, Place, Versions,
};

use super::{Pages, SIZE, code};

/// What the deck says.
#[derive(Debug, PartialEq)]
pub(super) enum Said {
    Text(String),
    Bytes(Vec<u8>),
    /// The end of the talk.
    End,
}

/// A page in a browser that has its WebSocket.
#[derive(Debug)]
pub(super) struct Browser(TcpStream);

/// Asks for something, and gives the first line of the answer and the connection.
pub(super) fn ask(address: SocketAddr, request: &str) -> (String, TcpStream) {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        head.extend(byte);
    }
    let head = String::from_utf8(head).unwrap();
    (head.lines().next().unwrap().to_owned(), stream)
}

impl Browser {
    /// Calls for the WebSocket.
    pub(super) fn call(address: SocketAddr) -> Self {
        let request = format!(
            "GET /link HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\n\
             Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
             Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        let (first, stream) = ask(address, &request);
        assert_eq!(first, "HTTP/1.1 101 Switching Protocols");
        Self(stream)
    }

    /// Calls and says who it is; gives the answer too.
    pub(super) fn ask(pages: &Pages, word: &str) -> (Self, String) {
        let mut browser = Self::call(pages.address());
        browser.send(1, word.as_bytes());
        let Said::Text(answer) = browser.hear() else {
            panic!("no answer")
        };
        (browser, answer)
    }

    /// One that has given the code, and its token.
    pub(super) fn paired(pages: &Pages) -> (Self, String) {
        let (browser, answer) = Self::ask(pages, &format!("code {}", code(pages)));
        let token = answer.lines().next().unwrap().strip_prefix("token ");
        let token = token.unwrap_or_else(|| panic!("{answer}")).to_owned();
        (browser, token)
    }

    /// One whose page shows the display at `place`.
    pub(super) fn looking(pages: &Pages, place: Place) -> Self {
        let mut browser = Self::paired(pages).0;
        browser.greet(place);
        assert!(matches!(browser.hear(), Said::Bytes(_)));
        super::until("a seat", || pages.lookers(place) > 0);
        browser
    }

    pub(super) fn greet(&mut self, place: Place) {
        let greeting = CockpitGreeting {
            place,
            size: Some(SIZE),
            form: Form::Png,
            run: None,
            plays_sound: false,
            simulator: Label::default(),
        };
        self.send(2, greeting.packet(Versions::OURS).as_bytes());
    }

    pub(super) fn say(&mut self, word: FromCockpit) {
        self.send(2, word.packet().as_bytes());
    }

    /// Sends a message in one masked piece.
    pub(super) fn send(&mut self, kind: u8, body: &[u8]) {
        let mask = [0x37, 0xfa, 0x21, 0x3d];
        let mut bytes = vec![0x80 | kind];
        match body.len() {
            short @ 0..=125 => bytes.push(0x80 | short as u8),
            long => {
                bytes.push(0x80 | 126);
                bytes.extend((long as u16).to_be_bytes());
            }
        }
        bytes.extend(mask);
        bytes.extend(
            body.iter()
                .zip(mask.iter().cycle())
                .map(|(byte, mask)| byte ^ mask),
        );
        self.0.write_all(&bytes).unwrap();
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut bytes = [0; N];
        self.0.read_exact(&mut bytes).ok().map(|()| bytes)
    }

    /// The next that the deck says. An end without a word is one too.
    pub(super) fn hear(&mut self) -> Said {
        let Some([kind, length]) = self.array() else {
            return Said::End;
        };
        let length = match length {
            126 => u16::from_be_bytes(self.array().unwrap()).into(),
            127 => usize::try_from(u64::from_be_bytes(self.array().unwrap())).unwrap(),
            short => short.into(),
        };
        let mut body = vec![0; length];
        if self.0.read_exact(&mut body).is_err() {
            return Said::End;
        }
        match kind {
            0x81 => Said::Text(String::from_utf8(body).unwrap()),
            0x82 => Said::Bytes(body),
            0x88 => Said::End,
            other => panic!("a message of the kind {other}"),
        }
    }

    /// The next word of the link, with the file of a picture.
    pub(super) fn word(&mut self) -> Option<(FromDeck, Vec<u8>)> {
        let said = self.hear();
        let Said::Bytes(bytes) = said else {
            assert_eq!(said, Said::End);
            return None;
        };
        let (head, body) = bytes.split_first_chunk::<HEAD>().unwrap();
        let head = Head::read(*head, End::Deck).unwrap();
        let (fields, file) = body.split_at(head.fields());
        let word = FromDeck::read(&head, fields).unwrap().unwrap();
        Some((word, file.to_vec()))
    }
}
