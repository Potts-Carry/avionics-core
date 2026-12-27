// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What lets a station in, and what a host answers to it. Both stand in the tail of a greeting.

use std::fmt;
use std::time::Duration;

use glass_pairing::{Answer, Pairing, Token};

use crate::error::LinkError;

/// What a station has to be let in with.
#[derive(Clone, PartialEq, Eq)]
pub enum Pass {
    /// Nothing yet. The host then shows its code.
    Nothing,
    /// The code that the crew has read on the computer of the host.
    Code(String),
    /// What the station was [given](crate::Station::token) when it was let in before.
    Token(Token),
}

/// The code is not told, so that no log has it.
impl fmt::Debug for Pass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Nothing => "Nothing",
            Self::Code(_) => "Code(..)",
            Self::Token(_) => "Token(..)",
        })
    }
}

/// Why a host does not let a station in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    NotPaired,
    WrongCode,
    /// For so many seconds no code is looked at.
    Paused(u8),
    Closed,
}

impl Refusal {
    pub(crate) const fn bytes(self) -> [u8; 2] {
        match self {
            Self::NotPaired => [0, 0],
            Self::WrongCode => [1, 0],
            Self::Paused(seconds) => [2, seconds],
            Self::Closed => [3, 0],
        }
    }

    /// The refusal that `bytes` are. One that is not known here is one all the same.
    pub(crate) fn read(bytes: &[u8]) -> Self {
        match bytes {
            [1, ..] => Self::WrongCode,
            [2, seconds, ..] => Self::Paused(*seconds),
            [3, ..] => Self::Closed,
            _ => Self::NotPaired,
        }
    }

    pub(crate) fn error(self) -> LinkError {
        match self {
            Self::NotPaired => LinkError::NotPaired,
            Self::WrongCode => LinkError::WrongCode,
            Self::Paused(seconds) => LinkError::Paused(Duration::from_secs(seconds.into())),
            Self::Closed => LinkError::Closed,
        }
    }
}

/// Lets the station with this pass in, or does not.
pub(crate) fn admit(
    pairing: &mut Pairing,
    pass: &Pass,
    now: std::time::Instant,
) -> Result<Token, Refusal> {
    match pass {
        Pass::Token(token) if pairing.is_paired(&token.letters()) => Ok(token.clone()),
        Pass::Nothing | Pass::Token(_) => {
            pairing.want_code();
            Err(Refusal::NotPaired)
        }
        Pass::Code(code) => match pairing.offer(code, now) {
            Answer::Paired(token) => Ok(token),
            Answer::Wrong => Err(Refusal::WrongCode),
            Answer::Paused(left) => {
                // A second that has begun counts.
                let seconds = left.as_millis().div_ceil(1_000);
                Err(Refusal::Paused(u8::try_from(seconds).unwrap_or(u8::MAX)))
            }
            Answer::Closed => Err(Refusal::Closed),
        },
    }
}
