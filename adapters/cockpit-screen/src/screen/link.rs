// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One link to the deck, from the call to its end.

use std::io::{ErrorKind, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

use cockpit_link::{
    CockpitGreeting, DeckGreeting, End, Fault, FromCockpit, FromDeck, LONGEST_BODY, Offer, Reason,
    Versions,
};

use super::standing::Standing;
use super::{Offered, Order, Ready, Shared};
use crate::canvas::{Brought, Canvas};
use crate::{CockpitError, Image, locked, message};

/// How long the screen waits for the deck before it looks whether it is to end. The simulator
/// waits this long at most when it ends.
const PATIENCE: Duration = Duration::from_millis(500);
/// The time between two signs of life.
const HERE: Duration = Duration::from_millis(500);
/// A deck that does not answer a call or sends nothing for this long is gone, and is called again.
const QUIET: Duration = Duration::from_secs(10);

/// What a link is made with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Link<'a> {
    pub(super) address: SocketAddr,
    pub(super) greeting: &'a CockpitGreeting,
    pub(super) shared: &'a Shared,
    /// Where the thread that reads puts what is to be answered.
    pub(super) reply: &'a Sender<Order>,
}

impl Link<'_> {
    /// Calls the deck and shows what it sends; `Ok` when the screen is to end.
    pub(super) fn hold(
        &self,
        orders: &Receiver<Order>,
        standing: &mut Standing,
    ) -> Result<(), CockpitError> {
        let mut stream = TcpStream::connect_timeout(&self.address, PATIENCE)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(PATIENCE))?;
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.write_all(self.greeting.packet(Versions::OURS).as_bytes())?;
        if !answered(&stream, orders, standing)? {
            return Ok(());
        }
        greeted(&stream)?;
        stream.set_read_timeout(Some(QUIET))?;
        self.shared.links.fetch_add(1, Ordering::Relaxed);
        self.shared.linked.store(true, Ordering::Relaxed);
        let over = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let watching = std::thread::Builder::new()
                .name("cockpit pictures".to_owned())
                .spawn_scoped(scope, || {
                    let ended = self.watch(&stream);
                    over.store(true, Ordering::Relaxed);
                    ended
                })
                .map_err(CockpitError::Thread)?;
            let told = tell(&stream, orders, standing, &over);
            stream.shutdown(Shutdown::Both).ok();
            let watched = watching.join().unwrap_or(Ok(()));
            match told {
                Ok(true) => Ok(()),
                // Why the deck has gone says more than that nothing can be told to it.
                Ok(false) => watched,
                Err(error) => Err(match watched {
                    Err(closed @ CockpitError::Closed(_)) => closed,
                    _ => error,
                }),
            }
        })
    }

    /// Hands over the pictures that come, until the link ends.
    fn watch(&self, mut stream: &TcpStream) -> Result<(), CockpitError> {
        const NONE: Fault = Fault::Wrong("a picture comes to a place that has none");
        let mut canvas = self.greeting.size.map(Canvas::new);
        let mut next = Image::default();
        // How many textures there are, and the picture that is there if it is in one of them.
        let (mut textures, mut lent) = (0, None);
        let mut body = [0; LONGEST_BODY];
        loop {
            let (head, fields) = message::next(&mut stream, End::Deck, &mut body)?;
            let Some(message) = FromDeck::read(&head, fields)? else {
                message::pass_over(&mut stream, head.rest())?;
                continue;
            };
            match message {
                FromDeck::Picture(picture) => {
                    let canvas = canvas.as_mut().ok_or(NONE)?;
                    match canvas.take(&picture, &mut stream)? {
                        Brought::Part => {}
                        Brought::Whole(number) => {
                            lent = None;
                            next.become_copy(number, canvas.size(), canvas.rgba());
                            let now = Instant::now();
                            next.came = Some(now);
                            next = self.shared.handover.put(next, now);
                        }
                        Brought::Lacks => self.answer(FromCockpit::WantsWhole),
                    }
                }
                FromDeck::Same(number) | FromDeck::Paused(number) => {
                    let in_memory = || canvas.as_ref().is_some_and(|canvas| canvas.is(number));
                    // One that was passed over is not on the screen.
                    if lent.map_or_else(in_memory, |lent| lent == number) {
                        self.shared.handover.vouch(Instant::now());
                    }
                }
                FromDeck::Dark => self.shared.handover.darken(),
                FromDeck::Offer(offer) => textures = self.offered(offer),
                FromDeck::Ready { texture, number } => {
                    if usize::from(texture) >= textures {
                        return Err(Fault::Wrong("a picture is in no texture of ours").into());
                    }
                    locked(&self.shared.came).add(Ready { texture, number })?;
                    self.shared.handover.lend(Instant::now());
                    lent = Some(number);
                }
                FromDeck::Closing(reason) => return Err(CockpitError::Closed(reason)),
            }
        }
    }

    /// Passes textures on, if somebody here can open them, and says how many there are.
    fn offered(&self, offer: Offer) -> usize {
        if !self.shared.can_open.load(Ordering::Relaxed) || self.greeting.size.is_none() {
            self.answer(FromCockpit::Opened(false));
            return 0;
        }
        let textures = offer.textures.len();
        let link = self.shared.links.load(Ordering::Relaxed);
        locked(&self.shared.came).offer = Some(Offered { link, offer });
        textures
    }

    fn answer(&self, message: FromCockpit) {
        self.reply.send(Order::Tell(message)).ok();
    }
}

/// Reads the answer of the deck. One that has nothing for our place closes the link itself, and
/// says why.
fn greeted(mut stream: &TcpStream) -> Result<(), CockpitError> {
    let opening = message::opening(&mut stream)?;
    opening.agree(Versions::OURS)?;
    let mut body = [0; LONGEST_BODY];
    let body = message::filled(&mut stream, opening.length(), &mut body)?;
    DeckGreeting::read(body)?;
    Ok(())
}

/// Waits until the deck answers the call: on a busy computer that may take it a while, and another
/// call would only be one more for it to answer. `false` when the screen is to end.
fn answered(
    stream: &TcpStream,
    orders: &Receiver<Order>,
    standing: &mut Standing,
) -> Result<bool, CockpitError> {
    let called = Instant::now();
    loop {
        match stream.peek(&mut [0]) {
            Ok(_) => return Ok(true),
            Err(error) if !waits(error.kind()) || called.elapsed() >= QUIET => {
                return Err(error.into());
            }
            Err(_) => {}
        }
        loop {
            match orders.try_recv() {
                Ok(Order::Tell(message)) => standing.note(message),
                Err(TryRecvError::Empty) => break,
                Ok(Order::Stop) | Err(TryRecvError::Disconnected) => return Ok(false),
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

/// Passes on what is to be told; `true` when the screen is to end, `false` when the link is over.
fn tell(
    mut stream: &TcpStream,
    orders: &Receiver<Order>,
    standing: &mut Standing,
    over: &AtomicBool,
) -> Result<bool, CockpitError> {
    for message in standing.all() {
        stream.write_all(message.packet().as_bytes())?;
    }
    while !over.load(Ordering::Relaxed) {
        let message = match orders.recv_timeout(HERE) {
            Ok(Order::Tell(message)) => {
                standing.note(message);
                message
            }
            Err(RecvTimeoutError::Timeout) => FromCockpit::Here,
            Ok(Order::Stop) | Err(RecvTimeoutError::Disconnected) => {
                let farewell = FromCockpit::Closing(Reason::Ends).packet();
                stream.write_all(farewell.as_bytes()).ok();
                return Ok(true);
            }
        };
        stream.write_all(message.packet().as_bytes())?;
    }
    Ok(false)
}
