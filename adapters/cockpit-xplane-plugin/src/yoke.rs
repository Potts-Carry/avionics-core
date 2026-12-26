// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The link of the yoke.

use std::ffi::c_int;
use std::net::SocketAddr;
use std::num::NonZeroU64;
use std::rc::Rc;
use std::time::{Duration, Instant};

use cockpit_link::{CockpitGreeting, Form, FromCockpit, Label, Place, Reason};
use cockpit_screen::{CockpitError, Screen};
use cockpit_xplane::{OnYoke, YOKE_COMMANDS, listened};

use crate::entry;
use crate::given_way::GivenWay;
use crate::instants::Instants;
use crate::plugin::Log;
use crate::raw::{COMMAND_BEGIN, COMMAND_END};
use crate::sim::TakenCommands;

/// A deck without a yoke lets the link begin and closes it at once. One that lasts this long is there.
const LASTS: Duration = Duration::from_secs(1);

/// Listens to the yoke. What X-Plane calls goes first.
#[derive(Debug)]
pub(crate) struct YokeLink {
    _listened: TakenCommands,
    screen: Screen,
    hands: OnYoke,
    log: Log,
    instants: Rc<Instants>,
    /// How many frames there were.
    frame: u32,
    linked: Option<Instant>,
    /// The log has told that the deck is there for the yoke.
    is_there: bool,
    /// The log has told that the deck has no yoke.
    is_refused: bool,
    given_way: GivenWay,
}

impl YokeLink {
    /// Listens to the commands that X-Plane has, and looks for the deck at `address`.
    pub(crate) fn open(
        log: &Log,
        instants: &Rc<Instants>,
        address: SocketAddr,
        run: NonZeroU64,
    ) -> Option<Self> {
        let greeting = CockpitGreeting {
            place: Place::YOKE,
            size: None,
            form: Form::Pixels,
            run: Some(run),
            plays_sound: false,
            simulator: Label::new("X-Plane").ok()?,
        };
        let screen = Screen::open(address, greeting)
            .inspect_err(|error| log.line(&format!("no yoke: {error}")))
            .ok()?;
        let names = YOKE_COMMANDS.iter().map(|(name, _)| *name);
        let commands = log.sim.take_commands(names, entry::yoke);
        let known = commands.places().collect::<Vec<_>>();
        for input in listened(&known) {
            screen.tell(FromCockpit::Yoke(input));
        }
        let (count, all) = (known.len(), YOKE_COMMANDS.len());
        log.line(&format!(
            "listens to {count} of {all} commands of the yoke, which stay X-Plane's"
        ));
        Some(Self {
            _listened: commands,
            screen,
            hands: OnYoke::default(),
            log: log.clone(),
            instants: Rc::clone(instants),
            frame: 0,
            linked: None,
            is_there: false,
            is_refused: false,
            given_way: GivenWay::default(),
        })
    }

    /// Hears a phase of the command at `index`.
    pub(crate) fn command(&mut self, index: usize, phase: c_int) {
        let does = match phase {
            COMMAND_BEGIN => {
                if let Some(said) = self.hands.begin(index, Instant::now()) {
                    self.screen.tell(FromCockpit::Yoke(said));
                }
                "begins"
            }
            COMMAND_END => {
                self.hands.end(index);
                "ends"
            }
            _ => return,
        };
        if let Some((name, _)) = YOKE_COMMANDS.get(index) {
            self.instants.yoke(name, does, self.frame);
        }
    }

    /// Goes on, once for every frame.
    pub(crate) fn step(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        for said in self.hands.frame(Instant::now()) {
            self.screen.tell(FromCockpit::Yoke(said));
        }
        self.log_link();
        self.given_way.step(&self.screen, &self.log, "yoke");
    }

    /// A new flight begins.
    pub(crate) const fn let_go(&mut self) {
        self.hands.let_go();
    }

    fn log_link(&mut self) {
        let is_linked = self.screen.is_linked();
        let since = is_linked.then(|| self.linked.unwrap_or_else(Instant::now));
        self.linked = since;
        if let Some(since) = since {
            if !self.is_there && since.elapsed() >= LASTS {
                self.is_there = true;
                self.is_refused = false;
                self.log.line("the deck is there for the yoke");
            }
            return;
        }
        let why = self.screen.take_news();
        if self.is_there {
            self.is_there = false;
            self.log.line("the deck is gone from the yoke");
        }
        let is_refused = matches!(why, Some(CockpitError::Closed(Reason::NoSuchPlace)));
        if is_refused && !self.is_refused {
            self.is_refused = true;
            self.log.line("the deck has no yoke");
        }
    }
}
