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

/// The longest wait for a message.
pub const PATIENCE: Duration = Duration::from_millis(20);

/// A simulator that does not take an order for so long is gone.
const STUCK: Duration = Duration::from_secs(1);
/// As the program ends, the simulator has this long to take the last orders.
const FAREWELL: Duration = Duration::from_millis(300);
/// The orders remembered, to tell which one the simulator could not follow.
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
    /// What the simulator has refused, which the log tells once.
    refused: BTreeSet<String>,
}

/// Calls the simulator at `address`, and sends the `greeting`: [`Order::open`], and what asks for all
/// that is wanted.
///
/// # Errors
///
/// When nobody answers there.
pub fn call_blocking(address: SocketAddr, greeting: &[Order]) -> Result<Line, Broken> {
    let socket = TcpStream::connect_timeout(&address, STUCK)?;
    socket.set_nodelay(true)?;
    socket.set_read_timeout(Some(PATIENCE))?;
    socket.set_write_timeout(Some(STUCK))?;
    let mut line = Line {
        socket,
        inbox: Inbox::default(),
        buffer: vec![0; 1 << 16],
        sequence: 0,
        sent: VecDeque::new(),
        refused: BTreeSet::new(),
    };
    line.send_blocking(greeting)?;
    Ok(line)
}

impl Line {
    /// The next message, waiting [`PATIENCE`] for it.
    ///
    /// # Errors
    ///
    /// When the connection has ended. It is not used again then.
    pub fn next_blocking(&mut self) -> Result<Option<Message>, Broken> {
        let until = Instant::now() + PATIENCE;
        loop {
            if let Some(message) = self.inbox.next_message()? {
                return self.take(message).map(Some);
            }
            if Instant::now() >= until || !self.receive_blocking()? {
                return Ok(None);
            }
        }
    }

    /// Whether anything came.
    fn receive_blocking(&mut self) -> Result<bool, Broken> {
        match self.socket.read(&mut self.buffer) {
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

    /// Sends the `orders`, the first of them first.
    ///
    /// # Errors
    ///
    /// When the simulator does not take them. The connection is not used again then.
    pub fn send_blocking(&mut self, orders: &[Order]) -> Result<(), Broken> {
        let mut packets = Vec::new();
        for order in orders {
            debug!(about = order.about(), "sent");
            packets.extend(order.packet(self.sequence));
            if self.sent.len() >= REMEMBERED {
                self.sent.pop_front();
            }
            let order = (self.sequence, order.about().to_owned());
            self.sent.push_back(order);
            self.sequence = self.sequence.wrapping_add(1);
        }
        self.socket.write_all(&packets)?;
        Ok(())
    }
}

/// The last orders would be lost if the connection were closed with something in it that was
/// not read.
impl Drop for Line {
    fn drop(&mut self) {
        let until = Instant::now() + FAREWELL;
        if self.socket.shutdown(Shutdown::Write).is_err() {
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
