// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The simulator's end: takes the pictures of one display, and says what the crew did.

mod link;
mod standing;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cockpit_link::{CockpitGreeting, Form, FromCockpit};

use crate::handover::Handover;
use crate::{CockpitError, Glass, Image, locked};
use link::Link;
use standing::Standing;

/// The time between two calls to a deck that does not answer.
const CALL_AGAIN: Duration = Duration::from_secs(1);

/// What the threads of a screen are to do.
#[derive(Debug)]
enum Order {
    Tell(FromCockpit),
    Stop,
}

#[derive(Debug, Default)]
struct Shared {
    handover: Handover,
    linked: AtomicBool,
    /// Why there is no link, until somebody asks.
    news: Mutex<Option<CockpitError>>,
}

/// A screen in the cockpit. It looks for the deck for as long as it lives.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
    orders: Sender<Order>,
    thread: Option<JoinHandle<()>>,
}

impl Screen {
    /// A screen that greets the deck at `address` like this. The pictures come as
    /// [`Form::Pixels`], whatever the greeting says.
    ///
    /// # Errors
    ///
    /// When no thread can be started.
    pub fn open(address: SocketAddr, greeting: CockpitGreeting) -> Result<Self, CockpitError> {
        let greeting = CockpitGreeting {
            form: Form::Pixels,
            ..greeting
        };
        let shared = Arc::<Shared>::default();
        let (orders, taken) = channel();
        let (theirs, reply) = (Arc::clone(&shared), orders.clone());
        let thread = std::thread::Builder::new()
            .name("cockpit screen".to_owned())
            .spawn(move || {
                let link = Link {
                    address,
                    greeting: &greeting,
                    shared: &theirs,
                    reply: &reply,
                };
                run(&link, &taken);
            })
            .map_err(CockpitError::Thread)?;
        Ok(Self {
            shared,
            orders,
            thread: Some(thread),
        })
    }

    /// What to show now. This never waits.
    #[must_use]
    pub fn look(&self) -> Glass {
        self.shared.handover.look(Instant::now())
    }

    /// Whether there is a present picture. This never waits, and leaves a new one for
    /// [`look`](Self::look).
    #[must_use]
    pub fn is_live(&self) -> bool {
        self.shared.handover.is_live(Instant::now())
    }

    /// Tells the deck that a picture is on the screen, and gives back its memory. This never
    /// waits.
    pub fn give_back(&self, image: Image) {
        if let Some(number) = image.number() {
            self.tell(FromCockpit::Shown(number));
        }
        self.shared.handover.give_back(image);
    }

    /// Tells the deck something. This never waits.
    ///
    /// The power, the pause, the brightness and the graphics processor are told again in every
    /// link to come. Whatever else is told while there is no link is forgotten.
    pub fn tell(&self, message: FromCockpit) {
        if self.is_linked() || Standing::holds(&message) {
            // It fails only once the thread has ended, and then nobody listens.
            self.orders.send(Order::Tell(message)).ok();
        }
    }

    /// Whether the deck is there.
    #[must_use]
    pub fn is_linked(&self) -> bool {
        self.shared.linked.load(Ordering::Relaxed)
    }

    /// Why the last link or the last call failed, once for each time.
    #[must_use]
    pub fn take_news(&self) -> Option<CockpitError> {
        self.shared.news.try_lock().ok()?.take()
    }
}

impl Drop for Screen {
    /// Waits for the thread: the code it runs is unloaded with the plugin.
    fn drop(&mut self) {
        self.orders.send(Order::Stop).ok();
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

/// Calls the deck until the screen is to end.
fn run(link: &Link<'_>, orders: &Receiver<Order>) {
    let mut standing = Standing::default();
    loop {
        let ended = link.hold(orders, &mut standing);
        link.shared.linked.store(false, Ordering::Relaxed);
        link.shared.handover.darken();
        let Err(error) = ended else {
            return;
        };
        *locked(&link.shared.news) = Some(error);
        let again = Instant::now() + CALL_AGAIN;
        loop {
            match orders.recv_timeout(again.saturating_duration_since(Instant::now())) {
                Ok(Order::Tell(message)) => standing.note(message),
                Err(RecvTimeoutError::Timeout) => break,
                Ok(Order::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
