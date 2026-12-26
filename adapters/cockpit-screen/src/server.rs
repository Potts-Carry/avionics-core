// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The deck's end: shows the pictures of its displays, and hears the crew.

mod accept;
mod links;
mod sent;
mod viewer;
mod yokes;

use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpListener};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cockpit_link::{
    CockpitGreeting, DeckGreeting, Device, Fault, FromCockpit, Offer, Place, Player, Power, Reason,
    YokeSide,
};

use crate::{CockpitError, locked};
use accept::accept;
use links::Links;
pub use sent::Sent;
pub use viewer::Turn;
use viewer::{Next, Viewer};
use yokes::Yokes;
pub use yokes::{YokeHeard, YokeState};

/// The time between two words that the picture is still the present one. It is a third of
/// [`STALE`](crate::STALE), so that one may come late.
const VOUCH: Duration = Duration::from_millis(500);
/// The time between two looks for a new call.
const LOOK: Duration = Duration::from_millis(20);
/// A cockpit says something at least twice a second; one this quiet is gone. So is one that takes
/// nothing for as long.
const QUIET: Duration = Duration::from_secs(5);
/// How long the end of a server waits until every cockpit has been told of it.
const FAREWELL: Duration = Duration::from_millis(500);

/// What a display has to show.
#[derive(Debug, Clone, Copy)]
pub struct Shows<'a> {
    /// Another number for every other picture.
    pub number: u64,
    /// Rows of pixels, the top one first, four bytes each: red, green, blue and one that means
    /// nothing.
    pub rgba: &'a [u8],
    /// How many steps the unit has taken. A picture is the present one only if they go on.
    pub steps: u64,
    /// The simulator says that it is paused, so the steps stand still and the picture stays.
    pub paused: bool,
}

/// What was heard from the cockpit.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// It has a screen for a place. One that was there before has [left](Self::Left).
    Arrived(CockpitGreeting),
    /// It was not let in. That is told once, however often it calls again.
    Refused {
        /// What it said of itself.
        greeting: CockpitGreeting,
        /// Why.
        reason: Reason,
    },
    /// Somebody called who cannot be understood, or a link ended because of this.
    Unfit(Fault),
    /// A [hand](FromCockpit::Hand), a [finger](FromCockpit::Touch) or the
    /// [wheel](FromCockpit::Wheel) at the screen of a place.
    Said(Place, FromCockpit),
    /// An input of a yoke was pressed or let go. Each press has an end, which is told also when the
    /// link or the simulator's frame has stopped, before the link has [left](Self::Left). So a deck
    /// that hands on the state of each has every press, however short.
    ///
    /// Where the simulator cannot tell when an input is let go, the end comes with the press, and
    /// there is no data afterwards. A press that such a simulator repeats cannot be told from a new
    /// one.
    Yoke(YokeHeard),
    /// The link of a place has ended. What is held there is let go without having meant anything.
    Left(Place),
}

/// What the cockpit has said of a place last.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cockpit {
    /// The size of the picture it wants, if any.
    pub wants: Option<[u16; 2]>,
    /// The run of the simulator, if it is known.
    pub run: Option<NonZeroU64>,
    /// The supply of the unit.
    pub power: Power,
    /// Whether the simulator is paused.
    pub paused: bool,
    /// How bright the display is set, once that was said.
    pub brightness: Option<f32>,
    /// The [number](Shows::number) of the picture that is on the screen.
    pub shown: Option<u64>,
}

struct Shared {
    stop: AtomicBool,
    greeting: DeckGreeting,
    /// Is called when something was heard, and never while a lock is held.
    bell: Box<dyn Fn() + Send + Sync>,
    links: Mutex<Links>,
    heard: Mutex<Vec<Heard>>,
    sent: sent::Log,
    yokes: Mutex<Yokes>,
}

impl Shared {
    /// Notes what was heard. To keep the order of what is heard of a place, this is done while the
    /// links are locked.
    fn note(&self, heard: Heard) {
        locked(&self.heard).push(heard);
    }

    /// Changes what is known of the yokes, and notes what has come of it. Says whether that is
    /// anything.
    fn yokes(&self, change: impl FnOnce(&mut Yokes) -> Vec<YokeHeard>) -> bool {
        let mut yokes = locked(&self.yokes);
        let heard = change(&mut yokes);
        let is_news = !heard.is_empty();
        for heard in heard {
            self.note(Heard::Yoke(heard));
        }
        is_news
    }

    /// Notes that the link of `place` is over.
    fn leave(&self, place: Place) {
        self.yokes(|yokes| yokes.leave(place));
        self.note(Heard::Left(place));
    }

    /// Notes what the crew did at `place`, unless a newer link has it.
    fn hear(&self, place: Place, link: u32, said: FromCockpit) {
        let links = locked(&self.links);
        let is_news = links.has(place, link)
            && if let FromCockpit::Yoke(yoke) = said {
                self.yokes(|yokes| yokes.take(place, yoke, Instant::now()))
            } else {
                self.note(Heard::Said(place, said));
                true
            };
        drop(links);
        if is_news {
            (self.bell)();
        }
    }
}

/// What was last said of a display.
#[derive(Debug, Clone, Copy)]
struct Spoken {
    link: u32,
    at: Instant,
    /// The picture and the steps, or nothing if it was dark.
    picture: Option<(u64, u64)>,
}

/// Shows the displays of a deck to the cockpit of a simulator on this computer.
pub struct Server {
    shared: Arc<Shared>,
    address: SocketAddr,
    accepting: Option<JoinHandle<()>>,
    spoken: BTreeMap<Place, Spoken>,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl Server {
    /// Waits for a cockpit at `address`, which must be this computer's alone: whoever reaches it
    /// can work the deck. Whenever something was [`heard`](Self::heard) or the cockpit has said
    /// something of [itself](Self::cockpit), `bell` is called on a thread of the server.
    ///
    /// No sound goes over the link yet, so the deck always says that it plays its own.
    ///
    /// # Errors
    ///
    /// When the address can be reached from outside or cannot be listened on.
    pub fn listen(
        address: SocketAddr,
        greeting: DeckGreeting,
        bell: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, CockpitError> {
        if !address.ip().is_loopback() {
            return Err(CockpitError::NotLocal(address));
        }
        let failed = |source| CockpitError::Listen { address, source };
        let listener = TcpListener::bind(address).map_err(failed)?;
        listener.set_nonblocking(true).map_err(failed)?;
        let address = listener.local_addr().map_err(failed)?;
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            greeting: DeckGreeting {
                player: Player::Elsewhere,
                ..greeting
            },
            bell: Box::new(bell),
            links: Mutex::default(),
            heard: Mutex::default(),
            sent: sent::Log::default(),
            yokes: Mutex::default(),
        });
        let theirs = Arc::clone(&shared);
        let accepting = std::thread::Builder::new()
            .name("cockpit".to_owned())
            .spawn(move || accept(&listener, &theirs))
            .map_err(CockpitError::Thread)?;
        Ok(Self {
            shared,
            address,
            accepting: Some(accepting),
            spoken: BTreeMap::new(),
        })
    }

    /// Where it waits.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// Attends to `stream` as the `call`th that came, in a thread of its own.
    #[cfg(test)]
    pub(crate) fn take(&self, stream: std::net::TcpStream, call: u64) -> JoinHandle<()> {
        accept::take(stream, call, &self.shared).unwrap()
    }

    /// What the cockpit has said of `place`, while there is a link for it.
    #[must_use]
    pub fn cockpit(&self, place: Place) -> Option<Cockpit> {
        let links = locked(&self.shared.links);
        links.at(place).map(|(_, viewer)| viewer.cockpit())
    }

    /// What was heard since this was last called, in its order.
    #[must_use]
    pub fn heard(&self) -> Vec<Heard> {
        self.shared.yokes(|yokes| yokes.lapse(Instant::now()));
        std::mem::take(&mut locked(&self.shared.heard))
    }

    /// The pictures that were sent since this was last called, for whoever measures. They are noted
    /// from the first call on. One in a texture counts as sent when the cockpit was told of it.
    #[must_use]
    pub fn sent(&self) -> Vec<Sent> {
        self.shared.sent.take()
    }

    /// How the yoke of `side` stands. A simulator that does not say which yoke it is has one of
    /// [`YokeSide::Unknown`]. A hold is over when the simulator's frame has said nothing of it for a
    /// second.
    #[must_use]
    pub fn yoke(&self, side: YokeSide) -> YokeState {
        self.shared.yokes(|yokes| yokes.lapse(Instant::now()));
        locked(&self.shared.yokes).state(side)
    }

    /// Ends every hold on the yokes. It comes back only with a new press. This is to be called when
    /// the clock of the simulator is set back or a new flight begins.
    pub fn let_go(&self) {
        self.shared.yokes(Yokes::let_go);
    }

    /// Shows the display at `place`, or with `None` a dark one. A picture that is not of the size
    /// the cockpit [wants](Cockpit::wants) is not sent.
    ///
    /// This is to be called at least twice a second for each display, after the step of its unit. A
    /// picture whose unit was not stepped since is not vouched for, unless the simulator is paused,
    /// and goes dark in the cockpit after [`STALE`](crate::STALE).
    pub fn show(&mut self, place: Place, shows: Option<Shows<'_>>) {
        let Some((link, viewer)) = self.viewer(place) else {
            self.spoken.remove(&place);
            return;
        };
        if shows.is_some_and(|shows| !viewer.takes(shows.rgba.len())) {
            return;
        }
        let before = self.spoken.get(&place).filter(|spoken| spoken.link == link);
        let Some(next) = next(before, shows) else {
            return;
        };
        viewer.send(next);
        self.spoke(place, link, shows.map(|shows| (shows.number, shows.steps)));
    }

    /// Leaves the picture that was shown last at `place`. This is [`show`](Self::show) for one that
    /// is not in main memory.
    pub fn stay(&mut self, place: Place, steps: u64, paused: bool) {
        let shown = self.spoken.get(&place).and_then(|spoken| spoken.picture);
        if let Some((number, _)) = shown
            && let Some((link, viewer)) = self.viewer(place)
        {
            let shows = Shows {
                number,
                rgba: &[],
                steps,
                paused,
            };
            let before = self.spoken.get(&place).filter(|spoken| spoken.link == link);
            if let Some(next @ (Next::Same | Next::Paused)) = next(before, Some(shows)) {
                viewer.send(next);
                self.spoke(place, link, Some((number, steps)));
            }
        }
    }

    /// Which way the next picture of `place` goes. This is to be asked when there is one to draw.
    /// `own` is the graphics processor that the deck draws on, if its textures can be lent.
    #[must_use]
    pub fn turn(&self, place: Place, own: Option<Device>) -> Turn {
        let viewer = self.viewer(place);
        viewer.map_or(Turn::Memory, |(link, viewer)| viewer.turn(link, own))
    }

    /// Offers textures to the cockpit at `place`, in the `link` that [asked](Turn::Offer) for them,
    /// or says with `None` that there are none. Those of an earlier offer are not used any more.
    pub fn offer(&self, place: Place, link: u32, offer: Option<Offer>) {
        let viewer = self.viewer(place).filter(|(here, _)| *here == link);
        if let Some((_, viewer)) = viewer {
            viewer.offer(offer);
        }
    }

    /// Shows the picture `number`, which is finished in the `texture` that it was the
    /// [turn](Turn::Into) of. The other two are as in [`Shows`].
    pub fn show_lent(&mut self, place: Place, texture: u8, number: u64, steps: u64) {
        if let Some((link, viewer)) = self.viewer(place)
            && viewer.send_lent(texture, number)
        {
            self.spoke(place, link, Some((number, steps)));
        }
    }

    /// Draws into no texture of `place` any more, since that has failed.
    pub fn give_up(&self, place: Place) {
        if let Some((_, viewer)) = self.viewer(place) {
            viewer.offer(None);
        }
    }

    fn viewer(&self, place: Place) -> Option<(u32, Arc<Viewer>)> {
        let links = locked(&self.shared.links);
        let found = links.at(place);
        found.map(|(link, viewer)| (link, Arc::clone(viewer)))
    }

    fn spoke(&mut self, place: Place, link: u32, picture: Option<(u64, u64)>) {
        let at = Instant::now();
        self.spoken.insert(place, Spoken { link, at, picture });
    }
}

/// What is to be said of a display that `shows` this, after what was said `before`.
fn next(before: Option<&Spoken>, shows: Option<Shows<'_>>) -> Option<Next> {
    let is_due = before.is_none_or(|spoken| spoken.at.elapsed() >= VOUCH);
    let picture = before.and_then(|spoken| spoken.picture);
    let Some(shows) = shows else {
        return (is_due || picture.is_some()).then_some(Next::Dark);
    };
    match picture {
        Some((number, _)) if number == shows.number && !is_due => None,
        Some((number, _)) if number == shows.number && shows.paused => Some(Next::Paused),
        Some((number, steps)) if number == shows.number => {
            (steps != shows.steps).then_some(Next::Same)
        }
        _ => Some(Next::Picture(shows.number, Arc::new(shows.rgba.to_vec()))),
    }
}

impl Drop for Server {
    /// Tells every cockpit that the deck ends.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(accepting) = self.accepting.take() {
            accepting.join().ok();
        }
        let all = || locked(&self.shared.links).all();
        for viewer in all() {
            viewer.close(Reason::Ends);
        }
        let end = Instant::now() + FAREWELL;
        while !all().is_empty() && Instant::now() < end {
            std::thread::sleep(LOOK);
        }
        for viewer in all() {
            viewer.hang_up();
        }
    }
}
