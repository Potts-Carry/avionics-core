// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What each end says first.
//!
//! A greeting has the same beginning in every version there will be: [`MARK`], the lowest and the
//! highest version, and the length of what follows. So two ends that have none in common can still
//! say which ones they speak.

use core::fmt;
use core::num::NonZeroU64;

use avionics_base::memory::List;

use crate::bytes::{Fields, Packet};
use crate::{Fault, Form, LARGEST, LONGEST_BODY, Label, Place};

/// The first bytes of either end. They are those of the core and of no deck.
pub const MARK: [u8; 8] = *b"avncklnk";
/// How many bytes of a greeting are read first.
pub const OPENING: usize = 14;
/// The most places of a deck.
pub const MOST_PLACES: usize = 16;

/// The versions that an end speaks, from the lowest to the highest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versions {
    lowest: u16,
    highest: u16,
}

impl Versions {
    /// Those of this crate.
    pub const OURS: Self = Self {
        lowest: 1,
        highest: 1,
    };

    /// From `lowest` to `highest`, if there is one. There is no version 0.
    #[must_use]
    pub const fn new(lowest: u16, highest: u16) -> Option<Self> {
        if lowest == 0 || lowest > highest {
            return None;
        }
        Some(Self { lowest, highest })
    }

    /// The highest version that both speak. Both ends come to the same one.
    #[must_use]
    pub fn common(self, other: Self) -> Option<u16> {
        let highest = self.highest.min(other.highest);
        (highest >= self.lowest.max(other.lowest)).then_some(highest)
    }
}

impl fmt::Display for Versions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} to {}", self.lowest, self.highest)
    }
}

/// The beginning of a greeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opening {
    versions: Versions,
    length: usize,
}

impl Opening {
    /// Reads the first bytes of the other end.
    ///
    /// # Errors
    ///
    /// When it is none of us, or says what cannot be.
    pub fn read(bytes: [u8; OPENING]) -> Result<Self, Fault> {
        let mut fields = Fields(&bytes);
        if fields.array()? != MARK {
            return Err(Fault::Foreign);
        }
        let versions = Versions::new(fields.u16()?, fields.u16()?);
        let versions = versions.ok_or(Fault::Wrong("an end speaks no version"))?;
        let length = usize::from(fields.u16()?);
        if length > LONGEST_BODY {
            return Err(Fault::Wrong("a greeting is too long"));
        }
        Ok(Self { versions, length })
    }

    /// The version to go on with, for an end that speaks `own`.
    ///
    /// # Errors
    ///
    /// When there is none in common.
    pub fn agree(&self, own: Versions) -> Result<u16, Fault> {
        let other = self.versions;
        own.common(other).ok_or(Fault::NoVersion { own, other })
    }

    /// How many bytes follow, [`LONGEST_BODY`] at most.
    #[must_use]
    pub const fn length(&self) -> usize {
        self.length
    }
}

/// What the cockpit says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CockpitGreeting {
    /// Which place the link is for.
    pub place: Place,
    /// The size of the pictures it wants, across and down, each 1 to [`LARGEST`]. None for a place
    /// without a picture.
    pub size: Option<[u16; 2]>,
    /// The form of the pixels it takes.
    pub form: Form,
    /// The run of the simulator, a number made anew whenever it starts. None if the cockpit cannot
    /// know it, which the deck writes in its log.
    pub run: Option<NonZeroU64>,
    /// It can play the sounds of the deck.
    pub plays_sound: bool,
    /// What the simulator is called, for the log.
    pub simulator: Label,
}

impl CockpitGreeting {
    /// The greeting of an end that speaks `versions`.
    #[must_use]
    pub fn packet(&self, versions: Versions) -> Packet {
        let body = Packet::EMPTY
            .with(&[self.place.0])
            .with_pair(self.size.unwrap_or_default())
            .with(&[self.form.number()])
            .with(&self.run.map_or(0, NonZeroU64::get).to_le_bytes())
            .with(&[u8::from(self.plays_sound)])
            .with_label(&self.simulator);
        greeting(versions, &body)
    }

    /// Reads what follows an [`Opening`].
    ///
    /// # Errors
    ///
    /// When it says what cannot be.
    pub fn read(body: &[u8]) -> Result<Self, Fault> {
        let mut fields = Fields(body);
        Ok(Self {
            place: Place(fields.byte()?),
            size: match fields.pair()? {
                [0, 0] => None,
                size if size.iter().all(|side| (1..=LARGEST).contains(side)) => Some(size),
                _ => return Err(Fault::Wrong("a picture cannot be of this size")),
            },
            form: Form::read(&mut fields)?,
            run: NonZeroU64::new(fields.u64()?),
            plays_sound: fields.flag()?,
            simulator: fields.label()?,
        })
    }
}

/// Who plays the sounds of the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Player {
    /// The deck itself, or the cockpit at another place.
    Elsewhere,
    /// The cockpit at this place. A deck says so on one link at most, and only to a cockpit that
    /// can. When that link ends, the deck plays them itself.
    Here,
}

/// What the deck says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckGreeting {
    /// Who plays its sounds.
    pub player: Player,
    /// What it is called, for the log.
    pub deck: Label,
    /// The places it has something for.
    pub places: List<Place, MOST_PLACES>,
}

impl DeckGreeting {
    /// The greeting of an end that speaks `versions`.
    #[must_use]
    pub fn packet(&self, versions: Versions) -> Packet {
        // There are 16 at most.
        let count = u8::try_from(self.places.len()).unwrap_or(u8::MAX);
        let mut body = Packet::EMPTY
            .with(&[u8::from(self.player == Player::Here)])
            .with_label(&self.deck)
            .with(&[count]);
        for place in self.places.iter() {
            body = body.with(&[place.0]);
        }
        greeting(versions, &body)
    }

    /// Reads what follows an [`Opening`].
    ///
    /// # Errors
    ///
    /// When it says what cannot be.
    pub fn read(body: &[u8]) -> Result<Self, Fault> {
        let mut fields = Fields(body);
        let player = if fields.flag()? {
            Player::Here
        } else {
            Player::Elsewhere
        };
        let deck = fields.label()?;
        let mut places = List::new();
        for _ in 0..fields.byte()? {
            let more = places.push(Place(fields.byte()?));
            more.map_err(|_| Fault::Wrong("a deck has too many places"))?;
        }
        Ok(Self {
            player,
            deck,
            places,
        })
    }
}

fn greeting(versions: Versions, body: &Packet) -> Packet {
    let body = body.as_bytes();
    // It has less than a hundred bytes.
    let length = u16::try_from(body.len()).unwrap_or(u16::MAX);
    Packet::EMPTY
        .with(&MARK)
        .with_pair([versions.lowest, versions.highest])
        .with(&length.to_le_bytes())
        .with(body)
}
