// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The connection with X-Plane over UDP.

use std::collections::VecDeque;
use std::io::{Error, ErrorKind};
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

use crate::error::{LinkError, RecordError};
use crate::installation::Installation;
use crate::record::{MOST, Record, requests, silences};

/// The longest wait for a record.
pub const PATIENCE: Duration = Duration::from_millis(20);

/// Larger than any datagram, so that none is cut off here.
const DATAGRAM: usize = 65_536;
/// Requests sent at a time, a step apart. X-Plane loses some of more than it takes in a frame.
const AT_A_TIME: usize = 30;
/// X-Plane is asked again after this long without a record: it may have been started since.
const ASK_AGAIN: Duration = Duration::from_secs(2);
/// After this long without a record X-Plane may have forgotten who asked.
const DEAF: Duration = Duration::from_secs(1);

/// The connection with one X-Plane.
#[derive(Debug)]
pub(crate) struct Link {
    socket: UdpSocket,
    xplane: SocketAddr,
    /// What is asked for goes by it.
    fitted: Installation,
    buffer: Vec<u8>,
    /// Requests that are still to be sent.
    asking: VecDeque<Vec<u8>>,
    /// When X-Plane was asked last.
    asked: Option<Instant>,
    /// When the last record came.
    heard: Option<Instant>,
    /// The user has been told that X-Plane does not take what is sent.
    told: bool,
}

impl Link {
    pub(crate) fn open(xplane: SocketAddr, fitted: Installation) -> Result<Self, LinkError> {
        let failed = |source| LinkError::Connect {
            address: xplane,
            source,
        };
        // Nobody but this computer reaches it.
        if !xplane.ip().is_loopback() {
            return Err(LinkError::Elsewhere { address: xplane });
        }
        let asked = requests(&fitted).len();
        if asked > MOST {
            return Err(LinkError::TooMuch { asked, most: MOST });
        }
        let socket = UdpSocket::bind((xplane.ip(), 0)).map_err(failed)?;
        socket.set_read_timeout(Some(PATIENCE)).map_err(failed)?;
        info!(address = %xplane, "asking X-Plane for its datarefs");
        Ok(Self {
            socket,
            xplane,
            fitted,
            buffer: vec![0; DATAGRAM],
            asking: VecDeque::new(),
            asked: None,
            heard: None,
            told: false,
        })
    }

    /// What is fitted in the aircraft.
    pub(crate) const fn fitted(&self) -> &Installation {
        &self.fitted
    }

    /// Sends some of what is still to be asked, and asks for everything again if X-Plane has
    /// sent no whole record for long.
    fn ask(&mut self, now: Instant, deaf: bool) {
        let since = self.asked.map(|asked| now.saturating_duration_since(asked));
        if deaf && self.asking.is_empty() && since.is_none_or(|since| since >= ASK_AGAIN) {
            self.asking = requests(&self.fitted).into();
            self.asked = Some(now);
        }
        let some = self.asking.len().min(AT_A_TIME);
        let some: Vec<Vec<u8>> = self.asking.drain(..some).collect();
        self.send(&some);
    }

    /// Sends `datagrams` once. What is lost is not said again.
    pub(crate) fn write(&mut self, datagrams: &[Vec<u8>]) {
        self.send(datagrams);
    }

    fn send(&mut self, datagrams: &[Vec<u8>]) {
        for datagram in datagrams {
            match self.socket.send_to(datagram, self.xplane) {
                Ok(_) => self.told = false,
                // What is asked for is asked for again before long.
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
    fn record_blocking(&mut self) -> Result<Option<Record>, LinkError> {
        let mut newest = self.next(false)?;
        while newest.is_some() {
            match self.next(true)? {
                None => break,
                newer => newest = newer,
            }
        }
        Ok(newest)
    }

    /// The next record, or none if none comes, or something else does.
    fn next(&mut self, at_once: bool) -> Result<Option<Record>, LinkError> {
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
        match Record::read(datagram, &self.fitted) {
            Ok(record) => Ok(Some(record)),
            // Some of the requests are still on their way, or were lost. Without a whole record
            // everything is asked for again.
            Err(RecordError::Incomplete { .. }) => Ok(None),
            Err(error) => {
                debug!(%error, "X-Plane sends something else");
                Ok(None)
            }
        }
    }

    /// The next record, if one comes within [`PATIENCE`]. It is `now` as this begins.
    pub(crate) fn next_blocking(&mut self, now: Instant) -> Result<Option<Record>, LinkError> {
        let since = self.heard.map(|heard| now.saturating_duration_since(heard));
        self.ask(now, since.is_none_or(|since| since >= DEAF));
        let record = self.record_blocking()?;
        if record.is_some() {
            self.heard = Some(now);
        }
        Ok(record)
    }
}

/// X-Plane is told that nobody listens any more.
impl Drop for Link {
    fn drop(&mut self) {
        for some in silences(&self.fitted).chunks(AT_A_TIME) {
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
