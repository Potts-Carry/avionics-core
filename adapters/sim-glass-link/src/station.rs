// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The end that shows the avionics.

mod inbox;

use std::io::{self, ErrorKind, Read as _};
use std::marker::PhantomData;
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use glass_pairing::Token;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::LinkError;
use crate::files::{Fetched, Shelf};
use crate::greeting::{self, Greeting, Purpose};
use crate::pass::Pass;
use crate::protocol::Protocol;
use crate::wire::{self, Kind};
use inbox::Inbox;

/// Without anything else to say, a station says this often that it is there.
const STILL_HERE: Duration = Duration::from_secs(1);
/// A host sends a state many times a second; one this quiet is gone.
const QUIET: Duration = Duration::from_secs(6);
/// The least time to wait for an answer: waiting for none at all is no timeout.
const MOMENT: Duration = Duration::from_millis(1);

/// What waits to be sent to the host.
pub(crate) type Outgoing = (Kind, Vec<u8>);

/// A panel beside a host, showing states `S` and sending actions `A`.
#[derive(Debug)]
pub struct Station<S, A> {
    host: String,
    address: SocketAddr,
    token: Token,
    stream: TcpStream,
    inbox: Arc<Inbox<S>>,
    send: Option<Sender<Outgoing>>,
    threads: Vec<JoinHandle<()>>,
    actions: PhantomData<fn(A)>,
}

/// Connects to `address`, which has `patience` to take the connection.
pub(crate) fn call(address: SocketAddr, patience: Duration) -> Result<TcpStream, LinkError> {
    TcpStream::connect_timeout(&address, patience)
        .map_err(|source| LinkError::Connect { address, source })
}

/// Greets the host on `stream`, which has `patience` to answer, and returns what it answers.
pub(crate) fn greet(
    stream: &mut TcpStream,
    patience: Duration,
    hello: &Greeting,
) -> Result<Greeting, LinkError> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(patience.max(MOMENT)))?;
    stream.set_write_timeout(Some(QUIET))?;
    let welcome = answer(stream, hello)?;
    stream.set_read_timeout(Some(QUIET))?;
    Ok(welcome)
}

/// Says `hello` on `stream` and returns what the host answers. A host that is only slow makes
/// this fail as a broken connection does, and not as one of an older version.
pub(crate) fn answer(stream: &mut TcpStream, hello: &Greeting) -> Result<Greeting, LinkError> {
    let mut first = [0_u8; 1];
    wire::write(stream, Kind::Hello, &[&hello.bytes()])
        .and_then(|()| stream.read_exact(&mut first))
        .map_err(unanswered)?;
    let mut all = first.as_slice().chain(stream);
    let body = wire::read_body(&mut all, Kind::Welcome, greeting::LONGEST)?;
    let welcome = Greeting::read(&body)?;
    if welcome.purpose != Purpose::Has {
        return Err(LinkError::Foreign("a station greets a station"));
    }
    Ok(welcome)
}

/// Why not one byte of an answer came.
fn unanswered(why: io::Error) -> LinkError {
    match why.kind() {
        ErrorKind::UnexpectedEof
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::BrokenPipe => LinkError::HungUp,
        _ => LinkError::Broken(why),
    }
}

impl<S: DeserializeOwned + Send + 'static, A: Serialize> Station<S, A> {
    /// Connects to the host at `address`, which has `patience` to take the connection and answer, and
    /// is let in with `pass`.
    ///
    /// # Errors
    ///
    /// When nobody answers, or it is no host of the panel of `protocol` or of an older
    /// version, or takes no more stations, or does not let this one in with its pass, or the name of the panel does not fit in a greeting.
    pub fn connect_blocking(
        address: SocketAddr,
        protocol: Protocol,
        pass: &Pass,
        patience: Duration,
    ) -> Result<Self, LinkError> {
        let hello = Greeting::shows(protocol, pass)?;
        let began = Instant::now();
        let mut stream = call(address, patience)?;
        let left = patience.saturating_sub(began.elapsed());
        let welcome = greet(&mut stream, left, &hello)?;
        protocol.check(&welcome.panel)?;
        let token = welcome.admitted()?;
        let host = welcome.host_name()?;
        let (send, outgoing) = channel::<Outgoing>();
        let inbox = Arc::new(Inbox::new(send.clone()));
        let (reading, filling) = (stream.try_clone()?, Arc::clone(&inbox));
        let reader = std::thread::Builder::new()
            .name("glass link reader".to_owned())
            .spawn(move || filling.fill_from(reading))
            .map_err(LinkError::Thread)?;
        let writing = stream.try_clone()?;
        let writer = std::thread::Builder::new()
            .name("glass link writer".to_owned())
            .spawn(move || {
                let mut out = &writing;
                loop {
                    let (kind, body) = match outgoing.recv_timeout(STILL_HERE) {
                        Ok(message) => message,
                        Err(RecvTimeoutError::Timeout) => (Kind::Here, Vec::new()),
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if wire::write(&mut out, kind, &[&body]).is_err() {
                        break;
                    }
                }
                // The reader finds out, and says so to whoever asks.
                writing.shutdown(Shutdown::Both).ok();
            });
        let station = Self {
            host,
            address,
            token,
            stream,
            inbox,
            send: Some(send),
            threads: vec![reader],
            actions: PhantomData,
        };
        // Without a writer the station is dropped here, which ends the reader too.
        let writer = writer.map_err(LinkError::Thread)?;
        Ok(station.with(writer))
    }

    fn with(mut self, thread: JoinHandle<()>) -> Self {
        self.threads.push(thread);
        self
    }

    /// Sends what the crew did.
    ///
    /// # Errors
    ///
    /// When it cannot be written. That the host is gone is no error here, but
    /// [`ended`](Self::ended) then says so.
    pub fn send(&self, action: &A) -> Result<(), LinkError> {
        let body = postcard::to_stdvec(action).map_err(LinkError::Write)?;
        if let Some(send) = &self.send {
            send.send((Kind::Action, body)).ok();
        }
        Ok(())
    }
}

impl<S, A> Station<S, A> {
    /// What the host calls itself.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// What lets this station in again, as long as the host runs. It belongs in no log.
    #[must_use]
    pub const fn token(&self) -> &Token {
        &self.token
    }

    /// Where the host is.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// The newest state, if one has come since this was last asked.
    #[must_use]
    pub fn latest(&self) -> Option<S> {
        self.inbox.latest()
    }

    /// The next state, waiting up to `patience` for it.
    #[must_use]
    pub fn latest_blocking(&self, patience: Duration) -> Option<S> {
        self.inbox.latest_blocking(patience)
    }

    /// Has `bell` called whenever a state has come and when the link has ended, for whoever has
    /// more than this station to wait for. It is called on the thread that reads, which goes on
    /// only when it returns.
    pub fn ring_with(&self, bell: impl Fn() + Send + 'static) {
        self.inbox.ring_with(bell);
    }

    /// Why the link ended, once it has.
    #[must_use]
    pub fn ended(&self) -> Option<Arc<LinkError>> {
        self.inbox.ended()
    }

    /// Fetches the files called `names` into `folder`, those the host offers and that are
    /// not there yet. One that changes at the host is fetched again.
    ///
    /// # Errors
    ///
    /// When there is no such folder and it cannot be made.
    pub fn fetch(&self, folder: PathBuf, names: Vec<String>) -> Result<(), LinkError> {
        self.inbox.keep_files_on(Shelf::new(folder, names)?);
        Ok(())
    }

    /// How far the fetching is.
    #[must_use]
    pub fn fetched(&self) -> Fetched {
        self.inbox.fetched()
    }
}

impl<S, A> Drop for Station<S, A> {
    fn drop(&mut self) {
        self.stream.shutdown(Shutdown::Both).ok();
        self.send = None;
        self.inbox.hang_up();
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                tracing::warn!("a thread of the glass link had stopped by itself");
            }
        }
    }
}
