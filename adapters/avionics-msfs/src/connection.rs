// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The connection with the simulator, whether that runs or not.

use std::net::SocketAddr;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use crate::line::{Broken, Line, call_blocking};
use crate::wire::{Message, Order};

/// A simulator that is not there is called again after this long.
const AGAIN: Duration = Duration::from_secs(1);

/// What is heard of the simulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// Nothing, or it is not there.
    Nothing,
    /// One of its messages.
    Message(Message),
    /// It has ended, or the connection has. It is called again.
    Gone,
}

/// The connection with the simulator, or the attempts to have one.
#[derive(Debug)]
pub struct Connection {
    address: SocketAddr,
    /// What is sent first over every connection.
    greeting: Vec<Order>,
    line: Option<Line>,
    /// A call that has not been answered. It is made beside everything else, as a computer
    /// may take a second to say that nobody listens.
    call: Option<JoinHandle<Result<Line, Broken>>>,
    called: Option<Instant>,
    /// The user knows that it is not there.
    told: bool,
    /// It has gone, and that has not been said yet.
    has_gone: bool,
}

impl Connection {
    /// Calls the simulator at `address`, now and whenever it has gone, and sends the `greeting` first:
    /// [`Order::open`], and what asks for all that is wanted.
    ///
    /// # Errors
    ///
    /// [`Broken::Elsewhere`] when `address` is not on this computer.
    pub fn at(address: SocketAddr, greeting: Vec<Order>) -> Result<Self, Broken> {
        if !address.ip().is_loopback() {
            return Err(Broken::Elsewhere { address });
        }
        Ok(Self {
            address,
            greeting,
            line: None,
            call: None,
            called: None,
            told: false,
            has_gone: false,
        })
    }

    /// Calls the simulator, and waits with `patience` for the answer.
    fn call_blocking(&mut self, patience: Duration) {
        let due = self.called.is_none_or(|called| called.elapsed() >= AGAIN);
        if self.call.is_none() && due {
            let (address, greeting) = (self.address, self.greeting.clone());
            self.called = Some(Instant::now());
            self.call = Some(std::thread::spawn(move || {
                call_blocking(address, &greeting)
            }));
        }
        std::thread::sleep(patience);
        let Some(call) = self.call.take_if(|call| call.is_finished()) else {
            return;
        };
        match call.join() {
            Ok(Ok(line)) => {
                info!(address = %self.address, "connected to the simulator");
                self.line = Some(line);
                self.told = false;
            }
            Ok(Err(error)) if !self.told => {
                let error = &error as &dyn std::error::Error;
                info!(address = %self.address, error, "waiting for the simulator");
                self.told = true;
            }
            _ => {}
        }
    }

    /// Ends the connection if that is what came of using it.
    fn ended<T>(&mut self, used: Result<T, Broken>) -> Option<T> {
        used.map_err(|error| {
            let error = &error as &dyn std::error::Error;
            warn!(error, "the simulator is gone; it is waited for");
            self.line = None;
            self.has_gone = true;
            self.called = Some(Instant::now());
        })
        .ok()
    }

    /// The next that is heard, waiting for it with `patience` at most. Without any it only looks.
    pub fn next_blocking(&mut self, patience: Duration) -> Heard {
        let Some(line) = &mut self.line else {
            if std::mem::take(&mut self.has_gone) {
                return Heard::Gone;
            }
            self.call_blocking(patience);
            return Heard::Nothing;
        };
        let message = line.next_blocking(patience);
        match self.ended(message) {
            Some(Some(message)) => Heard::Message(message),
            Some(None) => Heard::Nothing,
            None => {
                self.has_gone = false;
                Heard::Gone
            }
        }
    }

    /// Sends the `orders`, if the simulator is there, and waits with `patience` at most for it to take
    /// them. Tells whether they were sent; nothing is kept for later. A simulator that does not
    /// take them in that time has gone.
    pub fn send_blocking(&mut self, orders: &[Order], patience: Duration) -> bool {
        let line = self.line.as_mut();
        let sent = line.map(|line| line.send_blocking(orders, patience));
        sent.and_then(|sent| self.ended(sent)).is_some()
    }
}
