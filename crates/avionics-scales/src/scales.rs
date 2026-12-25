// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The marks on the scales of the flight instruments: figures, ticks, and how much is in view.
//!
//! Which scales there are is the deck's: it brings a type of its own, whose order is that of its
//! table. The coloured ranges of the airspeed belong to an aircraft and are not here.

use core::fmt;

use crate::table::{TableError, entries};

/// What a line describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mark {
    /// A figure, or on the compass a letter.
    Label,
    /// A long tick.
    Major,
    /// A short tick.
    Minor,
    /// How much of a moving tape is in view at a time.
    View,
}

impl Mark {
    fn read(word: &str) -> Option<Self> {
        match word {
            "label" => Some(Self::Label),
            "major" => Some(Self::Major),
            "minor" => Some(Self::Minor),
            "view" => Some(Self::View),
            _ => None,
        }
    }
}

/// Marks of one kind at equal distances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marks<'a, S> {
    /// The requirements that state them, with a space between.
    pub rows: &'a str,
    /// Whose they are.
    pub scale: S,
    /// What they are.
    pub mark: Mark,
    /// From one to the next, counted from zero; of [`Mark::View`] the whole.
    pub every: f32,
    /// The lowest value that has one, if there is an end.
    pub from: Option<f32>,
    /// The highest value that has one, if there is an end.
    pub to: Option<f32>,
}

/// The most marks of one kind that a view has room for.
const MOST: i32 = 128;
/// The most marks from zero up to which a value tells each from the next: a number of this kind has no
/// more digits.
const FARTHEST: f32 = 8_388_608.0;

/// The marks of a view cannot all be given: there are more of one kind than any scale has room for, or
/// they lie so far out that a number does not tell them apart. Some of them would look like all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooManyMarks;

impl fmt::Display for TooManyMarks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the view has more marks than a scale has room for")
    }
}

impl core::error::Error for TooManyMarks {}

impl<S> Marks<'_, S> {
    /// The values from `low` to `high` that have such a mark, both with it, from the lowest: all of them
    /// or an error. Without two numbers in this order there are none.
    pub fn between(
        &self,
        low: f32,
        high: f32,
    ) -> Result<impl Iterator<Item = f32> + use<S>, TooManyMarks> {
        let every = self.every;
        // Asked first: `max` and `min` would put an end of the scale in place of what is no number.
        let ordered = low <= high;
        let low = self.from.map_or(low, |from| from.max(low));
        let high = self.to.map_or(high, |to| to.min(high));
        let (first, last) = if ordered && low <= high {
            (ordinal(low, every)?, ordinal(high, every)?)
        } else {
            (1, 0)
        };
        let last = if last as f32 * every > high {
            last.saturating_sub(1)
        } else {
            last
        };
        let first = if (first as f32 * every) < low {
            first.saturating_add(1)
        } else {
            first
        };
        if last.saturating_sub(first) >= MOST {
            return Err(TooManyMarks);
        }
        Ok((first..=last).map(move |mark| mark as f32 * every))
    }

    /// Whether `value` has such a mark. A tick is not drawn where a longer one stands.
    pub fn has(&self, value: f32) -> bool {
        value % self.every == 0.0
            && self.from.is_none_or(|from| from <= value)
            && self.to.is_none_or(|to| value <= to)
    }
}

/// How many marks from zero `value` stands, without the part after the point.
fn ordinal(value: f32, every: f32) -> Result<i32, TooManyMarks> {
    let marks = value / every;
    // What is no number is in no range.
    if (-FARTHEST..=FARTHEST).contains(&marks) {
        Ok(marks as i32)
    } else {
        Err(TooManyMarks)
    }
}

/// Why the table of scales cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalesError {
    /// It is no table of scales.
    Table(TableError),
    /// A scale that does not exist, or one in another unit than ours.
    NoScale {
        /// Where.
        line: usize,
    },
    /// A kind of mark that does not exist.
    NoMark {
        /// Where.
        line: usize,
    },
    /// No finite distance above zero.
    NoDistance {
        /// Where.
        line: usize,
    },
    /// Ends that are no numbers, stand the wrong way round, or have no mark themselves.
    NoEnds {
        /// Where.
        line: usize,
    },
    /// Not by scale, mark and falling distance, or more than one distance for what has one.
    OutOfOrder {
        /// Where.
        line: usize,
    },
}

impl fmt::Display for ScalesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (line, what) = match self {
            Self::Table(error) => return error.fmt(f),
            Self::NoScale { line } => (line, "there is no such scale in this unit"),
            Self::NoMark { line } => (line, "there is no such mark"),
            Self::NoDistance { line } => (line, "this is no distance between marks"),
            Self::NoEnds { line } => (line, "the marks do not begin and end there"),
            Self::OutOfOrder { line } => (
                line,
                "this line belongs before an earlier one or is one too many",
            ),
        };
        write!(f, "line {line}: {what}")
    }
}

impl core::error::Error for ScalesError {}

impl From<TableError> for ScalesError {
    fn from(error: TableError) -> Self {
        Self::Table(error)
    }
}

/// The marks that the table `text` holds, scale after scale. `scale` is the scale of this name in this
/// unit, if the deck has one.
pub fn read<'a, S: Copy + Ord>(
    text: &'a str,
    scale: impl Fn(&str, &str) -> Option<S>,
) -> Result<impl Iterator<Item = Result<Marks<'a, S>, ScalesError>>, ScalesError> {
    let columns = ["rows", "scale", "unit", "mark", "every", "from", "to"];
    let mut last: Option<Marks<'a, S>> = None;
    Ok(entries(text, columns)?.map(move |entry| {
        let entry = entry?;
        let line = entry.line;
        let [rows, name, unit, mark, every, from, to] = entry.cells;
        let mark = Mark::read(mark).ok_or(ScalesError::NoMark { line })?;
        let every = number(every).filter(|every| *every > 0.0);
        let every = every.ok_or(ScalesError::NoDistance { line })?;
        let end = |cell: &str| match cell {
            "-" => Ok(None),
            cell => number(cell)
                .filter(|end| mark == Mark::View || end % every == 0.0)
                .map(Some)
                .ok_or(ScalesError::NoEnds { line }),
        };
        let marks = Marks {
            rows,
            scale: scale(name, unit).ok_or(ScalesError::NoScale { line })?,
            mark,
            every,
            from: end(from)?,
            to: end(to)?,
        };
        if marks
            .from
            .zip(marks.to)
            .is_some_and(|(from, to)| from >= to)
        {
            return Err(ScalesError::NoEnds { line });
        }
        if last.is_some_and(|last| !follows(&last, &marks)) {
            return Err(ScalesError::OutOfOrder { line });
        }
        last = Some(marks);
        Ok(marks)
    }))
}

fn number(cell: &str) -> Option<f32> {
    cell.parse().ok().filter(|value: &f32| value.is_finite())
}

/// Whether a line may stand right after another. Only short ticks can have two distances.
fn follows<S: Copy + Ord>(last: &Marks<'_, S>, next: &Marks<'_, S>) -> bool {
    let place = |marks: &Marks<'_, S>| (marks.scale, marks.mark);
    let closer = next.mark == Mark::Minor && next.every < last.every;
    place(last) < place(next) || (place(last) == place(next) && closer)
}

#[cfg(test)]
mod tests;
