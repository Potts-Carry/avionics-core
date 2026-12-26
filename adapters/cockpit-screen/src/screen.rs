// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The simulator's end: takes the pictures of one display, and says what the crew did.

mod lent;
mod link;
mod rival;
mod standing;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cockpit_link::{CockpitGreeting, Form, FromCockpit};

use crate::handover::Handover;
use crate::{CockpitError, Glass, Image, locked};
pub use lent::{Came, Offered, Ready};
use link::Link;
use rival::Rival;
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
    /// How many links there were.
    links: AtomicU32,
    /// Another screen has the place, and this one calls no more.
    gave_way: AtomicBool,
    /// The cockpit has named its graphics processor, so it can open textures.
    can_open: AtomicBool,
    came: Mutex<Came>,
    /// Why there is no link, until somebody asks.
    news: Mutex<Option<CockpitError>>,
}

/// A screen in the cockpit. It looks for the deck for as long as it lives, unless another screen of
/// the same run wants the same place: the one that is replaced twice within a short time stays dark
/// and calls no more, which [`has_given_way`](Self::has_given_way) tells. Without that the two would
/// throw each other out for ever.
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
    /// The power, the pause, the brightness, the graphics processor and which inputs a yoke has are
    /// told again in every link to come. Whatever else is told while there is no link is forgotten.
    pub fn tell(&self, message: FromCockpit) {
        if matches!(message, FromCockpit::Device(_)) {
            self.shared.can_open.store(true, Ordering::Relaxed);
        }
        if self.is_linked() || Standing::holds(&message) {
            // It fails only once the thread has ended, and then nobody listens.
            self.orders.send(Order::Tell(message)).ok();
        }
    }

    /// What has come of the deck's textures since this was last asked. This never waits.
    ///
    /// It is to be asked in each frame before [`look`](Self::look): a picture in main memory that
    /// `look` gives is newer than all of these, and with [`Glass::Same`] the newest of these is the
    /// one to show. After [`Glass::Dark`] it is to be asked once more when `look` first gives `Same`:
    /// that may be of one that came in between.
    ///
    /// None come unless the cockpit has told of its graphics processor with
    /// [`FromCockpit::Device`].
    #[must_use]
    pub fn came(&self) -> Came {
        let came = self.shared.came.try_lock();
        came.map_or_else(|_| Came::default(), |mut came| std::mem::take(&mut *came))
    }

    /// Tells the deck whether all its textures of this `link` are open. This never waits.
    pub fn answer(&self, link: u32, has_opened: bool) {
        self.tell_in(link, FromCockpit::Opened(has_opened));
    }

    /// Gives a texture of this `link` back, once nothing reads it any more. This never waits.
    pub fn free(&self, link: u32, texture: u8) {
        self.tell_in(link, FromCockpit::Free(texture));
    }

    /// Tells something that means nothing in another link.
    fn tell_in(&self, link: u32, message: FromCockpit) {
        if self.shared.links.load(Ordering::Relaxed) == link {
            self.tell(message);
        }
    }

    /// Whether the deck is there.
    #[must_use]
    pub fn is_linked(&self) -> bool {
        self.shared.linked.load(Ordering::Relaxed)
    }

    /// Whether another screen has this place for good. Only a new screen can have it again, and what
    /// this one is told from then on is forgotten.
    #[must_use]
    pub fn has_given_way(&self) -> bool {
        self.shared.gave_way.load(Ordering::Relaxed)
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
    let (mut standing, mut rival) = (Standing::default(), Rival::default());
    loop {
        let called = Instant::now();
        let ended = link.hold(orders, &mut standing);
        link.shared.linked.store(false, Ordering::Relaxed);
        link.shared.handover.darken();
        locked(&link.shared.came).end();
        let Err(error) = ended else {
            return;
        };
        let gives_way = rival.has_won(&error, called.elapsed());
        *locked(&link.shared.news) = Some(error);
        if gives_way {
            link.shared.gave_way.store(true, Ordering::Relaxed);
            return;
        }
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
