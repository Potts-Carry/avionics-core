// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A WebSocket (RFC 6455).

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::error::End;
use crate::lock::locked;

/// The longest message that a page may send, bytes. A page has none that is longer than the fields of
/// a message.
pub(crate) const LONGEST: usize = 512;
/// How long a browser may take for the end of the talk.
const FAREWELL: Duration = Duration::from_secs(1);

const FIN: u8 = 0x80;
const MASKED: u8 = 0x80;
const CONTINUED: u8 = 0;
const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;
/// The longest word of control.
const SHORT: usize = 125;

/// A message of a page.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Message {
    Text(String),
    Bytes(Vec<u8>),
}

/// The stream until an instant. What has not come by then does not come.
#[derive(Debug)]
pub(crate) struct Until<'a>(pub(crate) &'a TcpStream, pub(crate) Instant);

impl Read for Until<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let left = self.1.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.0.set_read_timeout(Some(left))?;
        self.0.read(into)
    }
}

/// The connection with a page that has been given a WebSocket.
#[derive(Debug)]
pub(crate) struct Socket {
    stream: TcpStream,
    writing: Mutex<()>,
}

/// A piece of a message.
struct Piece {
    is_last: bool,
    kind: u8,
    body: Vec<u8>,
}

impl Socket {
    pub(crate) fn new(stream: TcpStream) -> Self {
        let writing = Mutex::default();
        Self { stream, writing }
    }

    /// The next message, which must be here by `until`.
    pub(crate) fn read(&self, until: Instant) -> Result<Message, End> {
        let mut from = Until(&self.stream, until);
        let mut begun: Option<(u8, Vec<u8>)> = None;
        loop {
            let room = begun
                .as_ref()
                .map_or(LONGEST, |(_, body)| LONGEST.saturating_sub(body.len()));
            let piece = piece(&mut from, room)?;
            match (piece.kind, &mut begun) {
                (CLOSE, _) => return Err(End::Gone),
                (PING, _) => {
                    self.send(PONG, &[], &piece.body)?;
                    continue;
                }
                (PONG, _) => continue,
                (TEXT | BINARY, None) => begun = Some((piece.kind, piece.body)),
                (CONTINUED, Some((_, body))) => body.extend(piece.body),
                _ => return Err(End::Foreign("a message is in no order")),
            }
            if let Some((kind, body)) = begun.take_if(|_| piece.is_last) {
                return if kind == TEXT {
                    let text = String::from_utf8(body);
                    text.map(Message::Text)
                        .map_err(|_| End::Foreign("a text is no text"))
                } else {
                    Ok(Message::Bytes(body))
                };
            }
        }
    }

    pub(crate) fn say(&self, text: &str) -> std::io::Result<()> {
        self.send(TEXT, &[], text.as_bytes())
    }

    /// Sends one message, whose bytes are `head` and `body` after each other.
    pub(crate) fn write(&self, head: &[u8], body: &[u8]) -> std::io::Result<()> {
        self.send(BINARY, head, body)
    }

    fn send(&self, kind: u8, head: &[u8], body: &[u8]) -> std::io::Result<()> {
        let length = head.len().saturating_add(body.len());
        let mut first = vec![FIN | kind];
        match (u8::try_from(length), u16::try_from(length)) {
            (Ok(short), _) if usize::from(short) <= SHORT => first.push(short),
            (_, Ok(middle)) => {
                first.push(126);
                first.extend(middle.to_be_bytes());
            }
            _ => {
                first.push(127);
                // No computer has more memory than this can count.
                let long = u64::try_from(length).unwrap_or(u64::MAX);
                first.extend(long.to_be_bytes());
            }
        }
        first.extend(head);
        let _one_at_a_time = locked(&self.writing);
        (&self.stream).write_all(&first)?;
        (&self.stream).write_all(body)
    }

    /// Ends the talk, and waits a little until the browser has read what was said last.
    pub(crate) fn farewell(&self) {
        if self.send(CLOSE, &[], &[]).is_ok() {
            self.stream.shutdown(Shutdown::Write).ok();
            let mut rest = Until(&self.stream, Instant::now() + FAREWELL);
            let mut room = [0_u8; LONGEST];
            while rest.read(&mut room).is_ok_and(|count| count > 0) {}
        }
        self.hang_up();
    }

    /// Ends the connection at once, for whoever reads or writes too.
    pub(crate) fn hang_up(&self) {
        self.stream.shutdown(Shutdown::Both).ok();
    }
}

/// Reads one piece, whose body has no more than `room` bytes.
fn piece(from: &mut impl Read, room: usize) -> Result<Piece, End> {
    let [kind, length] = array(from)?;
    if length & MASKED == 0 {
        return Err(End::Foreign("a page masks all it says"));
    }
    if kind & 0x70 != 0 {
        return Err(End::Foreign("a message is of no known form"));
    }
    let (is_last, kind) = (kind & FIN != 0, kind & 0x0F);
    let length = match length & !MASKED {
        126 => u64::from(u16::from_be_bytes(array(from)?)),
        127 => u64::from_be_bytes(array(from)?),
        short => u64::from(short),
    };
    let is_control = kind >= CLOSE;
    let most = if is_control { SHORT } else { room };
    let length = usize::try_from(length)
        .ok()
        .filter(|length| *length <= most);
    let length = length.ok_or(End::Foreign("a message is too long"))?;
    if is_control && !is_last {
        return Err(End::Foreign("a word of control is in pieces"));
    }
    let mask: [u8; 4] = array(from)?;
    let mut body = vec![0_u8; length];
    from.read_exact(&mut body)?;
    for (byte, mask) in body.iter_mut().zip(mask.iter().cycle()) {
        *byte ^= mask;
    }
    Ok(Piece {
        is_last,
        kind,
        body,
    })
}

fn array<const N: usize>(from: &mut impl Read) -> Result<[u8; N], End> {
    let mut bytes = [0_u8; N];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests;
