// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One connection with a simulator, from the first order to the last.

use std::collections::{BTreeSet, VecDeque};
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

use crate::error::WireError;
use crate::wire::{Inbox, Message, Order};

#[cfg(test)]
mod tests;

/// A simulator that does not answer a call for so long, or does not take the greeting, is not there.
const STUCK: Duration = Duration::from_secs(1);
/// The shortest wait that the computer knows. None at all is refused as a time.
const SHORTEST: Duration = Duration::from_millis(1);
/// As the program ends, the simulator has this long to take the last orders.
const FAREWELL: Duration = Duration::from_millis(300);
/// The orders remembered at least, to tell which one the simulator could not follow.
const REMEMBERED: usize = 256;

/// Why a connection has ended.
#[derive(Debug, thiserror::Error)]
pub enum Broken {
    /// The simulator says that it is being closed, or has ended the connection.
    #[error("the simulator has been closed")]
    Closed,
    /// The connection was lost, or never came about.
    #[error("the connection was lost")]
    Lost(#[from] std::io::Error),
    /// The simulator is to be on this computer: nothing here speaks to the network.
    #[error("{address} is not on this computer")]
    Elsewhere {
        /// Where it was to be.
        address: SocketAddr,
    },
    /// Something else than the simulator answers.
    #[error("something else than the simulator answers there")]
    Stranger(#[from] WireError),
}

/// A connection.
#[derive(Debug)]
pub struct Line {
    socket: TcpStream,
    inbox: Inbox,
    buffer: Vec<u8>,
    sequence: u32,
    /// The last orders, by their running numbers.
    sent: VecDeque<(u32, String)>,
    /// How many of them are kept: all of the greeting at least, as the answers to it come behind it.
    remembered: usize,
    /// What the simulator has refused, which the log tells once.
    refused: BTreeSet<String>,
    /// It has ended, so there is nobody to say farewell to.
    has_ended: bool,
}

/// Calls the simulator at `address`, and sends the `greeting`: [`Order::open`], and what asks for all
/// that is wanted.
///
/// # Errors
///
/// When nobody answers there, or `address` is not on this computer.
pub fn call_blocking(address: SocketAddr, greeting: &[Order]) -> Result<Line, Broken> {
    if !address.ip().is_loopback() {
        return Err(Broken::Elsewhere { address });
    }
    let socket = TcpStream::connect_timeout(&address, STUCK)?;
    socket.set_nodelay(true)?;
    let mut line = Line {
        socket,
        inbox: Inbox::default(),
        buffer: vec![0; 1 << 16],
        sequence: 0,
        sent: VecDeque::new(),
        remembered: greeting.len().max(REMEMBERED),
        refused: BTreeSet::new(),
        has_ended: false,
    };
    line.send_blocking(greeting, STUCK)?;
    Ok(line)
}

impl Line {
    /// The next message, waiting for it with `patience` at most. Without any it only looks whether one is
    /// there.
    ///
    /// # Errors
    ///
    /// When the connection has ended. It is not used again then.
    pub fn next_blocking(&mut self, patience: Duration) -> Result<Option<Message>, Broken> {
        let next = self.hear_blocking(patience);
        self.has_ended |= next.is_err();
        next
    }

    fn hear_blocking(&mut self, patience: Duration) -> Result<Option<Message>, Broken> {
        let began = Instant::now();
        let mut has_looked = false;
        loop {
            if let Some(message) = self.inbox.next_message()? {
                return self.take(message).map(Some);
            }
            let left = patience.saturating_sub(began.elapsed());
            if (has_looked && left.is_zero()) || !self.receive_blocking(left)? {
                return Ok(None);
            }
            has_looked = true;
        }
    }

    /// Whether anything came within `patience`.
    fn receive_blocking(&mut self, patience: Duration) -> Result<bool, Broken> {
        // A wait of nothing at all is refused as a time.
        self.socket.set_nonblocking(patience.is_zero())?;
        if !patience.is_zero() {
            self.socket.set_read_timeout(Some(patience))?;
        }
        let read = self.socket.read(&mut self.buffer);
        self.socket.set_nonblocking(false)?;
        match read {
            Ok(0) => Err(Broken::Closed),
            Ok(length) => {
                let bytes = self.buffer.get(..length).unwrap_or_default();
                self.inbox.receive(bytes);
                Ok(true)
            }
            Err(error) if waits(error.kind()) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    /// Tells the log of `message`.
    fn take(&mut self, message: Message) -> Result<Message, Broken> {
        match &message {
            Message::Quit => return Err(Broken::Closed),
            Message::Open { name, version } => {
                let version = version.map(|part| part.to_string()).join(".");
                info!(name, version, "the simulator has let the flight deck in");
            }
            Message::Refused { reason, sequence } => self.complain(*reason, *sequence),
            _ => {}
        }
        Ok(message)
    }

    fn complain(&mut self, reason: u32, sequence: u32) {
        let order = self.sent.iter().find(|(number, _)| *number == sequence);
        let about = order.map_or("an order", |(_, about)| about);
        if self.refused.insert(about.to_owned()) {
            warn!(reason, about, "the simulator could not follow an order");
        }
    }

    /// Sends the `orders`, the first of them first, and waits with `patience` at most for the simulator
    /// to take them. It mostly takes them at once.
    ///
    /// # Errors
    ///
    /// When the simulator does not take them. The connection is not used again then, as half an
    /// order may have gone.
    pub fn send_blocking(&mut self, orders: &[Order], patience: Duration) -> Result<(), Broken> {
        let mut packets = Vec::new();
        for order in orders {
            debug!(about = order.about(), "sent");
            packets.extend(order.packet(self.sequence));
            if self.sent.len() >= self.remembered {
                self.sent.pop_front();
            }
            let order = (self.sequence, order.about().to_owned());
            self.sent.push_back(order);
            self.sequence = self.sequence.wrapping_add(1);
        }
        let sent = self.write_blocking(&packets, patience.max(SHORTEST));
        self.has_ended |= sent.is_err();
        Ok(sent?)
    }

    /// Sends all the `bytes`. The time is that of all pieces together.
    fn write_blocking(&mut self, mut bytes: &[u8], patience: Duration) -> std::io::Result<()> {
        let began = Instant::now();
        while !bytes.is_empty() {
            let left = patience.saturating_sub(began.elapsed()).max(SHORTEST);
            self.socket.set_write_timeout(Some(left))?;
            let written = match self.socket.write(bytes) {
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                written => written?,
            };
            bytes = bytes.get(written..).unwrap_or_default();
            if written == 0 || (began.elapsed() >= patience && !bytes.is_empty()) {
                return Err(ErrorKind::TimedOut.into());
            }
        }
        Ok(())
    }
}

/// The last orders would be lost if the connection were closed with something in it that was
/// not read.
impl Drop for Line {
    fn drop(&mut self) {
        let until = Instant::now() + FAREWELL;
        if self.has_ended || self.socket.shutdown(Shutdown::Write).is_err() {
            return;
        }
        // The last wait may have been a longer one.
        if self.socket.set_read_timeout(Some(FAREWELL)).is_err() {
            return;
        }
        while Instant::now() < until {
            match self.socket.read(&mut self.buffer) {
                Ok(0) => return,
                Err(error) if !waits(error.kind()) => return,
                _ => {}
            }
        }
    }
}

const fn waits(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}
