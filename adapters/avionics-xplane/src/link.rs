// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The connection with X-Plane over UDP.

use std::collections::VecDeque;
use std::io::{Error, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

use crate::error::{LinkError, RecordError};
use crate::record::{Record, requests, silences};
use crate::standstill::Standstill;

/// The longest wait for a record.
pub const PATIENCE: Duration = Duration::from_millis(20);

/// Larger than any datagram, so that none is cut off here.
const DATAGRAM: usize = 65_536;
/// Requests sent at a time, a step apart. X-Plane loses some of more than it takes in a frame.
const AT_A_TIME: usize = 30;
/// X-Plane is asked again after this long without a record: it may have been started since.
const ASK_AGAIN: Duration = Duration::from_secs(2);
/// X-Plane's time goes on with its frames alone. While it draws none, as when it loads scenery
/// or the computer is busy, the simulation stands still, and no sensor has failed. This is how
/// long a silence is taken for that.
const STANDS_STILL: Duration = Duration::from_secs(5);
/// A silence as short as this is only a late frame.
const LATE: Duration = Duration::from_millis(700);

/// What came from X-Plane.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// Nothing of use.
    Nothing,
    /// It stands still, and has no record to tell of that.
    Paused,
    /// A record.
    Record(Record),
}

/// The connection with one X-Plane.
#[derive(Debug)]
pub struct Link {
    socket: UdpSocket,
    xplane: SocketAddr,
    buffer: Vec<u8>,
    /// Requests that are still to be sent.
    asking: VecDeque<Vec<u8>>,
    /// When X-Plane was asked last.
    asked: Option<Instant>,
    standstill: Standstill,
    /// When the last record came.
    heard: Option<Instant>,
    /// The user has been told that X-Plane does not take what is sent.
    told: bool,
}

impl Link {
    /// Begins to listen for X-Plane, which may be started later.
    ///
    /// # Errors
    ///
    /// When there is no way to X-Plane.
    pub fn open(xplane: SocketAddr) -> Result<Self, LinkError> {
        let failed = |source| LinkError::Connect {
            address: xplane,
            source,
        };
        // Nobody but this computer needs to reach it, unless X-Plane is on another.
        let own = match xplane.ip() {
            ip if ip.is_loopback() => ip,
            IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
            IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
        };
        let socket = UdpSocket::bind((own, 0)).map_err(failed)?;
        socket.set_read_timeout(Some(PATIENCE)).map_err(failed)?;
        info!(address = %xplane, "asking X-Plane for its datarefs");
        Ok(Self {
            socket,
            xplane,
            buffer: vec![0; DATAGRAM],
            asking: VecDeque::new(),
            asked: None,
            standstill: Standstill::default(),
            heard: None,
            told: false,
        })
    }

    /// Sends some of what is still to be asked, and asks for everything again if X-Plane has
    /// been silent for long.
    fn ask(&mut self, now: Instant, deaf: bool) {
        let since = self.asked.map(|asked| now.saturating_duration_since(asked));
        if deaf && self.asking.is_empty() && since.is_none_or(|since| since >= ASK_AGAIN) {
            self.asking = requests().into();
            self.asked = Some(now);
        }
        let some = self.asking.len().min(AT_A_TIME);
        let some: Vec<Vec<u8>> = self.asking.drain(..some).collect();
        self.send(&some);
    }

    fn send(&mut self, datagrams: &[Vec<u8>]) {
        for datagram in datagrams {
            match self.socket.send_to(datagram, self.xplane) {
                Ok(_) => self.told = false,
                // It is all said again before long.
                Err(error) if !self.told => {
                    warn!(%error, "X-Plane cannot be reached");
                    self.told = true;
                }
                Err(_) => {}
            }
        }
    }

    /// The newest record, waiting [`PATIENCE`] for one. Those that a busy computer left
    /// waiting are passed over.
    fn record_blocking(&mut self, now: Instant) -> Result<Option<Record>, LinkError> {
        let mut newest = self.next(now, false)?;
        while newest.is_some() {
            match self.next(now, true)? {
                None => break,
                newer => newest = newer,
            }
        }
        Ok(newest)
    }

    /// The next record, or none if none comes, or something else does.
    fn next(&mut self, now: Instant, at_once: bool) -> Result<Option<Record>, LinkError> {
        let set = self.socket.set_nonblocking(at_once);
        set.map_err(LinkError::Receive)?;
        let (length, from) = match self.socket.recv_from(&mut self.buffer) {
            Ok(received) => received,
            // Windows tells the receiver that nobody took what was sent.
            Err(error) if passes(&error) => return Ok(None),
            Err(error) => return Err(LinkError::Receive(error)),
        };
        // X-Plane answers from another port than it listens at.
        if from.ip() != self.xplane.ip() {
            return Ok(None);
        }
        let datagram = self.buffer.get(..length).unwrap_or_default();
        match Record::read(datagram) {
            Ok(record) => Ok(Some(record)),
            Err(RecordError::Incomplete { missing }) => {
                self.ask_for(now, &missing);
                Ok(None)
            }
            Err(error) => {
                debug!(%error, "X-Plane sends something else");
                Ok(None)
            }
        }
    }

    /// Asks again for what never came, once those that are on their way have had their time.
    fn ask_for(&mut self, now: Instant, missing: &[usize]) {
        let since = self.asked.map(|asked| now.saturating_duration_since(asked));
        let waited = since.is_some_and(|since| since >= ASK_AGAIN);
        if self.asking.is_empty() && waited {
            let numbered = requests().into_iter().enumerate();
            self.asking = numbered
                .filter(|(index, _)| missing.contains(index))
                .map(|(_, request)| request)
                .collect();
            self.asked = Some(now);
        }
    }

    /// Waits for what comes next, for [`PATIENCE`] at most. It is `now` as this begins. `deaf`
    /// is whether nothing of use has come for longer than a frame may take.
    ///
    /// # Errors
    ///
    /// When nothing can be received any more.
    pub fn next_blocking(&mut self, now: Instant, deaf: bool) -> Result<Heard, LinkError> {
        self.ask(now, deaf);
        let Some(record) = self.record_blocking(now)? else {
            let silence = self.heard.map(|heard| now.saturating_duration_since(heard));
            let stands = silence.is_some_and(|silence| silence > LATE && silence < STANDS_STILL);
            return Ok(if stands {
                Heard::Paused
            } else {
                Heard::Nothing
            });
        };
        self.heard = Some(now);
        Ok(self.standstill.hear(record, deaf))
    }
}

/// X-Plane is told that nobody listens any more.
impl Drop for Link {
    fn drop(&mut self) {
        for some in silences().chunks(AT_A_TIME) {
            self.send(some);
            std::thread::sleep(PATIENCE);
        }
    }
}

/// Whether receiving goes on after `error`.
fn passes(error: &Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::WouldBlock
            | ErrorKind::TimedOut
            | ErrorKind::Interrupted
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionRefused
    )
}

#[cfg(test)]
mod tests;
