// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The keys and knobs around X-Plane's displays.
//!
//! X-Plane has a command for each, with a begin and an end, so a key is pressed, held and let go. A
//! knob has two commands, one for each way, and each begin turns it by a detent.

#[cfg(test)]
mod tests;

use cockpit_link::{Control, Direction, Key, Place, Ring, TwoRings};

use crate::Bezel;
use crate::names::BACKUP_KEY;

/// What a command does to its control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    /// Presses it for as long as the command lasts.
    Press,
    /// Turns it by so many detents, clockwise above zero.
    Turn(i16),
    /// Pushes it to a side for as long as the command lasts.
    Tilt(Direction),
}

/// A command of X-Plane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The name X-Plane knows it by.
    pub name: String,
    /// Where the control is.
    pub place: Place,
    /// Which it is.
    pub control: Control,
    /// What happens to it.
    pub does: Does,
    /// It belongs to the autopilot, whose keys an aircraft may have beside any display. They are
    /// taken as soon as one display of the deck is shown.
    pub anywhere: bool,
}

/// The commands that a deck takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commands(Vec<Command>);

const fn small(knob: TwoRings) -> Control {
    Control::Knob(knob, Ring::Small)
}

const fn large(knob: TwoRings) -> Control {
    Control::Knob(knob, Ring::Large)
}

/// The names of what turns, without the way.
const TURNED: [(&str, Control); 14] = [
    ("nvol", Control::Key(Key::NavVolume)),
    ("cvol", Control::Key(Key::ComVolume)),
    ("nav_outer", large(TwoRings::Nav)),
    ("nav_inner", small(TwoRings::Nav)),
    ("com_outer", large(TwoRings::Com)),
    ("com_inner", small(TwoRings::Com)),
    ("baro", large(TwoRings::SettingAndCourse)),
    ("crs", small(TwoRings::SettingAndCourse)),
    ("fms_outer", large(TwoRings::Pages)),
    ("fms_inner", small(TwoRings::Pages)),
    ("hdg", Control::Key(Key::Heading)),
    ("alt_outer", large(TwoRings::Altitude)),
    ("alt_inner", small(TwoRings::Altitude)),
    ("range", Control::Key(Key::Stick)),
];

/// What is pressed.
const PRESSED: [(&str, Control); 16] = [
    ("nvol", Control::Key(Key::NavVolume)),
    ("cvol", Control::Key(Key::ComVolume)),
    ("nav_ff", Control::Key(Key::NavTransfer)),
    ("com_ff", Control::Key(Key::ComTransfer)),
    ("nav12", small(TwoRings::Nav)),
    ("com12", small(TwoRings::Com)),
    ("crs_sync", small(TwoRings::SettingAndCourse)),
    ("cursor", small(TwoRings::Pages)),
    ("hdg_sync", Control::Key(Key::Heading)),
    ("pan_push", Control::Key(Key::Stick)),
    ("direct", Control::Key(Key::DirectTo)),
    ("menu", Control::Key(Key::Menu)),
    ("fpl", Control::Key(Key::FlightPlan)),
    ("proc", Control::Key(Key::Procedures)),
    ("ent", Control::Key(Key::Enter)),
    ("clr", Control::Key(Key::Clear)),
];

/// The keys of the autopilot.
const MODES: [(&str, Key); 13] = [
    ("ap", Key::Autopilot),
    ("fd", Key::Director),
    ("hdg", Key::HeadingMode),
    ("nav", Key::NavMode),
    ("apr", Key::ApproachMode),
    ("alt", Key::AltitudeMode),
    ("vs", Key::VerticalSpeedMode),
    ("vnv", Key::VerticalNavMode),
    ("flc", Key::AirspeedMode),
    ("bc", Key::BackCourseMode),
    ("yd", Key::YawDamper),
    ("nose_up", Key::NoseUp),
    ("nose_down", Key::NoseDown),
];

const PUSHED: [(&str, Direction); 8] = [
    ("pan_up", Direction::Up),
    ("pan_up_right", Direction::UpRight),
    ("pan_right", Direction::Right),
    ("pan_down_right", Direction::DownRight),
    ("pan_down", Direction::Down),
    ("pan_down_left", Direction::DownLeft),
    ("pan_left", Direction::Left),
    ("pan_up_left", Direction::UpLeft),
];

/// How many softkeys there are below each display.
const SOFTKEYS: u8 = 12;

/// The names of the keys of a display without their beginning, and what each does.
fn around() -> Vec<(String, Control, Does, bool)> {
    let mut all = Vec::new();
    for number in 1..=SOFTKEYS {
        let control = Control::Softkey(number);
        all.push((format!("softkey{number}"), control, Does::Press, false));
    }
    for (name, control) in TURNED {
        // Those of the volume are called otherwise.
        let is_volume = name.ends_with("vol");
        let down = if is_volume { "dn" } else { "down" };
        all.push((format!("{name}_up"), control, Does::Turn(1), false));
        all.push((format!("{name}_{down}"), control, Does::Turn(-1), false));
    }
    for (name, control) in PRESSED {
        all.push((name.to_owned(), control, Does::Press, false));
    }
    for (name, key) in MODES {
        all.push((name.to_owned(), Control::Key(key), Does::Press, true));
    }
    for (name, side) in PUSHED {
        let stick = Control::Key(Key::Stick);
        all.push((name.to_owned(), stick, Does::Tilt(side), false));
    }
    all
}

/// The word for the red key of the audio panel.
const BACKUP: &str = "backup";

impl Commands {
    /// Those that a deck `takes`, all where it does not say, but not those that it `leaves` to
    /// X-Plane. It names them as X-Plane does, without what they begin with, and for both displays; a
    /// `*` at the end of a word stands for any ending. `backup` is the red key of the audio panel.
    ///
    /// # Errors
    ///
    /// The first word that names nothing.
    pub fn chosen<'a>(takes: Option<&[&'a str]>, leaves: &[&'a str]) -> Result<Self, &'a str> {
        let around = around();
        let names = |word: &str, name: &str| match word.strip_suffix('*') {
            Some(begins) => name.starts_with(begins),
            None => name == word,
        };
        let is_known =
            |word: &str| names(word, BACKUP) || around.iter().any(|(name, ..)| names(word, name));
        let mut words = takes.unwrap_or_default().iter().chain(leaves);
        if let Some(unknown) = words.find(|word| !is_known(word)) {
            return Err(unknown);
        }
        let is_named = |words: &[&str], name: &str| words.iter().any(|word| names(word, name));
        let is_left = |name: &str| {
            is_named(leaves, name) || takes.is_some_and(|takes| !is_named(takes, name))
        };
        let mut commands = Vec::new();
        for bezel in Bezel::ALL {
            for (name, control, does, anywhere) in &around {
                if is_left(name) {
                    continue;
                }
                commands.push(Command {
                    name: format!("{}{name}", bezel.keys()),
                    place: bezel.place(),
                    control: *control,
                    does: *does,
                    anywhere: *anywhere,
                });
            }
        }
        if !is_left(BACKUP) {
            commands.push(Command {
                name: BACKUP_KEY.to_owned(),
                place: Place::AUDIO,
                control: Control::Key(Key::Backup),
                does: Does::Press,
                anywhere: true,
            });
        }
        Ok(Self(commands))
    }

    /// Every one. Its place in this row is what X-Plane says it by.
    #[must_use]
    pub fn all(&self) -> &[Command] {
        &self.0
    }
}
