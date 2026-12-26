// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Pictures put together from their parts.

#[cfg(test)]
mod tests;

use std::io::Read;
use std::num::NonZeroU64;

use cockpit_link::{Fault, Form, Picture};

use crate::CockpitError;
use crate::message::pass_over;

/// What a part has brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Brought {
    /// More of the same picture is to come.
    Part,
    /// This picture is whole now.
    Whole(NonZeroU64),
    /// A picture has come that builds on one that is not here.
    Lacks,
}

/// The picture of which parts have come, and of which so many are still to come.
#[derive(Debug, Clone, Copy)]
struct Coming {
    number: NonZeroU64,
    builds_on: Option<NonZeroU64>,
    more: u16,
    /// The one it builds on is not here, so its parts are passed over.
    lacks: bool,
    /// This is the first of its parts.
    first: bool,
}

/// The picture that came last, on which later ones build.
#[derive(Debug)]
pub(crate) struct Canvas {
    size: [u16; 2],
    rgba: Vec<u8>,
    /// Which picture it is, unless parts of it are missing.
    whole: Option<NonZeroU64>,
    /// The last number that came.
    last: Option<NonZeroU64>,
    coming: Option<Coming>,
}

impl Canvas {
    /// For pictures of `size` pixels.
    pub(crate) fn new(size: [u16; 2]) -> Self {
        let [width, height] = size.map(usize::from);
        Self {
            size,
            rgba: vec![0; width * height * 4],
            whole: None,
            last: None,
            coming: None,
        }
    }

    pub(crate) const fn size(&self) -> [u16; 2] {
        self.size
    }

    pub(crate) fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Whether the picture of this number is the one that is here.
    pub(crate) fn is(&self, number: NonZeroU64) -> bool {
        self.whole == Some(number)
    }

    /// Takes a part, whose pixels are read from `from`.
    pub(crate) fn take(
        &mut self,
        picture: &Picture,
        from: &mut impl Read,
    ) -> Result<Brought, CockpitError> {
        if picture.form() != Form::Pixels {
            return Err(Fault::Wrong("a picture is not in the form asked for").into());
        }
        if picture.size() != self.size {
            return Err(Fault::Wrong("a picture is not of the size asked for").into());
        }
        let coming = self.expected(picture)?;
        self.last = Some(coming.number);
        if coming.lacks {
            pass_over(from, picture.bytes())?;
        } else {
            self.whole = None;
            if coming.first && coming.builds_on.is_none() && picture.part() != self.size {
                self.rgba.fill(0);
            }
            self.read(picture, from)?;
        }
        if coming.more > 0 {
            self.coming = Some(coming);
            return Ok(Brought::Part);
        }
        if coming.lacks {
            return Ok(Brought::Lacks);
        }
        self.whole = Some(coming.number);
        Ok(Brought::Whole(coming.number))
    }

    /// Whether `picture` is the next part of the one that is coming, or the first of a newer one.
    fn expected(&mut self, picture: &Picture) -> Result<Coming, Fault> {
        let (number, builds_on, more) = (picture.number(), picture.builds_on(), picture.more());
        let Some(before) = self.coming.take() else {
            if self.last >= Some(number) {
                return Err(Fault::Wrong("a picture is no newer than the last"));
            }
            return Ok(Coming {
                number,
                builds_on,
                more,
                lacks: builds_on.is_some_and(|older| !self.is(older)),
                first: true,
            });
        };
        let follows = more.checked_add(1) == Some(before.more);
        if !follows || (number, builds_on) != (before.number, before.builds_on) {
            return Err(Fault::Wrong("a part does not follow the one before"));
        }
        Ok(Coming {
            more,
            first: false,
            ..before
        })
    }

    fn read(&mut self, picture: &Picture, from: &mut impl Read) -> Result<(), CockpitError> {
        const OUTSIDE: Fault = Fault::Wrong("a part lies outside its picture");
        let [across, _] = self.size.map(usize::from);
        let row = across * 4;
        let [left, top] = picture.at().map(usize::from);
        let [width, height] = picture.part().map(usize::from);
        let rows = self.rgba.get_mut(top * row..(top + height) * row);
        let rows = rows.ok_or(OUTSIDE)?;
        if width * 4 == row {
            from.read_exact(rows)?;
            return Ok(());
        }
        for row in rows.chunks_exact_mut(row) {
            let place = row.get_mut(left * 4..(left + width) * 4).ok_or(OUTSIDE)?;
            from.read_exact(place)?;
        }
        Ok(())
    }
}
