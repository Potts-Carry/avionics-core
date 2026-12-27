// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a browser asks for first (HTTP/1.1), and whether it may.
//!
//! Every page that a browser has open can call any address, this one too. The browser says from which
//! page a call comes, and by which name it was made, and no page can change that. So only the name of
//! this computer or the address that was called is taken, and a socket only for a page from there. A
//! foreign name that somebody has pointed at this address does not get in.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha1::{Digest as _, Sha1};

use crate::error::End;
use crate::sheets;

/// The longest request that is read, bytes.
pub(crate) const LONGEST: usize = 8_192;
/// The port that a browser leaves out.
const USUAL_PORT: u16 = 80;
/// What RFC 6455 adds to the key of a request.
const ADDED: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
/// Where the page calls for its socket.
const SOCKET: &str = "/link";

/// What is given to a browser.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Given {
    /// A part of the page, of this kind.
    Sheet {
        kind: &'static str,
        text: &'static str,
        /// The name it was called by.
        host: String,
    },
    /// The WebSocket, with the word that says so.
    Socket { accept: String },
    /// Nothing, for this reason.
    Nothing(&'static str),
}

/// Reads a request up to its empty line, and nothing after it.
pub(crate) fn read(from: &mut impl Read) -> Result<String, End> {
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        if request.len() >= LONGEST {
            return Err(End::Foreign("a request has no end"));
        }
        let mut byte = [0_u8; 1];
        from.read_exact(&mut byte)?;
        request.extend(byte);
    }
    String::from_utf8(request).map_err(|_| End::Foreign("a request is no text"))
}

/// What the browser gets for `request`, which came in at the address `at`.
pub(crate) fn answer(request: &str, at: SocketAddr) -> Given {
    let mut first = request.lines().next().unwrap_or_default().split(' ');
    let (method, path) = (first.next(), first.next().unwrap_or_default());
    let Some(host) = field(request, "Host").filter(|host| is_here(host, at)) else {
        return Given::Nothing("403 Forbidden");
    };
    if method != Some("GET") {
        return Given::Nothing("405 Method Not Allowed");
    }
    if path == SOCKET {
        return accept(request, host).map_or(Given::Nothing("403 Forbidden"), |accept| {
            Given::Socket { accept }
        });
    }
    sheets::at(path).map_or(Given::Nothing("404 Not Found"), |(kind, text)| {
        let host = host.to_owned();
        Given::Sheet { kind, text, host }
    })
}

/// The value of a field, if it is there once. Two of them are no answer.
fn field<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    let mut found = request.lines().skip(1).filter_map(|line| {
        let (is, value) = line.split_once(':')?;
        is.eq_ignore_ascii_case(name).then(|| value.trim())
    });
    found.next().filter(|_| found.next().is_none())
}

/// Whether `host` is the address `at`, which was called, or the name that every computer has for
/// itself.
fn is_here(host: &str, at: SocketAddr) -> bool {
    if let Ok(address) = host.parse::<SocketAddr>() {
        return address.ip().to_canonical() == at.ip().to_canonical()
            && address.port() == at.port();
    }
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !host.ends_with(']') => (name, port.parse().ok()),
        _ => (host, Some(USUAL_PORT)),
    };
    let bare = name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
        .unwrap_or(name);
    let is_name = bare.parse::<IpAddr>().map_or_else(
        |_| name.eq_ignore_ascii_case("localhost") && at.ip().to_canonical().is_loopback(),
        |address| address.to_canonical() == at.ip().to_canonical(),
    );
    is_name && port == Some(at.port())
}

/// The word that gives the page of `request` its WebSocket, if the page is one of ours.
fn accept(request: &str, host: &str) -> Option<String> {
    let page = field(request, "Origin")?.strip_prefix("http://")?;
    let is_socket = field(request, "Upgrade")?.eq_ignore_ascii_case("websocket")
        && field(request, "Sec-WebSocket-Version")? == "13";
    let key = field(request, "Sec-WebSocket-Key")?;
    (page.eq_ignore_ascii_case(host) && is_socket)
        .then(|| STANDARD.encode(Sha1::digest(format!("{key}{ADDED}"))))
}

impl Given {
    /// Writes the answer. After that of a socket the connection goes on.
    pub(crate) fn write(&self, into: &mut impl Write) -> std::io::Result<()> {
        let answer = match self {
            Self::Socket { accept } => format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\
                 Connection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            ),
            Self::Nothing(why) => {
                format!("HTTP/1.1 {why}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            }
            // The page may run its own script and call back here, and nothing else. No other page can
            // put it in a frame, where a hand would press what it does not see.
            Self::Sheet { kind, text, host } => format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}; charset=utf-8\r\n\
                 Content-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\
                 X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
                 Content-Security-Policy: default-src 'none'; script-src 'self'; \
                 style-src 'self'; img-src data:; connect-src ws://{host}; base-uri 'none'; \
                 form-action 'none'; frame-ancestors 'none'\r\n\r\n{text}",
                text.len()
            ),
        };
        into.write_all(answer.as_bytes())
    }
}

#[cfg(test)]
mod tests;
