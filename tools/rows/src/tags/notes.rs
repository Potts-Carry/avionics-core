// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What one doc line says: the rows it cites and the picture it names.
use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::case::Case;
use crate::finding::{Finding, Place};
use crate::ids::{RowId, cited};

/// The text after each `[` that opens like a tag: digits, a colon, then a capital.
fn openings(doc: &str) -> impl Iterator<Item = &str> {
    doc.split('[').skip(1).filter(|rest| {
        let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let digits = after.len() < rest.len();
        let capital = |list: &str| {
            list.trim_start()
                .starts_with(|c: char| c.is_ascii_uppercase())
        };
        digits
            && (after.strip_prefix(':').is_some_and(capital)
                || after.strip_prefix('：').is_some_and(capital))
    })
}

pub(super) fn has_tag(text: &str) -> bool {
    openings(text).next().is_some()
}

fn png(word: &str) -> bool {
    word.to_ascii_lowercase().ends_with(".png")
}

fn image(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg"]
        .iter()
        .any(|end| word.ends_with(end))
}

/// One tag of a line.
pub(super) struct Cited {
    pub rows: BTreeSet<RowId>,
    pub picture: Option<PathBuf>,
    pub case: Option<Case>,
}

/// Why a line cannot be used.
pub(super) enum Fault {
    Misplaced,
    Unreadable(String),
}

impl Fault {
    pub(super) fn at(self, place: Place) -> Finding {
        match self {
            Self::Misplaced => Finding::MisplacedPicture { place },
            Self::Unreadable(tag) => Finding::UnreadableTag { place, tag },
        }
    }
}

/// Every tag on the line, with the picture the line names.
pub(super) fn read(doc: &str) -> Result<Vec<Cited>, Fault> {
    let picture = doc
        .strip_prefix("Picture ")
        .and_then(|rest| rest.split_whitespace().next())
        .filter(|name| png(name));
    // A slip in the picture form must not turn the line into proof by assertion.
    let meant = doc
        .get(..7)
        .is_some_and(|start| start.eq_ignore_ascii_case("picture"))
        || doc.split_whitespace().any(image);
    if !has_tag(doc) {
        return match picture {
            Some(_) => Err(Fault::Misplaced),
            None => Ok(Vec::new()),
        };
    }
    if picture.is_none() && meant {
        return Err(Fault::Misplaced);
    }
    openings(doc)
        .map(|rest| {
            let unreadable = || Fault::Unreadable(format!("[{rest}").trim_end().into());
            let (tag, _) = rest.split_once(']').ok_or_else(unreadable)?;
            let (tag, case) = Case::split(tag);
            let rows = cited(tag).ok_or_else(unreadable)?;
            Ok(Cited {
                rows,
                picture: picture.map(PathBuf::from),
                case,
            })
        })
        .collect()
}
