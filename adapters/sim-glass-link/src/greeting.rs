// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How the two ends of a link greet each other, whatever versions they are of.
//!
//! A greeting is the body of a message, so the five bytes before it stay as they are too: its
//! length in four, the lowest first, and its [`Kind`](crate::wire::Kind). It begins with a head
//! that never changes:
//!
//! | Bytes | What |
//! |---|---|
//! | 8 | the mark |
//! | 1 | the [`Purpose`] |
//! | 4 | the number of the panel's form, the lowest byte first |
//! | 1 | how many bytes the name of the panel has, up to 64 |
//! | as many | that name, in UTF-8 |
//! | 4 | how many bytes the tail has, up to 4,096, the lowest first |
//!
//! The tail is a row of fields, each a number of two bytes that says what it is, its length in
//! two bytes, and its body. One that the reader does not know is passed over. So whoever adds a
//! field that the other end must understand raises the number of the panel's form too.

use std::fmt;

use glass_pairing::Token;

use crate::error::LinkError;
use crate::pass::{Pass, Refusal};
use crate::protocol::{Protocol, Spoken};

const MARK: [u8; 8] = *b"GLASSLK2";
/// The mark of the versions before this form of greeting.
const OLDER_MARK: [u8; 8] = *b"GLASSLK1";
const LONGEST_NAME: usize = 64;
const LONGEST_TAIL: usize = 4_096;
/// The longest greeting.
pub(crate) const LONGEST: usize = 8 + 1 + 4 + 1 + LONGEST_NAME + 4 + LONGEST_TAIL;

/// What the host calls itself, in UTF-8. This list holds every kind of field there has been;
/// a number in it is never used again.
const HOST_NAME: u16 = 1;
/// The code that the crew has typed at a station, in UTF-8.
const CODE: u16 = 2;
/// What a station is known by, in letters: it shows it, and the host gives it one.
const TOKEN: u16 = 3;
/// Why the host does not let the station in, a [`Refusal`].
const REFUSED: u16 = 4;

/// Why an end greets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Purpose {
    /// A station looks who is there, and leaves. It names no panel.
    Looks = 0,
    /// A station shows the panel it names.
    Shows = 1,
    /// A host has the panel it names.
    Has = 2,
}

/// A greeting. Its tail is looked at only when the head fits.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Greeting {
    pub purpose: Purpose,
    /// The panel. Its name is empty and its number 0 for one that only looks.
    pub panel: Spoken,
    tail: Vec<u8>,
}

/// The tail may have a code or a token in it, so it is not told.
impl fmt::Debug for Greeting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Greeting")
            .field("purpose", &self.purpose)
            .field("panel", &self.panel)
            .finish_non_exhaustive()
    }
}

impl Greeting {
    /// Of a station that only looks.
    pub(crate) const fn looks() -> Self {
        let panel = Spoken {
            panel: String::new(),
            version: 0,
        };
        Self {
            purpose: Purpose::Looks,
            panel,
            tail: Vec::new(),
        }
    }

    /// Of a station that shows the panel of `protocol` and is to be let in with `pass`.
    pub(crate) fn shows(protocol: Protocol, pass: &Pass) -> Result<Self, LinkError> {
        let mut tail = Vec::new();
        match pass {
            Pass::Nothing => {}
            Pass::Code(code) => add(&mut tail, CODE, code.as_bytes())?,
            Pass::Token(token) => add(&mut tail, TOKEN, token.letters().as_bytes())?,
        }
        Self::sound(Purpose::Shows, protocol.spoken(), tail)
    }

    /// Of a host called `name` that has the panel of `protocol`.
    pub(crate) fn has(protocol: Protocol, name: &str) -> Result<Self, LinkError> {
        let mut tail = Vec::new();
        add(&mut tail, HOST_NAME, name.as_bytes())?;
        Self::sound(Purpose::Has, protocol.spoken(), tail)
    }

    /// The same greeting of a host, with what comes of the pass of a station.
    pub(crate) fn with(mut self, admitted: Result<&Token, Refusal>) -> Result<Self, LinkError> {
        match admitted {
            Ok(token) => add(&mut self.tail, TOKEN, token.letters().as_bytes())?,
            Err(refusal) => add(&mut self.tail, REFUSED, &refusal.bytes())?,
        }
        Self::sound(self.purpose, self.panel, self.tail)
    }

    fn sound(purpose: Purpose, panel: Spoken, tail: Vec<u8>) -> Result<Self, LinkError> {
        let is_named = !panel.panel.is_empty() && panel.version != 0;
        let is_unnamed = panel.panel.is_empty() && panel.version == 0;
        let fits = match purpose {
            Purpose::Looks => is_unnamed,
            Purpose::Shows | Purpose::Has => is_named,
        };
        if !fits {
            return Err(LinkError::Unfit("a panel needs a name and a number"));
        }
        if panel.panel.len() > LONGEST_NAME || tail.len() > LONGEST_TAIL {
            return Err(LinkError::Unfit("a greeting is too long"));
        }
        Ok(Self {
            purpose,
            panel,
            tail,
        })
    }

    /// Its bytes.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let name = self.panel.panel.as_bytes();
        // Neither length is cut: a greeting is made only when they fit.
        let mut bytes = MARK.to_vec();
        bytes.push(self.purpose as u8);
        bytes.extend(self.panel.version.to_le_bytes());
        bytes.push(name.len() as u8);
        bytes.extend(name);
        bytes.extend((self.tail.len() as u32).to_le_bytes());
        bytes.extend(&self.tail);
        bytes
    }

    /// The greeting that `bytes` are.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, LinkError> {
        let mut rest = bytes;
        if piece::<8>(&mut rest)? != MARK {
            return Err(LinkError::Older);
        }
        let purpose = match piece(&mut rest)? {
            [0] => Purpose::Looks,
            [1] => Purpose::Shows,
            [2] => Purpose::Has,
            _ => return Err(LinkError::Foreign("a greeting has no known purpose")),
        };
        let version = u32::from_le_bytes(piece(&mut rest)?);
        let [length] = piece(&mut rest)?;
        let panel = text(cut(&mut rest, length.into())?)?;
        let length = u32::from_le_bytes(piece(&mut rest)?);
        if rest.len() != length as usize {
            return Err(LinkError::Foreign("a greeting has not the length it says"));
        }
        Self::sound(purpose, Spoken { panel, version }, rest.to_vec())
    }

    /// What the host calls itself. Empty where it does not say.
    pub(crate) fn host_name(&self) -> Result<String, LinkError> {
        let fields = self.fields()?;
        let name = fields.iter().find(|(kind, _)| *kind == HOST_NAME);
        name.map_or(Ok(String::new()), |(_, body)| text(body))
    }

    /// What the station has to be let in with. A token that is none is as good as nothing.
    pub(crate) fn pass(&self) -> Result<Pass, LinkError> {
        if let Some(code) = self.field(CODE)? {
            return Ok(Pass::Code(text(code)?));
        }
        let token = self.field(TOKEN)?.map(text).transpose()?;
        let token = token.and_then(|token| Token::of(&token));
        Ok(token.map_or(Pass::Nothing, Pass::Token))
    }

    /// What the host has given the station to be known by.
    pub(crate) fn admitted(&self) -> Result<Token, LinkError> {
        if let Some(refusal) = self.field(REFUSED)? {
            return Err(Refusal::read(refusal).error());
        }
        let token = self.field(TOKEN)?.map(text).transpose()?;
        let token = token.and_then(|token| Token::of(&token));
        // A host from before the codes gives none.
        token.ok_or(LinkError::Older)
    }

    fn field(&self, wanted: u16) -> Result<Option<&[u8]>, LinkError> {
        let fields = self.fields()?;
        let found = fields.into_iter().find(|(kind, _)| *kind == wanted);
        Ok(found.map(|(_, body)| body))
    }

    /// The fields of the tail, also those that nobody here knows.
    pub(crate) fn fields(&self) -> Result<Vec<(u16, &[u8])>, LinkError> {
        let mut fields: Vec<(u16, &[u8])> = Vec::new();
        let mut rest = self.tail.as_slice();
        while !rest.is_empty() {
            let kind = u16::from_le_bytes(piece(&mut rest)?);
            let length = u16::from_le_bytes(piece(&mut rest)?);
            let body = cut(&mut rest, length.into())?;
            if fields.iter().any(|(other, _)| *other == kind) {
                return Err(LinkError::Foreign("a greeting says the same twice"));
            }
            fields.push((kind, body));
        }
        Ok(fields)
    }
}

/// Puts a field at the end of a tail.
fn add(tail: &mut Vec<u8>, kind: u16, body: &[u8]) -> Result<(), LinkError> {
    let too_long = |_| LinkError::Unfit("a greeting is too long");
    let length = u16::try_from(body.len()).map_err(too_long)?;
    tail.extend(kind.to_le_bytes());
    tail.extend(length.to_le_bytes());
    tail.extend(body);
    Ok(())
}

/// Whether the greeting `bytes` is of a station of an older version.
pub(crate) fn is_older(bytes: &[u8]) -> bool {
    bytes.starts_with(&OLDER_MARK)
}

/// What a station of an older version understands as an answer: the name of the host and of
/// its panel, and a number that no panel has, so that the station says that the versions
/// differ.
pub(crate) fn for_older(host: &str, protocol: Protocol) -> Result<Vec<u8>, LinkError> {
    postcard::to_stdvec(&(host, protocol.panel(), 0_u32)).map_err(LinkError::Write)
}

const UNFINISHED: LinkError = LinkError::Foreign("a greeting ends too early");

/// Takes the next `N` bytes of `rest`.
fn piece<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], LinkError> {
    let (piece, behind) = rest.split_first_chunk().ok_or(UNFINISHED)?;
    *rest = behind;
    Ok(*piece)
}

/// Takes the next `length` bytes of `rest`.
fn cut<'a>(rest: &mut &'a [u8], length: usize) -> Result<&'a [u8], LinkError> {
    let (piece, behind) = rest.split_at_checked(length).ok_or(UNFINISHED)?;
    *rest = behind;
    Ok(piece)
}

fn text(bytes: &[u8]) -> Result<String, LinkError> {
    let text = std::str::from_utf8(bytes);
    let text = text.map_err(|_| LinkError::Foreign("a name is no text"))?;
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests;
