// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a page is sent.

use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use cockpit_link::{FromDeck, Reason};

use crate::board::{Newest, Next, Sent};
use crate::deck::Display;
use crate::lock::locked;
use crate::pages::Shared;
use crate::parts;
use crate::socket::Socket;

/// So often a writer looks whether something is due, when nobody wakes it.
const LOOK: Duration = Duration::from_millis(100);

/// Sends what the display has to show, until the page is gone or sent away.
pub(super) fn write(socket: &Socket, shared: &Shared, seat: u8, display: &Display) {
    let mut sent = Sent {
        link: None,
        picture: None,
        at: Instant::now(),
    };
    loop {
        let next = wait(shared, seat, &sent);
        let is_end = matches!(next, Next::Close(_));
        let done = say(socket, shared, (seat, display), &mut sent, next);
        if is_end || done.is_err() {
            break;
        }
    }
    // The page may be told why, and the reader ends too.
    socket.farewell();
}

fn wait(shared: &Shared, seat: u8, sent: &Sent) -> Next {
    let mut board = locked(&shared.board);
    loop {
        if shared.is_over() {
            return Next::Close(Reason::Ends);
        }
        if let Some(next) = board.next(seat, sent, Instant::now()) {
            return next;
        }
        let waited = shared.turn.wait_timeout(board, LOOK);
        board = match waited {
            Ok((board, _)) => board,
            Err(failed) => failed.into_inner().0,
        };
    }
}

fn say(
    socket: &Socket,
    shared: &Shared,
    (seat, display): (u8, &Display),
    sent: &mut Sent,
    next: Next,
) -> std::io::Result<()> {
    let word = |word: FromDeck| socket.write(word.packet().as_bytes(), &[]);
    match next {
        Next::Picture { newest, is_whole } => {
            let number = sent
                .link
                .map_or(NonZeroU64::MIN, |last| last.saturating_add(1));
            let before = sent.link.zip(sent.picture.as_ref()).filter(|_| !is_whole);
            let before = before.map(|(number, picture)| (number, picture.rgba.as_slice()));
            let messages = parts::messages(number, display.size, before, &newest.rgba)?;
            if messages.is_empty() {
                // Another picture that looks the same.
                still(sent, newest, false, word)?;
            } else {
                locked(&shared.board).goes(seat, number);
                for (fields, file) in messages {
                    socket.write(fields.as_bytes(), &file)?;
                }
                sent.link = Some(number);
                sent.picture = Some(newest);
            }
        }
        Next::Still { newest, is_paused } => still(sent, newest, is_paused, word)?,
        Next::Dark => {
            word(FromDeck::Dark)?;
            sent.picture = None;
        }
        Next::Close(reason) => word(FromDeck::Closing(reason))?,
    }
    sent.at = Instant::now();
    Ok(())
}

/// Says that the page still has the present picture.
fn still(
    sent: &mut Sent,
    newest: Newest,
    is_paused: bool,
    word: impl Fn(FromDeck) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(number) = sent.link {
        word(if is_paused {
            FromDeck::Paused(number)
        } else {
            FromDeck::Same(number)
        })?;
    }
    sent.picture = Some(newest);
    Ok(())
}
