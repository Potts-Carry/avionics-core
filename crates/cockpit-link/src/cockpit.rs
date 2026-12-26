// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the cockpit sends.
//!
//! Its kinds have the numbers 65 to 126. Kept free for what is not written yet: 77 for the answer to
//! a claim of the controls, 78 for a sound that has ended or was acknowledged.

use core::num::NonZeroU64;

use crate::bytes::{Fields, Packet};
use crate::deck::{CLOSING, read_texture};
use crate::picture::read_number;
use crate::{Fault, Hand, Head, Phase, Reason, Yoke};

const HERE: u8 = 65;
const PAUSED: u8 = 66;
const POWER: u8 = 67;
const BRIGHTNESS: u8 = 68;
const SHOWN: u8 = 69;
const WHOLE: u8 = 70;
const HAND: u8 = 71;
const TOUCH: u8 = 72;
const WHEEL: u8 = 73;
const DEVICE: u8 = 74;
const OPENED: u8 = 75;
const FREE: u8 = 76;
const YOKE: u8 = 79;

pub(crate) const fn is_kind(kind: u8) -> bool {
    matches!(kind, HERE..=FREE | YOKE | CLOSING)
}

/// What a graphics processor is known by in every program that uses it.
pub type Device = [u8; 16];

/// What a cockpit knows of the supply of a unit. The deck decides from it whether the unit works.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Power {
    /// Nothing.
    Unknown,
    /// Only whether it is there.
    Switched(bool),
    /// Its volts.
    Volts(f32),
    /// Its share of the voltage it should have, 1 for all of it.
    Share(f32),
}

impl Power {
    fn body(self) -> Packet {
        let (kind, number) = match self {
            Self::Unknown => (0, 0.0),
            Self::Switched(on) => (1, f32::from(u8::from(on))),
            Self::Volts(volts) => (2, volts),
            Self::Share(share) => (3, share),
        };
        with_numbers(Packet::EMPTY.with(&[kind]), &[number])
    }

    fn read(fields: &mut Fields<'_>) -> Result<Self, Fault> {
        Ok(match (fields.byte()?, fields.number()?) {
            (0, _) => Self::Unknown,
            (1, number) => Self::Switched(number > 0.0),
            (2, volts) => Self::Volts(volts),
            (3, share) => Self::Share(share),
            _ => return Err(Fault::Wrong("a supply cannot be told like this")),
        })
    }
}

/// A message of the cockpit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FromCockpit {
    /// It is still there.
    Here,
    /// Whether the simulator is paused, as it says itself and not because its clock stands still.
    Paused(bool),
    /// The supply of the unit at this place.
    Power(Power),
    /// How bright the display is set, 0 to 1. It says nothing about the power.
    Brightness(f32),
    /// The picture of this number is on the screen. A deck sends no more than the cockpit can take,
    /// and sees how long it took.
    Shown(NonZeroU64),
    /// The picture that the last one builds on is not there: a whole one is wanted.
    WantsWhole,
    /// A hand on a control.
    Hand(Hand),
    /// A finger on the picture.
    Touch {
        /// Which finger, a number that is kept while it touches.
        finger: u8,
        /// How it moves.
        phase: Phase,
        /// Where, in pixels of the picture from the top left.
        at: [f32; 2],
    },
    /// The wheel of a mouse over the picture.
    Wheel {
        /// Where, in pixels of the picture from the top left.
        at: [f32; 2],
        /// By how many rows, away from the hand above zero.
        rows: f32,
    },
    /// It can open textures of this graphics processor.
    Device(Device),
    /// Whether it has opened those that were offered.
    Opened(bool),
    /// It has done with this texture, from 0 in the order of the offer.
    Free(u8),
    /// A button or a switch of the yoke.
    Yoke(Yoke),
    /// The cockpit closes the link. What is held at its place is let go without having meant
    /// anything, as after an end without a word.
    Closing(Reason),
}

impl FromCockpit {
    /// The message.
    #[must_use]
    pub fn packet(&self) -> Packet {
        let empty = Packet::EMPTY;
        let (kind, body) = match self {
            Self::Here => (HERE, empty),
            Self::Paused(paused) => (PAUSED, empty.with(&[u8::from(*paused)])),
            Self::Power(power) => (POWER, power.body()),
            Self::Brightness(level) => (BRIGHTNESS, with_numbers(empty, &[*level])),
            Self::Shown(number) => (SHOWN, empty.with(&number.get().to_le_bytes())),
            Self::WantsWhole => (WHOLE, empty),
            Self::Hand(hand) => (HAND, hand.body()),
            Self::Touch { finger, phase, at } => {
                let body = empty.with(&[*finger, phase.number()]);
                (TOUCH, with_numbers(body, at))
            }
            Self::Wheel { at, rows } => (WHEEL, with_numbers(with_numbers(empty, at), &[*rows])),
            Self::Device(device) => (DEVICE, empty.with(device)),
            Self::Opened(opened) => (OPENED, empty.with(&[u8::from(*opened)])),
            Self::Free(texture) => (FREE, empty.with(&[*texture])),
            Self::Yoke(yoke) => (YOKE, yoke.body()),
            Self::Closing(reason) => (CLOSING, empty.with(&[reason.number()])),
        };
        // A deck that does not know one of these does nothing wrong.
        let matters = !matches!(
            self,
            Self::Here | Self::Brightness(_) | Self::Shown(_) | Self::Wheel { .. } | Self::Yoke(_)
        );
        Head::before(kind, matters, &body, 0)
    }

    /// Reads the fields of a message whose head has been read. None if it is not known here and is
    /// passed over.
    ///
    /// # Errors
    ///
    /// When it says what cannot be.
    pub fn read(head: &Head, fields: &[u8]) -> Result<Option<Self>, Fault> {
        let mut fields = Fields(fields);
        Ok(Some(match head.kind {
            HERE => Self::Here,
            PAUSED => Self::Paused(fields.flag()?),
            POWER => Self::Power(Power::read(&mut fields)?),
            BRIGHTNESS => {
                let level = fields.number()?;
                if !(0.0..=1.0).contains(&level) {
                    return Err(Fault::Wrong("a display cannot be this bright"));
                }
                Self::Brightness(level)
            }
            SHOWN => Self::Shown(read_number(&mut fields)?),
            WHOLE => Self::WantsWhole,
            HAND => Self::Hand(Hand::read(&mut fields)?),
            TOUCH => Self::Touch {
                finger: fields.byte()?,
                phase: Phase::of(fields.byte()?)
                    .ok_or(Fault::Wrong("a finger cannot move like this"))?,
                at: [fields.number()?, fields.number()?],
            },
            WHEEL => Self::Wheel {
                at: [fields.number()?, fields.number()?],
                rows: fields.number()?,
            },
            DEVICE => Self::Device(fields.array()?),
            OPENED => Self::Opened(fields.flag()?),
            FREE => Self::Free(read_texture(&mut fields)?),
            YOKE => match Yoke::read(&mut fields)? {
                Some(yoke) => Self::Yoke(yoke),
                None => return Ok(None),
            },
            CLOSING => Self::Closing(Reason::of(fields.byte()?)),
            _ => return Ok(None),
        }))
    }
}

fn with_numbers(mut body: Packet, numbers: &[f32]) -> Packet {
    for number in numbers {
        body = body.with(&number.to_le_bytes());
    }
    body
}
