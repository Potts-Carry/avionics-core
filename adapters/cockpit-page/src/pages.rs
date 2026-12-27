// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The deck's end.

use std::fmt;
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cockpit_link::Place;
use cockpit_screen::{Heard, Shows};
use glass_pairing::{Code, Pairing};

use crate::board::Board;
use crate::deck::Deck;
use crate::hands::Hands;
use crate::lock::locked;
use crate::{PagesError, sitting};

/// The time between two looks for a new call.
const LOOK: Duration = Duration::from_millis(20);
/// How long the end of the pages waits until every browser has been told of it.
const FAREWELL: Duration = Duration::from_millis(500);
/// The most calls that are attended to at a time: every page that looks, and as many that ask.
const MOST_CALLS: usize = 24;

/// What the threads have in common. No two of its locks are held at a time.
pub(crate) struct Shared {
    pub(crate) deck: Deck,
    pub(crate) pairing: Mutex<Pairing>,
    pub(crate) board: Mutex<Board>,
    /// Is notified when the board has changed.
    pub(crate) turn: Condvar,
    pub(crate) hands: Mutex<Hands>,
    /// Is called when there is something to ask for, and never while a lock is held.
    pub(crate) bell: Box<dyn Fn() + Send + Sync>,
    is_over: AtomicBool,
    calls: AtomicUsize,
}

impl Shared {
    pub(crate) fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }
}

/// Shows the displays of a deck on pages in browsers.
pub struct Pages {
    shared: Arc<Shared>,
    address: SocketAddr,
    accepting: Option<JoinHandle<()>>,
}

impl fmt::Debug for Pages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pages")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl Pages {
    /// Waits for browsers at `address`, and lets in those that give `code`; without one, nobody.
    ///
    /// A deck takes an address of this computer alone, such as 127.0.0.1, unless the user has named
    /// another. Then every device that reaches it may ask to be let in, and what goes between is not
    /// encrypted.
    ///
    /// Whenever something was [`heard`](Self::heard), a page has come or gone, or the
    /// [code is wanted](Self::take_code_wanted), `bell` is called on a thread of the pages.
    ///
    /// # Errors
    ///
    /// When the address cannot be listened on.
    pub fn open(
        address: SocketAddr,
        deck: Deck,
        code: Option<Code>,
        bell: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, PagesError> {
        let failed = |source| PagesError::Listen { address, source };
        let listener = TcpListener::bind(address).map_err(failed)?;
        listener.set_nonblocking(true).map_err(failed)?;
        let address = listener.local_addr().map_err(failed)?;
        let shared = Arc::new(Shared {
            deck,
            pairing: Mutex::new(Pairing::new(code)),
            board: Mutex::default(),
            turn: Condvar::new(),
            hands: Mutex::default(),
            bell: Box::new(bell),
            is_over: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
        });
        let theirs = Arc::clone(&shared);
        let accepting = std::thread::Builder::new()
            .name("pages".to_owned())
            .spawn(move || accept(&listener, &theirs))
            .map_err(PagesError::Thread)?;
        Ok(Self {
            shared,
            address,
            accepting: Some(accepting),
        })
    }

    /// Where it waits.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// The code that lets a browser in, for the deck's own computer to show.
    #[must_use]
    pub fn code(&self) -> Option<Code> {
        locked(&self.shared.pairing).code()
    }

    /// Whether a browser has needed the code since this was last asked. Then the deck shows it.
    #[must_use]
    pub fn take_code_wanted(&self) -> bool {
        locked(&self.shared.pairing).take_code_wanted()
    }

    /// How many pages show the display at `place` now. Without any there is no need to draw for them.
    #[must_use]
    pub fn lookers(&self, place: Place) -> usize {
        locked(&self.shared.board).lookers(place)
    }

    /// Shows the display at `place`, or with `None` a dark one. A picture that is not of the size of the
    /// [display](crate::Display::size) is not sent.
    ///
    /// As with [`Server::show`](cockpit_screen::Server::show), this is to be called at least twice a
    /// second for each display, after the step of its unit. A picture whose unit was not stepped since
    /// goes dark on the page, unless the simulator is paused.
    pub fn show(&self, place: Place, shows: Option<Shows<'_>>) {
        let Some(display) = self.shared.deck.display(place) else {
            return;
        };
        let [across, down] = display.size.map(usize::from);
        let bytes = across.saturating_mul(down).saturating_mul(4);
        if shows.is_some_and(|shows| shows.rgba.len() != bytes) {
            return;
        }
        locked(&self.shared.board).show(place, shows, Instant::now());
        self.shared.turn.notify_all();
    }

    /// What was done on the pages since this was last called, in its order: always
    /// [`Heard::Said`] with a hand, a finger or a wheel, and the display on whose page it was.
    ///
    /// Whatever begins has its end, also when a browser is gone. A key is released then, and a finger
    /// is [cancelled](cockpit_link::Phase::Cancelled). The fingers of a page have numbers from 100 on,
    /// so none is taken for one of the cockpit or of another page.
    #[must_use]
    pub fn heard(&self) -> Vec<Heard> {
        locked(&self.shared.hands).take()
    }
}

impl Drop for Pages {
    /// Tells every page that the deck ends.
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Relaxed);
        if let Some(accepting) = self.accepting.take() {
            accepting.join().ok();
        }
        self.shared.turn.notify_all();
        let end = Instant::now() + FAREWELL;
        while !locked(&self.shared.board).is_empty() && Instant::now() < end {
            std::thread::sleep(LOOK);
        }
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    while !shared.is_over() {
        let Ok((stream, _)) = listener.accept() else {
            std::thread::sleep(LOOK);
            continue;
        };
        let calls = Call::begin(shared);
        let Some(call) = calls else {
            // It is hung up on.
            continue;
        };
        // Without a thread the call ends as well.
        std::thread::Builder::new()
            .name("page".to_owned())
            .spawn(move || sitting::attend(stream, &call.0))
            .ok();
    }
}

/// A call that is attended to.
struct Call(Arc<Shared>);

impl Call {
    fn begin(shared: &Arc<Shared>) -> Option<Self> {
        let before = shared.calls.fetch_add(1, Ordering::Relaxed);
        let call = Self(Arc::clone(shared));
        (before < MOST_CALLS).then_some(call)
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        self.0.calls.fetch_sub(1, Ordering::Relaxed);
    }
}
