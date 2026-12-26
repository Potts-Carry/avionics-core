// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One link to the cockpit.

mod known;

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::num::NonZeroU64;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Instant;

use cockpit_link::{
    CockpitGreeting, End, Fault, FromCockpit, FromDeck, LONGEST_BODY, Picture, Reason,
};

use super::{Cockpit, QUIET};
use crate::{CockpitError, locked, message};
use known::Known;

/// What is said of the display next.
#[derive(Debug, Clone)]
pub(super) enum Next {
    Dark,
    Same,
    Paused,
    /// A picture by the number that the deck gives it.
    Picture(u64, Arc<Vec<u8>>),
}

/// What waits for the thread that writes. It is never more than the newest.
#[derive(Debug, Default)]
struct Outbox {
    next: Option<Next>,
    /// The last picture is wanted once more.
    again: bool,
    closing: Option<Reason>,
    over: bool,
}

/// What the thread that writes does next.
#[derive(Debug)]
enum Job {
    Say(Next),
    Again,
    Close(Reason),
    Stop,
}

/// The last picture that was sent: its number in this link, the deck's, and its bytes.
type Sent = Option<(NonZeroU64, u64, Arc<Vec<u8>>)>;

#[derive(Debug)]
pub(super) struct Viewer {
    stream: TcpStream,
    known: Mutex<Known>,
    outbox: Mutex<Outbox>,
    posted: Condvar,
}

impl Viewer {
    pub(super) fn new(stream: TcpStream, greeting: &CockpitGreeting) -> Self {
        Self {
            stream,
            known: Mutex::new(Known::new(greeting)),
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
    /// cockpit says something of itself `ring` is called.
    pub(super) fn serve(
        &self,
        hear: impl Fn(FromCockpit),
        ring: impl Fn(),
    ) -> Result<(), CockpitError> {
        std::thread::scope(|scope| {
            let writing = std::thread::Builder::new()
                .name("cockpit pictures".to_owned())
                .spawn_scoped(scope, || {
                    if self.write().is_err() {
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
                // There is no texture of ours that it could open or be done with.
                FromCockpit::Here
                | FromCockpit::Device(_)
                | FromCockpit::Opened(_)
                | FromCockpit::Free(_) => {}
                FromCockpit::Paused(_)
                | FromCockpit::Power(_)
                | FromCockpit::Brightness(_)
                | FromCockpit::Shown(_) => {
                    locked(&self.known).note(message);
                    ring();
                }
                FromCockpit::WantsWhole => self.post(|outbox| outbox.again = true),
                FromCockpit::Hand(_) | FromCockpit::Touch { .. } | FromCockpit::Wheel { .. } => {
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
            if let Some(next) = outbox.next.take() {
                // Whoever wants the last one again has the next instead.
                outbox.again &= !matches!(next, Next::Picture(..));
                return Job::Say(next);
            }
            if std::mem::take(&mut outbox.again) {
                return Job::Again;
            }
            let woken = self.posted.wait(outbox);
            outbox = woken.unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn write(&self) -> Result<(), CockpitError> {
        let mut number = NonZeroU64::MIN;
        let mut last: Sent = None;
        loop {
            let (deck, rgba) = match self.job() {
                Job::Stop => return Ok(()),
                Job::Close(reason) => return Ok(self.say_farewell(reason)?),
                Job::Say(Next::Picture(deck, rgba)) => (deck, rgba),
                Job::Again => match last.take() {
                    Some((_, deck, rgba)) => (deck, rgba),
                    None => continue,
                },
                Job::Say(Next::Dark) => {
                    last = None;
                    locked(&self.known).go_dark();
                    self.say(&FromDeck::Dark)?;
                    continue;
                }
                Job::Say(Next::Same) => {
                    if let Some((number, ..)) = last {
                        self.say(&FromDeck::Same(number))?;
                    }
                    continue;
                }
                Job::Say(Next::Paused) => {
                    if let Some((number, ..)) = last {
                        self.say(&FromDeck::Paused(number))?;
                    }
                    continue;
                }
            };
            self.paint(number, deck, &rgba)?;
            last = Some((number, deck, rgba));
            number = number.saturating_add(1);
        }
    }

    fn say(&self, message: &FromDeck) -> std::io::Result<()> {
        (&self.stream).write_all(message.packet().as_bytes())
    }

    /// Sends a whole picture.
    fn paint(&self, number: NonZeroU64, deck: u64, rgba: &[u8]) -> Result<(), CockpitError> {
        let size = self.cockpit().wants;
        let picture = size.and_then(|size| Picture::whole(number, size));
        let picture = picture.ok_or(Fault::Wrong("there is no such picture"))?;
        locked(&self.known).send(number, deck);
        self.say(&FromDeck::Picture(picture))?;
        Ok((&self.stream).write_all(rgba)?)
    }
}
