// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One link to the cockpit.

mod changes;
mod known;
mod lending;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::num::NonZeroU64;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Instant;

use cockpit_link::{
    CockpitGreeting, Device, End, Fault, FromCockpit, FromDeck, LONGEST_BODY, Offer, Picture,
    Reason,
};

use super::{Cockpit, QUIET};
use crate::{CockpitError, Stamp, locked, message};
use known::Known;
use lending::Lending;
pub use lending::Turn;

/// So many bytes of a picture are written at once. On a busy computer Windows takes more than twice as
/// long for a large picture if it is given all of it in one piece.
const PIECE: usize = 64 * 1_024;

/// What is said of the display next.
#[derive(Debug, Clone)]
pub(super) enum Next {
    Dark,
    Same,
    Paused,
    /// A picture by the number that the deck gives it.
    Picture(u64, Arc<Vec<u8>>),
}

/// What waits for the thread that writes. It is never more than the newest, but for pictures in
/// textures: the cockpit has to hear of each.
#[derive(Debug, Default)]
struct Outbox {
    offer: Option<Offer>,
    /// The deck's number of a picture and the texture it is in, all older than `next`.
    lent: VecDeque<(u64, u8)>,
    next: Option<Next>,
    /// The cockpit lacks the last picture or the one it builds on. What it gets next has to be whole.
    again: bool,
    closing: Option<Reason>,
    over: bool,
}

/// What the thread that writes does next.
#[derive(Debug)]
enum Job {
    Offer(Offer),
    Lent(u64, u8),
    /// A new picture. It is sent whole if the cockpit wants that.
    Picture {
        deck: u64,
        rgba: Arc<Vec<u8>>,
        is_whole: bool,
    },
    Dark,
    Same,
    Paused,
    Again,
    Close(Reason),
    Stop,
}

/// The last picture that was sent: its number in this link, the deck's, and its bytes unless it is in
/// a texture.
type Sent = Option<(NonZeroU64, u64, Option<Arc<Vec<u8>>>)>;

#[derive(Debug)]
pub(super) struct Viewer {
    stream: TcpStream,
    known: Mutex<Known>,
    lending: Mutex<Lending>,
    outbox: Mutex<Outbox>,
    posted: Condvar,
}

impl Viewer {
    pub(super) fn new(stream: TcpStream, greeting: &CockpitGreeting) -> Self {
        Self {
            stream,
            known: Mutex::new(Known::new(greeting)),
            lending: Mutex::default(),
            outbox: Mutex::default(),
            posted: Condvar::new(),
        }
    }

    pub(super) fn cockpit(&self) -> Cockpit {
        locked(&self.known).cockpit()
    }

    /// Whether a picture of so many bytes is of the size it wants.
    pub(super) fn takes(&self, bytes: usize) -> bool {
        let wants = self.cockpit().wants;
        wants.is_some_and(|size| size.map(usize::from).iter().product::<usize>() * 4 == bytes)
    }

    fn post(&self, change: impl FnOnce(&mut Outbox)) {
        change(&mut locked(&self.outbox));
        self.posted.notify_all();
    }

    /// Says `next` as soon as what is being sent has gone.
    pub(super) fn send(&self, next: Next) {
        self.post(|outbox| {
            // A picture that still waits is the one that is vouched for.
            let waits = matches!(outbox.next, Some(Next::Picture(..)));
            if !(waits && matches!(next, Next::Same | Next::Paused)) {
                outbox.next = Some(next);
            }
        });
    }

    /// The way of the next picture, in this `link`.
    pub(super) fn turn(&self, link: u32, own: Option<Device>) -> Turn {
        let Some(size) = self.cockpit().wants else {
            return Turn::Memory;
        };
        let turn = locked(&self.lending).turn(own, Instant::now());
        turn.unwrap_or(Turn::Offer { link, size })
    }

    /// Offers textures, or has none.
    pub(super) fn offer(&self, offer: Option<Offer>) {
        let count = offer.as_ref().map_or(0, |offer| offer.textures.len());
        locked(&self.lending).offered(u8::try_from(count).unwrap_or(0));
        self.post(|outbox| outbox.offer = offer);
    }

    /// Says that the deck's picture `number` is in `texture`; `false` if it was not the
    /// turn of that one.
    pub(super) fn send_lent(&self, texture: u8, number: u64) -> bool {
        let is_ours = locked(&self.lending).finished(texture);
        if is_ours {
            self.post(|outbox| {
                // What waits is older.
                outbox.next = None;
                outbox.again = false;
                outbox.lent.push_back((number, texture));
            });
        }
        is_ours
    }

    /// Says why the link ends, and ends it.
    pub(super) fn close(&self, reason: Reason) {
        self.post(|outbox| outbox.closing = Some(reason));
    }

    /// Ends the link without a word.
    pub(super) fn hang_up(&self) {
        self.stream.shutdown(Shutdown::Both).ok();
    }

    /// Closes a link that was never let in.
    pub(super) fn refuse(&self, reason: Reason) {
        if self.say_farewell(reason).is_ok() {
            self.linger();
        }
    }

    fn say_farewell(&self, reason: Reason) -> std::io::Result<()> {
        let farewell = FromDeck::Closing(reason).packet();
        (&self.stream).write_all(farewell.as_bytes())?;
        self.stream.shutdown(Shutdown::Write)
    }

    /// Waits until the cockpit hangs up. A link that is dropped while something of the cockpit is
    /// unread breaks at its end too, and then it never reads why.
    fn linger(&self) {
        let end = Instant::now() + QUIET;
        let mut unread = [0; LONGEST_BODY];
        while Instant::now() < end && matches!((&self.stream).read(&mut unread), Ok(1..)) {}
    }

    /// Writes what is posted and gives `hear` what the crew does, until the link ends. When the
    /// cockpit says something of itself `ring` is called, and `sent` after each picture, with its number of the deck, the
    /// one of the link and when it was begun.
    pub(super) fn serve(
        &self,
        hear: impl Fn(FromCockpit),
        ring: impl Fn(),
        sent: impl Fn(u64, NonZeroU64, Stamp) + Send,
    ) -> Result<(), CockpitError> {
        std::thread::scope(|scope| {
            let writing = std::thread::Builder::new()
                .name("cockpit pictures".to_owned())
                .spawn_scoped(scope, move || {
                    if self.write(sent).is_err() {
                        self.hang_up();
                    }
                })
                .map_err(CockpitError::Thread)?;
            let ended = self.listen(hear, ring);
            if matches!(ended, Err(CockpitError::Fault(_))) {
                self.close(Reason::Fault);
                writing.join().ok();
                self.linger();
            } else {
                self.post(|outbox| outbox.over = true);
                self.hang_up();
            }
            ended
        })
    }

    fn listen(&self, hear: impl Fn(FromCockpit), ring: impl Fn()) -> Result<(), CockpitError> {
        let mut stream = &self.stream;
        let mut body = [0; LONGEST_BODY];
        loop {
            let (head, fields) = message::next(&mut stream, End::Cockpit, &mut body)?;
            let Some(message) = FromCockpit::read(&head, fields)? else {
                message::pass_over(&mut stream, head.rest())?;
                continue;
            };
            match message {
                FromCockpit::Here => {}
                FromCockpit::Device(device) => {
                    locked(&self.lending).named(device);
                    ring();
                }
                FromCockpit::Opened(has_opened) => {
                    locked(&self.lending).answered(has_opened);
                    ring();
                }
                FromCockpit::Free(texture) => {
                    let is_awaited = locked(&self.lending).freed(texture);
                    if is_awaited {
                        ring();
                    }
                }
                FromCockpit::Paused(_)
                | FromCockpit::Power(_)
                | FromCockpit::Brightness(_)
                | FromCockpit::Shown(_) => {
                    locked(&self.known).note(message);
                    ring();
                }
                FromCockpit::WantsWhole => self.post(|outbox| outbox.again = true),
                FromCockpit::Hand(_)
                | FromCockpit::Touch { .. }
                | FromCockpit::Wheel { .. }
                | FromCockpit::Yoke(_) => {
                    hear(message);
                }
                FromCockpit::Closing(_) => return Ok(()),
            }
        }
    }

    /// Waits for something to do.
    fn job(&self) -> Job {
        let mut outbox = locked(&self.outbox);
        loop {
            if outbox.over {
                return Job::Stop;
            }
            if let Some(reason) = outbox.closing.take() {
                return Job::Close(reason);
            }
            if let Some(offer) = outbox.offer.take() {
                return Job::Offer(offer);
            }
            if let Some((number, texture)) = outbox.lent.pop_front() {
                return Job::Lent(number, texture);
            }
            if let Some(next) = outbox.next.take() {
                return match next {
                    Next::Dark => Job::Dark,
                    Next::Same => Job::Same,
                    Next::Paused => Job::Paused,
                    // Whoever wants the last one again has this instead, and it stands on none.
                    Next::Picture(deck, rgba) => Job::Picture {
                        deck,
                        rgba,
                        is_whole: std::mem::take(&mut outbox.again),
                    },
                };
            }
            if std::mem::take(&mut outbox.again) {
                return Job::Again;
            }
            let woken = self.posted.wait(outbox);
            outbox = woken.unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn write(&self, sent: impl Fn(u64, NonZeroU64, Stamp)) -> Result<(), CockpitError> {
        let mut number = NonZeroU64::MIN;
        let mut last: Sent = None;
        loop {
            let (deck, rgba, is_whole) = match self.job() {
                Job::Stop => return Ok(()),
                Job::Close(reason) => return Ok(self.say_farewell(reason)?),
                Job::Picture {
                    deck,
                    rgba,
                    is_whole,
                } => (deck, rgba, is_whole),
                Job::Again => match &last {
                    Some((_, deck, Some(rgba))) => (*deck, Arc::clone(rgba), true),
                    // One in a texture is there whole.
                    _ => continue,
                },
                Job::Offer(offer) => {
                    self.say(&FromDeck::Offer(offer))?;
                    continue;
                }
                Job::Lent(deck, texture) => {
                    locked(&self.known).send(number, deck);
                    let began = Stamp::now();
                    self.say(&FromDeck::Ready { texture, number })?;
                    sent(deck, number, began);
                    last = Some((number, deck, None));
                    number = number.saturating_add(1);
                    continue;
                }
                Job::Dark => {
                    last = None;
                    locked(&self.known).go_dark();
                    self.say(&FromDeck::Dark)?;
                    continue;
                }
                Job::Same => {
                    if let Some((number, ..)) = last {
                        self.say(&FromDeck::Same(number))?;
                    }
                    continue;
                }
                Job::Paused => {
                    if let Some((number, ..)) = last {
                        self.say(&FromDeck::Paused(number))?;
                    }
                    continue;
                }
            };
            let began = Stamp::now();
            let before = last.as_ref().filter(|_| !is_whole);
            let before =
                before.and_then(|(number, _, rgba)| Some((*number, rgba.as_ref()?.as_slice())));
            self.paint((number, &rgba), deck, before)?;
            sent(deck, number, began);
            last = Some((number, deck, Some(rgba)));
            number = number.saturating_add(1);
        }
    }

    fn say(&self, message: &FromDeck) -> std::io::Result<()> {
        (&self.stream).write_all(message.packet().as_bytes())
    }

    /// Sends a picture: what has changed since the one `before`, or without one the whole of it.
    fn paint(
        &self,
        (number, rgba): (NonZeroU64, &[u8]),
        deck: u64,
        before: Option<(NonZeroU64, &[u8])>,
    ) -> Result<(), CockpitError> {
        const NONE: Fault = Fault::Wrong("there is no such picture");
        let size = self.cockpit().wants.ok_or(NONE)?;
        let changes = before.and_then(|before| changes::message((number, rgba), before, size));
        locked(&self.known).send(number, deck);
        if let Some(changes) = changes {
            return Ok(self.pour(&changes)?);
        }
        let picture = Picture::whole(number, size).ok_or(NONE)?;
        self.say(&FromDeck::Picture(picture))?;
        Ok(self.pour(rgba)?)
    }

    fn pour(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut pieces = bytes.chunks(PIECE);
        pieces.try_for_each(|piece| (&self.stream).write_all(piece))
    }
}
