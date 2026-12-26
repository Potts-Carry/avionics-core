// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One display of the deck: its picture, its power and the mouse on it.

use std::ffi::c_int;
use std::net::SocketAddr;
use std::num::NonZeroU64;
use std::rc::Rc;
use std::time::{Duration, Instant};

use cockpit_link::{CockpitGreeting, Form, FromCockpit, Label, Phase, Place, Power};
use cockpit_screen::{Glass, Mouse, Screen, Tally};
use cockpit_xplane::{Bezel, Shown, on_picture};

use crate::aim::Aim;
use crate::entry;
use crate::given_way::GivenWay;
use crate::gl::{self, Texture};
use crate::instants::{Fresh, Instants};
use crate::plugin::Log;
use crate::raw::{MOUSE_DOWN, MOUSE_DRAG, MOUSE_UP};
use crate::shared::Shared;
use crate::sim::Device;

/// X-Plane asks for a display in every frame that needs it. After this long it does not.
const ASKED: Duration = Duration::from_secs(1);
/// A picture that cannot be taken is asked for again after this long, and not in every frame: it may
/// be that none can be taken for good.
const ASK_AGAIN: Duration = Duration::from_secs(1);
/// The deck is told of the voltage when it has changed by this share.
const CHANGE: f32 = 0.005;

/// What the display showed when X-Plane asked for it last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shows {
    Deck,
    /// X-Plane's own instrument: there is no present picture of the deck.
    NoPicture,
    /// X-Plane's own instrument, which is dark: there is a picture, but no power.
    NoPower,
}

/// All that decides what is on the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct State {
    shows: Shows,
    asked: bool,
    powered: bool,
    fitted: bool,
}

/// A display. Its fields are dropped in this order: what X-Plane calls goes first.
#[derive(Debug)]
pub(crate) struct Display {
    device: Device,
    screen: Screen,
    texture: Option<Texture>,
    /// The deck's own textures, once they are open.
    shared: Option<Shared>,
    /// Whether the newest picture that came is in one of them, and not in `texture`.
    is_shared: bool,
    /// Whether the newest picture that came is there to be drawn.
    is_filled: bool,
    /// The deck had nothing present when it was last asked.
    was_dark: bool,
    /// What this OpenGL can share has been told.
    offered: bool,
    /// When a picture was asked for again.
    asked_again: Option<Instant>,
    log: Log,
    instants: Rc<Instants>,
    /// The newest picture, until it is drawn.
    fresh: Option<Fresh>,
    shown: Shown,
    mouse: Mouse,
    aim: Option<Aim>,
    linked: bool,
    given_way: GivenWay,
    /// The share of its voltage that the deck knows of.
    told_volts: Option<f32>,
    drawn: Tally,
    filled: Tally,
    taken: Tally,
    asked: Option<Instant>,
    shows: Shows,
    seen: Option<State>,
    told: Option<State>,
    /// What of the mouse the log has told of.
    found: Vec<&'static str>,
}

impl Display {
    /// Takes the display from X-Plane, and looks for the deck at `address`.
    pub(crate) fn open(
        log: &Log,
        instants: &Rc<Instants>,
        address: SocketAddr,
        (shown, run): (Shown, NonZeroU64),
    ) -> Option<Self> {
        let bezel = shown.bezel;
        let greeting = CockpitGreeting {
            place: bezel.place(),
            size: Some(shown.size),
            form: Form::Pixels,
            run: Some(run),
            // The sounds of the deck do not come over the link yet.
            plays_sound: false,
            simulator: Label::new("X-Plane").ok()?,
        };
        let screen = Screen::open(address, greeting)
            .inspect_err(|error| log.line(&format!("no {bezel}: {error}")))
            .ok()?;
        let Some(device) = log.sim.customize(entry::device(bezel)) else {
            log.line(&format!("X-Plane does not let the {bezel} be drawn"));
            return None;
        };
        Some(Self {
            device,
            screen,
            texture: None,
            shared: None,
            is_shared: false,
            is_filled: false,
            was_dark: true,
            offered: false,
            asked_again: None,
            log: log.clone(),
            instants: Rc::clone(instants),
            fresh: None,
            shown,
            mouse: Mouse::new(bezel.texels()),
            aim: Aim::at(log, bezel),
            linked: false,
            given_way: GivenWay::default(),
            told_volts: None,
            drawn: Tally::default(),
            filled: Tally::default(),
            taken: Tally::default(),
            asked: None,
            shows: Shows::NoPicture,
            seen: None,
            told: None,
            found: Vec::new(),
        })
    }

    pub(crate) const fn bezel(&self) -> Bezel {
        self.shown.bezel
    }

    pub(crate) const fn place(&self) -> Place {
        self.shown.bezel.place()
    }

    /// Draws the display, and says whether X-Plane is to draw its own instrument.
    pub(crate) fn draw(&mut self) -> bool {
        let began = Instant::now();
        self.asked = Some(began);
        self.share(began);
        let is_present = match self.screen.look() {
            Glass::Dark => {
                self.was_dark = true;
                false
            }
            Glass::Same => {
                // It may be of one that has come into a texture since, and not of the old one here.
                if std::mem::take(&mut self.was_dark) {
                    self.share(began);
                }
                if self.texture.is_some() && !self.is_shared && !self.is_filled {
                    self.ask_again(began);
                }
                self.is_filled
            }
            // The answer is just being changed. What was dark stays dark for one more frame.
            Glass::Busy => self.is_filled && self.shows != Shows::NoPicture,
            Glass::New(picture) => {
                let sim = self.log.sim;
                let is_first = self.texture.is_none();
                let texture = self.texture.get_or_insert_with(|| Texture::new(sim));
                self.is_filled = texture.fill(&picture);
                let came = picture.came();
                self.fresh = picture.number().map(|number| Fresh { number, came });
                self.is_shared = false;
                self.was_dark = false;
                if self.is_filled {
                    self.screen.give_back(picture);
                    self.filled.add(began.elapsed());
                } else {
                    // The one before must not pass for the present one.
                    self.ask_again(began);
                }
                if is_first {
                    let [_, _, width, height] = gl::viewport();
                    self.log.line(&format!(
                        "the first picture of the {} is there: {}; X-Plane's is {width} x {height}",
                        self.bezel(),
                        self.is_filled
                    ));
                }
                self.is_filled
            }
        };
        // Without power X-Plane's own instrument is what is dark. The deck's would be lit.
        self.shows = match is_present {
            false => Shows::NoPicture,
            true if self.is_powered() => Shows::Deck,
            true => Shows::NoPower,
        };
        let ours = self.shows == Shows::Deck;
        if ours {
            let texels = self.shown.bezel.texels();
            match (&self.shared, &self.texture) {
                (Some(shared), _) if self.is_shared => shared.draw(texels),
                (_, Some(texture)) => texture.draw(texels),
                _ => {}
            }
            self.drawn.add(began.elapsed());
            if let Some(fresh) = self.fresh.take() {
                self.instants.drawn(self.bezel(), fresh);
            }
        }
        !ours
    }

    /// Does what the deck asks about its textures. This is for a draw callback only.
    fn share(&mut self, began: Instant) {
        let bezel = self.bezel();
        if !self.offered {
            self.offered = true;
            self.log.line(&gl::offer());
            if let Some(device) = gl::sharing() {
                self.screen.tell(FromCockpit::Device(device));
            }
        }
        let came = self.screen.came();
        if came.ended {
            // The pictures of that link are over, wherever they are.
            self.shared = None;
            self.is_shared = false;
            self.is_filled = false;
        }
        if let Some(offered) = came.offer {
            let opened = Shared::open(self.log.sim, &offered, self.shown.size);
            let opened = opened.inspect_err(|why| {
                let line = format!("the {bezel} goes on through main memory: {why}");
                self.log.line(&line);
            });
            self.shared = opened.ok();
            self.screen.answer(offered.link, self.shared.is_some());
        }
        let Some(shared) = &mut self.shared else {
            return;
        };
        if let Some(newest) = came.ready.last() {
            if shared.is_empty() {
                let line = format!("the {bezel} stays in the graphics processor's memory");
                self.log.line(&line);
            }
            self.is_shared = true;
            // One that cannot be taken is not here, and the one before must not pass for it.
            self.is_filled = shared.take(&came.ready) == Some(newest.number);
            if self.is_filled {
                self.screen.tell(FromCockpit::Shown(newest.number));
                self.fresh = Some(Fresh {
                    number: newest.number,
                    came: None,
                });
            }
            self.taken.add(began.elapsed());
        }
        for texture in shared.freed() {
            self.screen.free(shared.link(), texture);
        }
    }

    /// Asks for the picture that could not be taken, unless that was done just before.
    fn ask_again(&mut self, now: Instant) {
        let is_due = |at: Instant| now.saturating_duration_since(at) >= ASK_AGAIN;
        if self.asked_again.is_none_or(is_due) {
            self.asked_again = Some(now);
            self.screen.tell(FromCockpit::WantsWhole);
        }
    }

    /// Whether it has power. One that is not in the aircraft, but in a window, always has.
    fn is_powered(&self) -> bool {
        self.device.volts_ratio() != 0.0
    }

    /// Whether the deck is on the display of this aircraft, so that hands on it are the deck's.
    pub(crate) fn is_shown(&self) -> bool {
        self.is_live() && self.device.is_fitted()
    }

    /// Whether there is a present picture.
    pub(crate) fn is_live(&self) -> bool {
        self.is_filled && self.screen.is_live()
    }

    /// Whether the deck can be told something.
    pub(crate) fn is_linked(&self) -> bool {
        self.screen.is_linked()
    }

    /// Tells the deck something.
    pub(crate) fn tell(&self, message: FromCockpit) {
        self.screen.tell(message);
    }

    /// Goes on, once for every frame.
    pub(crate) fn step(&mut self) {
        self.tell_power();
        let is_shown = self.is_shown();
        self.point(is_shown);
        if !is_shown {
            self.lift(Phase::Cancelled);
        }
        self.log_link();
        self.given_way
            .step(&self.screen, &self.log, self.shown.bezel);
        self.log_state();
    }

    /// Tells the deck of the supply, whatever the display shows: a deck that is dark for want of
    /// power has to hear of it when it is back.
    fn tell_power(&mut self) {
        let volts = self.device.volts_ratio();
        let is_same = self
            .told_volts
            .is_some_and(|told| (told - volts).abs() < CHANGE && (told > 0.0) == (volts > 0.0));
        if is_same {
            return;
        }
        self.told_volts = Some(volts);
        // Below zero the aircraft has no such display.
        self.tell(FromCockpit::Power(if volts >= 0.0 {
            Power::Share(volts)
        } else {
            Power::Unknown
        }));
    }

    fn log_link(&mut self) {
        let linked = self.screen.is_linked();
        if linked == self.linked {
            return;
        }
        self.linked = linked;
        let why = self.screen.take_news();
        let why = why.map_or_else(String::new, |error| format!(": {error}"));
        let bezel = self.bezel();
        self.log.line(&if linked {
            format!("the deck is there for the {bezel}")
        } else {
            format!("the deck is gone from the {bezel}{why}")
        });
    }

    /// Tells the log what the display shows and why, whenever that changes and is the same in the
    /// next frame: the power may change between this and the drawing.
    fn log_state(&mut self) {
        let state = State {
            shows: self.shows,
            asked: self.asked.is_some_and(|at| at.elapsed() < ASKED),
            powered: self.is_powered(),
            fitted: self.device.is_fitted(),
        };
        let settled = self.seen.replace(state) == Some(state);
        if !settled || self.told == Some(state) {
            return;
        }
        self.told = Some(state);
        let what = match state.shows {
            Shows::Deck => "the deck",
            Shows::NoPicture => "X-Plane's own, without a present picture of the deck",
            Shows::NoPower => "X-Plane's own, for it has no power",
        };
        let (asked, fitted) = (state.asked, state.fitted);
        let ratio = self.device.volts_ratio();
        self.log.line(&format!(
            "the {} shows {what}; X-Plane asks for it: {asked}, has it: {fitted}, volts: {ratio:.3} of nominal",
            self.bezel()
        ));
    }

    /// Tells the log of something the first time.
    fn log_once(&mut self, what: &'static str, more: &str) {
        if !self.found.contains(&what) {
            self.found.push(what);
            let bezel = self.bezel();
            self.log.line(&format!("the {bezel}: {what}, {more}"));
        }
    }

    /// Notes where the mouse is on the display, if the deck is on it and it has power.
    fn point(&mut self, is_shown: bool) {
        let lit = is_shown && self.is_powered();
        let told = lit.then(|| self.device.under_mouse()).flatten();
        if let Some([x, y]) = told {
            self.log_once("X-Plane tells of the mouse", &format!("{x}, {y}"));
        }
        let aim = self.aim.as_mut().filter(|_| lit && told.is_none());
        let aimed = aim.and_then(Aim::texel);
        if let Some([x, y]) = aimed {
            self.log_once("the mouse is on it in the 3D cockpit", &format!("{x}, {y}"));
        }
        self.mouse.point(told.or(aimed));
    }

    /// Whether clicks are for the display.
    pub(crate) const fn takes_clicks(&self) -> bool {
        self.mouse.takes_clicks()
    }

    fn lift(&mut self, phase: Phase) {
        let said = self.mouse.lift(phase);
        self.say(said);
    }

    fn say(&self, said: Option<FromCockpit>) {
        if let Some(said) = said {
            self.tell(on_picture(said, self.bezel().texels(), self.shown.size));
        }
    }

    /// Takes the mouse button where the mouse is, if that is on the display.
    pub(crate) fn click(&mut self, status: c_int) {
        self.point(self.is_shown());
        self.button(status);
    }

    /// Takes the mouse button at a texel, where X-Plane tells of it, and says whether it was for
    /// the deck. In a window of its own the display shows the deck without an aircraft that has it.
    pub(crate) fn touch(&mut self, texel: [c_int; 2], status: c_int) -> bool {
        if !self.is_live() {
            return false;
        }
        self.mouse.point(Some(texel));
        self.button(status);
        true
    }

    fn button(&mut self, status: c_int) {
        match status {
            MOUSE_DOWN => {
                let said = self.mouse.press();
                self.say(said);
            }
            MOUSE_DRAG => self.say(self.mouse.drag()),
            MOUSE_UP => self.lift(Phase::Up),
            _ => {}
        }
    }

    /// Takes the mouse wheel where the mouse is, if that is on the display.
    pub(crate) fn wheel(&mut self, rows: c_int) {
        self.point(self.is_shown());
        let said = self.mouse.turn_wheel(rows);
        if said.is_some() {
            self.log_once("the wheel is turned in the 3D cockpit", &rows.to_string());
        }
        self.say(said);
    }

    /// Takes the mouse wheel at a texel, where X-Plane tells of it, and says whether it was for the
    /// deck.
    pub(crate) fn wheel_at(&mut self, texel: [c_int; 2], rows: c_int) -> bool {
        if !self.is_live() {
            return false;
        }
        self.mouse.point(Some(texel));
        self.log_once("the wheel is turned on the enlarged one", &rows.to_string());
        self.say(self.mouse.turn_wheel(rows));
        true
    }

    /// Lets go of the display when another aircraft comes.
    pub(crate) fn change_aircraft(&mut self) {
        self.lift(Phase::Cancelled);
        if let Some(aim) = &mut self.aim {
            aim.forget();
        }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        let (bezel, drawn, filled) = (self.bezel(), self.drawn, self.filled);
        self.log.line(&format!("drew the {bezel} {drawn}"));
        let line = format!("of these with a new picture {filled}");
        self.log.line(&line);
        let line = format!("and with one that is shared {}", self.taken);
        self.log.line(&line);
    }
}
