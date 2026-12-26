// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a deck tells the plugin of itself, in a file beside it.

#[cfg(test)]
mod tests;

use cockpit_link::LARGEST;

use crate::{Bezel, Commands};

/// The longest name of a deck, bytes.
const LONGEST_NAME: usize = 32;

/// The settings of a deck. They are lines of a word, `=` and what it is; `#` begins a remark:
///
/// ```text
/// # The deck this plugin shows.
/// name = A deck
/// port = 48100
/// display = left 1024 768
/// display = right 1024 768
/// takes = softkey* baro_*
/// leaves = softkey12
/// autopilot = yes
/// instants = yes
/// ```
///
/// `display` names the side and the size of the picture in pixels. `takes` names the keys that the
/// deck takes, all where it is missing, and `leaves` those of them that stay X-Plane's after all.
/// Both name them as [`Commands::chosen`] says. `autopilot` says whether the deck moves the servos,
/// `no` where it is missing: only then does the plugin let go of servos that it left engaged.
/// `instants` says whether the log tells when a key was pressed and when the pictures after it came,
/// and every command of the yoke, `no` where it is missing. It is for measuring.
///
/// The port is best one below 49152: a system gives those from there on to any program that asks
/// for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// What the deck is called in the log.
    pub name: String,
    /// The port of this computer at which it waits.
    pub port: u16,
    /// The displays that it has, one at least.
    pub displays: Vec<Shown>,
    /// The keys that it takes.
    pub commands: Commands,
    /// Whether it moves the servos of the autopilot.
    pub flies: bool,
    /// Whether the log tells of the instants of keys and pictures.
    pub instants: bool,
}

/// A display of a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// Which one of X-Plane's it takes.
    pub bezel: Bezel,
    /// The size of its picture, across and down.
    pub size: [u16; 2],
}

/// Why the settings cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    /// A line is none of those that there are.
    #[error("line {0} is no setting")]
    Unknown(usize),
    /// What a line says cannot be.
    #[error("line {line}: this cannot be the {setting}")]
    Wrong {
        /// Which line, from 1.
        line: usize,
        /// What it sets.
        setting: &'static str,
    },
    /// Something is set twice.
    #[error("line {0} sets again what is set before")]
    Twice(usize),
    /// Something is not set.
    #[error("the {0} is missing")]
    Missing(&'static str),
    /// There is no key of this name.
    #[error("there is no key {0:?}")]
    NoKey(String),
}

/// What the lines have said so far.
#[derive(Default)]
struct Lines<'a> {
    name: Option<&'a str>,
    port: Option<u16>,
    displays: Vec<Shown>,
    takes: Option<&'a str>,
    leaves: Option<&'a str>,
    flies: Option<bool>,
    instants: Option<bool>,
}

impl<'a> Lines<'a> {
    /// Takes a line. Says whether it was said before.
    fn take(&mut self, line: usize, text: &'a str) -> Result<bool, SettingsError> {
        let (setting, value) = text.split_once('=').ok_or(SettingsError::Unknown(line))?;
        let value = value.trim();
        let wrong = |setting| SettingsError::Wrong { line, setting };
        Ok(match setting.trim() {
            "name" => {
                let is_long = !(1..=LONGEST_NAME).contains(&value.len());
                if is_long || value.chars().any(char::is_control) {
                    return Err(wrong("name"));
                }
                self.name.replace(value).is_some()
            }
            "port" => {
                let port = value.parse::<u16>().ok().filter(|port| *port > 0);
                let port = port.ok_or_else(|| wrong("port"))?;
                self.port.replace(port).is_some()
            }
            "display" => {
                let shown = display(value).ok_or_else(|| wrong("display"))?;
                let is_twice = self.displays.iter().any(|other| other.bezel == shown.bezel);
                self.displays.push(shown);
                is_twice
            }
            "takes" => self.takes.replace(value).is_some(),
            "leaves" => self.leaves.replace(value).is_some(),
            "autopilot" => {
                let flies = yes(value).ok_or_else(|| wrong("autopilot"))?;
                self.flies.replace(flies).is_some()
            }
            "instants" => {
                let instants = yes(value).ok_or_else(|| wrong("instants"))?;
                self.instants.replace(instants).is_some()
            }
            _ => return Err(SettingsError::Unknown(line)),
        })
    }
}

impl Settings {
    /// Reads the text of the file.
    ///
    /// # Errors
    ///
    /// When it is not what a deck can be.
    pub fn read(text: &str) -> Result<Self, SettingsError> {
        let mut lines = Lines::default();
        for (index, text) in text.lines().enumerate() {
            let line = index.saturating_add(1);
            let text = text.split('#').next().unwrap_or_default().trim();
            if !text.is_empty() && lines.take(line, text)? {
                return Err(SettingsError::Twice(line));
            }
        }
        if lines.displays.is_empty() {
            return Err(SettingsError::Missing("display"));
        }
        let takes = lines.takes.map(words);
        let leaves = lines.leaves.map(words).unwrap_or_default();
        let commands = Commands::chosen(takes.as_deref(), &leaves);
        Ok(Self {
            name: lines.name.ok_or(SettingsError::Missing("name"))?.to_owned(),
            port: lines.port.ok_or(SettingsError::Missing("port"))?,
            displays: lines.displays,
            flies: lines.flies.unwrap_or_default(),
            instants: lines.instants.unwrap_or_default(),
            commands: commands.map_err(|word| SettingsError::NoKey(word.to_owned()))?,
        })
    }
}

fn yes(value: &str) -> Option<bool> {
    match value {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

/// The side and the size of a display.
fn display(value: &str) -> Option<Shown> {
    let mut words = value.split_whitespace();
    let bezel = match words.next()? {
        "left" => Bezel::Left,
        "right" => Bezel::Right,
        _ => return None,
    };
    let mut side = || {
        let side = words.next()?.parse::<u16>().ok()?;
        (1..=LARGEST).contains(&side).then_some(side)
    };
    let size = [side()?, side()?];
    words.next().is_none().then_some(Shown { bezel, size })
}
