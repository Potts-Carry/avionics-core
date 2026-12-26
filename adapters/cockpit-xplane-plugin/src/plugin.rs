// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the plugin does, without anything unsafe.

use std::ffi::c_int;
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU64;
use std::rc::Rc;

use cockpit_link::{FromCockpit, Hand};
use cockpit_screen::Stamp;
use cockpit_xplane::{Bezel, Commands, Held, LARGEST_RUN, RUN, Settings, Taken};

use crate::display::Display;
use crate::entry;
use crate::instants::Instants;
use crate::raw::{COMMAND_BEGIN, COMMAND_END};
use crate::servos::Servos;
use crate::sim::{DataRef, EveryFrame, Offered, Sim, TakenCommands, Window};
use crate::yoke::YokeLink;

/// The file beside the plugin with the deck's settings.
const SETTINGS: &str = "deck.txt";
/// X-Plane's word that it is paused.
const PAUSED: &str = "sim/time/paused";

/// X-Plane's log, in the name of the deck.
#[derive(Debug, Clone)]
pub(crate) struct Log {
    pub(crate) sim: Sim,
    name: Rc<str>,
}

impl Log {
    pub(crate) fn line(&self, line: &str) {
        self.sim.log(&format!("{}: {line}", self.name));
    }
}

/// Reads the settings beside the plugin, or tells the log why there are none.
pub(crate) fn settings(sim: Sim) -> Option<Settings> {
    let Some(file) = sim.own_file().map(|own| own.with_file_name(SETTINGS)) else {
        sim.log("X-Plane does not say where the plugin is");
        return None;
    };
    let unfit = |why: &dyn std::fmt::Display| sim.log(&format!("{}: {why}", file.display()));
    let text = std::fs::read_to_string(&file)
        .inspect_err(|error| unfit(error))
        .ok()?;
    Settings::read(&text).inspect_err(|error| unfit(error)).ok()
}

/// The plugin while it is enabled. Its fields are dropped in this order: what X-Plane calls
/// goes first.
#[derive(Debug)]
pub(crate) struct Plugin {
    _loop: EveryFrame,
    _taken: TakenCommands,
    _run: Option<Offered>,
    yoke: Option<YokeLink>,
    window: Window,
    displays: Vec<Display>,
    log: Log,
    commands: Commands,
    held: Held,
    servos: Option<Servos>,
    window_shown: bool,
    paused: Option<DataRef>,
    told_paused: Option<bool>,
    instants: Rc<Instants>,
}

impl Plugin {
    /// Takes the displays and the keys of the deck, and looks for its program. `run` is the number of
    /// this run of X-Plane, unless another deck's plugin has offered one already.
    pub(crate) fn enable(sim: Sim, run: NonZeroU64) -> Option<Self> {
        let settings = settings(sim)?;
        let log = Log {
            sim,
            name: settings.name.as_str().into(),
        };
        let (run, offered) = offer(sim, run);
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, settings.port));
        let instants = Rc::new(Instants::new(log.clone(), settings.instants));
        let displays = settings.displays.iter();
        let displays = displays
            .map(|shown| Display::open(&log, &instants, address, (*shown, run)))
            .collect::<Option<Vec<_>>>()?;
        let window = sim.open_window(entry::window())?;
        let names = settings.commands.all().iter();
        let taken = sim.take_commands(names.map(|command| command.name.as_str()), entry::command);
        let (known, all) = (taken.count(), settings.commands.all().len());
        log.line(&format!(
            "waits for the deck at {address}, with {known} of {all} commands, in run {run}"
        ));
        Some(Self {
            _loop: sim.every_frame(entry::frame),
            _taken: taken,
            _run: offered,
            yoke: YokeLink::open(&log, &instants, address, run),
            window,
            displays,
            commands: settings.commands,
            held: Held::default(),
            servos: settings.flies.then(|| Servos::of(sim)).flatten(),
            window_shown: false,
            paused: sim.dataref(PAUSED),
            told_paused: None,
            instants,
            log,
        })
    }

    /// The display of `bezel`.
    pub(crate) fn display(&mut self, bezel: Bezel) -> Option<&mut Display> {
        let mut displays = self.displays.iter_mut();
        displays.find(|display| display.bezel() == bezel)
    }

    /// Goes on, once for every frame.
    ///
    /// X-Plane tells a plugin of the mouse on a screen in the 3D cockpit only where the aircraft
    /// was made for it. In others a click there opens an enlarged view. So as long as the mouse
    /// is over a display of the deck, a window nobody sees takes the clicks, below every other
    /// window.
    pub(crate) fn step(&mut self) {
        for display in &mut self.displays {
            display.step();
        }
        let wanted = self.displays.iter().any(Display::takes_clicks);
        if wanted != self.window_shown {
            self.window_shown = wanted;
            if wanted {
                self.window.show();
            } else {
                self.window.hide();
            }
        }
        if let Some(yoke) = &mut self.yoke {
            yoke.step();
        }
        self.tell_pause();
        self.watch_servos();
    }

    fn tell_pause(&mut self) {
        let paused = self.paused.map(|paused| paused.whole_number() != 0);
        if paused == self.told_paused {
            return;
        }
        self.told_paused = paused;
        for display in &self.displays {
            display.tell(FromCockpit::Paused(paused.unwrap_or_default()));
        }
    }

    /// Gives the pilot the controls back when the deck was killed with the servos engaged.
    fn watch_servos(&mut self) {
        let live = self.displays.iter().any(Display::is_live);
        if let Some(servos) = &mut self.servos
            && servos.let_go(live)
        {
            let line = "the deck is gone: its servos are taken off the controls";
            self.log.line(line);
        }
    }

    /// Takes the mouse button over the invisible window. Only the display that the mouse is on, or
    /// went down on, does something with it.
    pub(crate) fn click(&mut self, status: c_int) {
        for display in &mut self.displays {
            display.click(status);
        }
    }

    /// Takes the mouse wheel over the invisible window.
    pub(crate) fn wheel(&mut self, rows: c_int) {
        for display in &mut self.displays {
            display.wheel(rows);
        }
    }

    /// Takes a phase of the command at `index`, and says whether X-Plane is to have it.
    pub(crate) fn command(&mut self, index: usize, phase: c_int) -> bool {
        let seen = Stamp::now();
        let Some(command) = self.commands.all().get(index) else {
            return true;
        };
        let taken = match phase {
            COMMAND_BEGIN => {
                let displays = &self.displays;
                self.held.begin(index, command, |place| {
                    let mut displays = displays.iter();
                    displays.any(|display| display.place() == place && display.is_shown())
                })
            }
            COMMAND_END => self.held.end(index, command),
            _ => self.held.go_on(index),
        };
        if let Taken::Yes(Some(hand)) = taken {
            self.tell_hand(hand);
            if phase == COMMAND_BEGIN {
                self.instants.key(&command.name, seen);
            }
        }
        taken == Taken::No
    }

    /// Hears a phase of the command of the yoke at `index`.
    pub(crate) fn yoke(&mut self, index: usize, phase: c_int) {
        if let Some(yoke) = &mut self.yoke {
            yoke.command(index, phase);
        }
    }

    /// Tells the deck of a hand, over the link of its display if that has one. A key of the
    /// autopilot may be beside a display that the deck does not have.
    fn tell_hand(&self, hand: Hand) {
        let mut linked = self.displays.iter().filter(|display| display.is_linked());
        let own = linked.clone().find(|display| display.place() == hand.place);
        if let Some(display) = own.or_else(|| linked.next()) {
            display.tell(FromCockpit::Hand(hand));
        }
    }

    /// X-Plane has placed the aircraft at an airport.
    pub(crate) fn begin_flight(&mut self) {
        self.log.line("a flight begins");
        self.let_go();
    }

    /// Nothing on the yoke is held any more.
    fn let_go(&mut self) {
        if let Some(yoke) = &mut self.yoke {
            yoke.let_go();
        }
    }

    /// Lets go of the displays and the yoke when another aircraft comes.
    pub(crate) fn change_aircraft(&mut self) {
        self.let_go();
        for display in &mut self.displays {
            display.change_aircraft();
        }
    }
}

/// The number of this run of X-Plane: the one that another deck's plugin offers, or `run`, which is
/// offered from now on.
fn offer(sim: Sim, run: NonZeroU64) -> (NonZeroU64, Option<Offered>) {
    let theirs = sim.dataref(RUN).map(DataRef::whole_number);
    let theirs = theirs.and_then(|run| NonZeroU64::new(u64::try_from(run).ok()?));
    if let Some(theirs) = theirs.filter(|run| run.get() <= LARGEST_RUN) {
        return (theirs, None);
    }
    let number = c_int::try_from(run.get()).ok();
    let offered = number.and_then(|number| sim.offer(RUN, entry::number, number));
    if offered.is_none() {
        sim.log("X-Plane does not take the number of its run");
    }
    (run, offered)
}
