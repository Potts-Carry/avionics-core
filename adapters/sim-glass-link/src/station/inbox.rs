// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What has come from the host.

use std::collections::VecDeque;
use std::net::TcpStream;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::de::DeserializeOwned;
use tracing::warn;

use super::Outgoing;
use crate::change;
use crate::error::LinkError;
use crate::files::{Fetched, FileHead, Receiving, Shelf};
use crate::wire::{self, Kind, PIECE, TO_STATION, Wanted};

/// How many pieces are asked for before they come. They wait in the network, and a state
/// waits behind them.
const AHEAD: u64 = 2;

/// A file still to come.
#[derive(Debug, Clone)]
struct Owed {
    /// Its number with the host.
    number: u32,
    head: FileHead,
    /// Where the next piece to ask for begins.
    asked: u64,
}

#[derive(Debug)]
struct Contents<S> {
    state: Option<S>,
    ended: Option<Arc<LinkError>>,
    /// Where files go, once they are asked for.
    shelf: Option<Arc<Shelf>>,
    /// What the host offers, once it has said so.
    offered: Option<Vec<FileHead>>,
    /// Files still to come, the one on its way first.
    owed: VecDeque<Owed>,
    fetched: Fetched,
    /// To the host, until the station hangs up.
    send: Option<Sender<Outgoing>>,
}

/// What is called when a state has come.
struct Bell(Box<dyn Fn() + Send>);

impl std::fmt::Debug for Bell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Bell")
    }
}

/// The newest state, and the files.
#[derive(Debug)]
pub(super) struct Inbox<S> {
    contents: Mutex<Contents<S>>,
    news: Condvar,
    bell: Mutex<Option<Bell>>,
}

impl<S> Inbox<S> {
    pub(super) fn new(send: Sender<Outgoing>) -> Self {
        Self {
            contents: Mutex::new(Contents {
                state: None,
                ended: None,
                shelf: None,
                offered: None,
                owed: VecDeque::new(),
                fetched: Fetched::default(),
                send: Some(send),
            }),
            news: Condvar::new(),
            bell: Mutex::default(),
        }
    }

    pub(super) fn ring_with(&self, bell: impl Fn() + Send + 'static) {
        *self.bell.lock().unwrap_or_else(PoisonError::into_inner) = Some(Bell(Box::new(bell)));
    }

    /// Tells whoever waits here, and whoever has a bell.
    fn tell(&self) {
        self.news.notify_all();
        if let Some(Bell(ring)) = &*self.bell.lock().unwrap_or_else(PoisonError::into_inner) {
            ring();
        }
    }

    fn contents(&self) -> MutexGuard<'_, Contents<S>> {
        self.contents.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn latest(&self) -> Option<S> {
        self.contents().state.take()
    }

    pub(super) fn latest_blocking(&self, patience: Duration) -> Option<S> {
        let none =
            |contents: &mut Contents<S>| contents.state.is_none() && contents.ended.is_none();
        let (mut contents, _) = self
            .news
            .wait_timeout_while(self.contents(), patience, none)
            .unwrap_or_else(PoisonError::into_inner);
        contents.state.take()
    }

    pub(super) fn ended(&self) -> Option<Arc<LinkError>> {
        self.contents().ended.clone()
    }

    pub(super) fn fetched(&self) -> Fetched {
        self.contents().fetched
    }

    pub(super) fn hang_up(&self) {
        self.contents().send = None;
    }

    pub(super) fn keep_files_on(&self, shelf: Shelf) {
        let mut contents = self.contents();
        contents.shelf = Some(Arc::new(shelf));
        contents.order();
    }
}

impl<S: DeserializeOwned> Inbox<S> {
    /// Takes what comes until the connection ends.
    pub(super) fn fill_from(&self, stream: TcpStream) {
        let ended = self.fill(stream).err();
        let mut contents = self.contents();
        contents.ended = Some(Arc::new(
            ended.unwrap_or(LinkError::Foreign("the host said goodbye")),
        ));
        contents.send = None;
        drop(contents);
        self.tell();
    }

    fn fill(&self, mut stream: TcpStream) -> Result<(), LinkError> {
        let mut coming: Option<Receiving> = None;
        let mut bytes = Vec::new();
        loop {
            let (kind, body) = wire::read(&mut stream, TO_STATION)?;
            match kind {
                Kind::State => {
                    bytes = change::apply(&bytes, &body, TO_STATION)?;
                    let state = wire::value(&bytes)?;
                    self.contents().state = Some(state);
                    self.tell();
                }
                Kind::Files => {
                    coming = None;
                    let mut contents = self.contents();
                    contents.offered = Some(wire::value(&body)?);
                    contents.order();
                }
                Kind::Piece => self.keep(&mut coming, &body)?,
                _ => return Err(LinkError::Foreign("a host does not send that")),
            }
        }
    }

    /// Puts a piece of a file where it belongs. A disk that fails loses the file, not the
    /// link.
    fn keep(&self, coming: &mut Option<Receiving>, body: &[u8]) -> Result<(), LinkError> {
        const SHORT: LinkError = LinkError::Foreign("a piece of a file is cut short");
        let (number, rest) = body.split_first_chunk().ok_or(SHORT)?;
        let (place, piece) = rest.split_first_chunk().ok_or(SHORT)?;
        let (number, place) = (u32::from_le_bytes(*number), u64::from_le_bytes(*place));
        let (shelf, owed) = {
            let contents = self.contents();
            (contents.shelf.clone(), contents.owed.front().cloned())
        };
        let (Some(shelf), Some(Owed { head, .. })) =
            (shelf, owed.filter(|owed| owed.number == number))
        else {
            // It is of a file that failed, or of an offer since replaced.
            return Ok(());
        };
        if piece.is_empty() {
            warn!(file = head.name, "the host cannot read a file it offers");
            self.contents().pass_on();
            return Ok(());
        }
        let kept = (|| {
            let mut file = match coming.take().filter(|file| file.head == head) {
                Some(file) => file,
                None => Receiving::begin(&shelf, head)?,
            };
            file.take(place, piece)?;
            if file.have < file.head.bytes {
                *coming = Some(file);
                return Ok(false);
            }
            file.finish(&shelf).map(|()| true)
        })();
        let mut contents = self.contents();
        contents.fetched.bytes += piece.len() as u64;
        match kept {
            Ok(false) => {
                contents.ask();
                return Ok(());
            }
            Ok(true) => {}
            Err(error @ LinkError::Foreign(_)) => return Err(error),
            Err(error) => warn!(%error, "a file of the host is not kept"),
        }
        contents.pass_on();
        Ok(())
    }
}

impl<S> Contents<S> {
    /// Asks for what is wanted, offered and not here, once all that is known.
    fn order(&mut self) {
        let (Some(shelf), Some(offered)) = (&self.shelf, &self.offered) else {
            return;
        };
        let wanted = || (0_u32..).zip(offered).filter(|(_, head)| shelf.wants(head));
        let of = wanted().map(|(_, head)| head.bytes).sum();
        self.owed = wanted()
            .filter(|(_, head)| head.bytes > 0 && !shelf.has(head))
            .map(|(number, head)| Owed {
                number,
                head: head.clone(),
                asked: 0,
            })
            .collect();
        let owed: u64 = self.owed.iter().map(|owed| owed.head.bytes).sum();
        self.fetched = Fetched {
            bytes: of - owed,
            of,
            complete: self.owed.is_empty(),
        };
        (0..AHEAD).for_each(|_| self.ask());
    }

    /// Asks for the next piece of the first file owed, if one is still to be asked for.
    fn ask(&mut self) {
        let (Some(send), Some(owed)) = (&self.send, self.owed.front_mut()) else {
            return;
        };
        if owed.asked >= owed.head.bytes {
            return;
        }
        let wanted = Wanted {
            number: owed.number,
            stamp: owed.head.stamp,
            place: owed.asked,
        };
        owed.asked += PIECE as u64;
        if let Ok(body) = postcard::to_stdvec(&wanted) {
            send.send((Kind::Want, body)).ok();
        }
    }

    /// Leaves the first file owed, which is here or cannot be had, for the one after it.
    fn pass_on(&mut self) {
        self.owed.pop_front();
        self.fetched.complete = self.owed.is_empty();
        (0..AHEAD).for_each(|_| self.ask());
    }
}
