// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One station, as the host has it.

use std::collections::VecDeque;
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use tracing::warn;

use super::{Reach, Shared, locked};
use crate::change;
use crate::error::LinkError;
use crate::files::{FileHead, Offered, Reading};
use crate::greeting::{self, Greeting, Purpose};
use crate::pass::{self, Refusal};
use crate::wire::{self, Kind, TO_HOST, TO_STATION, Wanted};

/// A station says something at least every second; one this quiet is gone.
const QUIET: Duration = Duration::from_secs(6);
/// A station that takes nothing for this long is gone too.
const STUCK: Duration = Duration::from_secs(6);
/// The most pieces of files a station may wait for at a time.
const MOST_WANTED: usize = 16;

/// What waits to be sent to a station.
#[derive(Debug, Default)]
struct Outbox {
    state: Option<Arc<Vec<u8>>>,
    list: Option<Vec<FileHead>>,
    offered: Vec<Offered>,
    wanted: VecDeque<Wanted>,
    closed: bool,
}

/// The next thing to send.
enum Next {
    State(Arc<Vec<u8>>),
    List(Vec<FileHead>),
    Piece(Wanted, Offered),
}

/// A station that has been greeted.
#[derive(Debug)]
pub(super) struct Session {
    number: u32,
    /// It is on the computer of the host.
    near: bool,
    stream: TcpStream,
    outbox: Mutex<Outbox>,
    waiting: Condvar,
}

impl Session {
    /// Greets the station on `stream`; `None` if it only wanted to know who is here.
    pub(super) fn greet(mut stream: TcpStream, shared: &Shared) -> Result<Option<Self>, LinkError> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(QUIET))?;
        stream.set_write_timeout(Some(STUCK))?;
        let hello = wire::read_body(&mut stream, Kind::Hello, greeting::LONGEST)?;
        if greeting::is_older(&hello) {
            let answer = greeting::for_older(&shared.name, shared.protocol)?;
            wire::write(&mut stream, Kind::Welcome, &[&answer])?;
            return Err(LinkError::Older);
        }
        let hello = Greeting::read(&hello)?;
        let mut answer = |welcome: &Greeting| -> Result<(), LinkError> {
            Ok(wire::write(
                &mut stream,
                Kind::Welcome,
                &[&welcome.bytes()],
            )?)
        };
        let fits = match hello.purpose {
            Purpose::Looks => {
                answer(&shared.welcome)?;
                return Ok(None);
            }
            Purpose::Shows => shared.protocol.check(&hello.panel),
            Purpose::Has => Err(LinkError::Foreign("a host greets a host")),
        };
        // One that is turned away is told first what there is.
        let pass = match fits.and_then(|()| hello.pass()) {
            Ok(pass) => pass,
            Err(error) => {
                answer(&shared.welcome)?;
                return Err(error);
            }
        };
        let admitted = pass::admit(&mut locked(&shared.pairing), &pass, Instant::now());
        answer(
            &shared
                .welcome
                .clone()
                .with(admitted.as_ref().map_err(|why| *why))?,
        )?;
        admitted.map_err(Refusal::error)?;
        Ok(Some(Self {
            number: shared.next.fetch_add(1, Ordering::Relaxed),
            near: is_near(stream.peer_addr()?.ip(), stream.local_addr()?.ip()),
            stream,
            outbox: Mutex::default(),
            waiting: Condvar::new(),
        }))
    }

    pub(super) const fn number(&self) -> u32 {
        self.number
    }

    pub(super) const fn is_within(&self, reach: Reach) -> bool {
        match reach {
            Reach::All => true,
            Reach::Near => self.near,
            Reach::Far => !self.near,
        }
    }

    /// Sends `state` next, in place of one that still waits.
    pub(super) fn show(&self, state: &Arc<Vec<u8>>) {
        locked(&self.outbox).state = Some(Arc::clone(state));
        self.waiting.notify_one();
    }

    pub(super) fn offer(&self, files: &[Offered]) {
        let mut outbox = locked(&self.outbox);
        outbox.list = Some(files.iter().map(|file| file.head.clone()).collect());
        outbox.offered = files.to_vec();
        outbox.wanted.clear();
        drop(outbox);
        self.waiting.notify_one();
    }

    /// Ends the connection, which ends both threads of the session.
    pub(super) fn close(&self) {
        locked(&self.outbox).closed = true;
        self.stream.shutdown(Shutdown::Both).ok();
        self.waiting.notify_all();
    }

    /// Talks with the station until one of the two has had enough, and says why. `take`
    /// takes an action, or says that there is no room for it.
    pub(super) fn serve<A: DeserializeOwned>(&self, take: impl Fn(A) -> bool) -> LinkError {
        std::thread::scope(|scope| {
            let sending = std::thread::Builder::new()
                .name("glass link sender".to_owned())
                .spawn_scoped(scope, || {
                    let ended = self.send();
                    self.close();
                    ended
                });
            let heard = match sending {
                Ok(_) => self.listen(take),
                Err(error) => Err(LinkError::Thread(error)),
            };
            self.close();
            heard.err().unwrap_or(LinkError::Foreign("it said goodbye"))
        })
    }

    fn listen<A: DeserializeOwned>(&self, take: impl Fn(A) -> bool) -> Result<(), LinkError> {
        let mut from = &self.stream;
        loop {
            let (kind, body) = wire::read(&mut from, TO_HOST)?;
            match kind {
                Kind::Here => {}
                Kind::Action => {
                    if !take(wire::value(&body)?) {
                        return Err(LinkError::Foreign("it does more than anyone can follow"));
                    }
                }
                Kind::Want => self.want(wire::value(&body)?)?,
                _ => return Err(LinkError::Foreign("a station does not send that")),
            }
        }
    }

    fn want(&self, wanted: Wanted) -> Result<(), LinkError> {
        let mut outbox = locked(&self.outbox);
        if outbox.wanted.len() >= MOST_WANTED {
            return Err(LinkError::Foreign("it wants more than it can take"));
        }
        outbox.wanted.push_back(wanted);
        drop(outbox);
        self.waiting.notify_one();
        Ok(())
    }

    /// Waits for something to send; `None` once the session is closed.
    fn next_blocking(&self) -> Option<Next> {
        let mut outbox = locked(&self.outbox);
        loop {
            if outbox.closed {
                return None;
            }
            if let Some(state) = outbox.state.take() {
                return Some(Next::State(state));
            }
            if let Some(list) = outbox.list.take() {
                return Some(Next::List(list));
            }
            if let Some(wanted) = outbox.wanted.pop_front() {
                let offered = outbox.offered.get(wanted.number as usize);
                // Of a list since replaced it will ask again.
                match offered.filter(|file| file.head.stamp == wanted.stamp) {
                    Some(offered) => return Some(Next::Piece(wanted, offered.clone())),
                    None => continue,
                }
            }
            outbox = self
                .waiting
                .wait(outbox)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn send(&self) -> Result<(), LinkError> {
        let mut out = &self.stream;
        let mut sent = Arc::new(Vec::new());
        let mut reading = None;
        while let Some(next) = self.next_blocking() {
            match next {
                Next::State(state) => {
                    if state.len() > TO_STATION {
                        return Err(LinkError::Foreign("the state is too long for a station"));
                    }
                    let change = change::between(&sent, &state);
                    wire::write(&mut out, Kind::State, &[&change])?;
                    sent = state;
                }
                Next::List(list) => wire::write_value(&mut out, Kind::Files, &list)?,
                Next::Piece(wanted, offered) => {
                    let piece = piece(&mut reading, &offered, wanted.place);
                    let piece = piece.unwrap_or_else(|error| {
                        warn!(%error, "a file for a glass panel is not sent");
                        Vec::new()
                    });
                    let (number, place) = (wanted.number.to_le_bytes(), wanted.place.to_le_bytes());
                    wire::write(&mut out, Kind::Piece, &[&number, &place, &piece])?;
                }
            }
        }
        Ok(())
    }
}

/// Whether a station that calls `from` an address is on the computer it has called `at`. A
/// computer that calls itself does so from the address it calls, whichever of its own that is.
fn is_near(from: IpAddr, at: IpAddr) -> bool {
    from == at
}

/// A piece of `offered`, which is kept open for the next.
fn piece(
    reading: &mut Option<Reading>,
    offered: &Offered,
    place: u64,
) -> Result<Vec<u8>, LinkError> {
    let mut file = match reading.take().filter(|file| file.is_of(&offered.head)) {
        Some(file) => file,
        None => Reading::begin(offered)?,
    };
    let piece = file.piece(place)?;
    *reading = Some(file);
    Ok(piece)
}

#[cfg(test)]
mod tests;
