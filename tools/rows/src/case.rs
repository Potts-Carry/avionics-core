// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which side of a requirement a test tries.
use std::fmt;

/// The last word of a tag, such as `invalid` in `2: CNS-122 invalid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Case {
    /// Ordinary values.
    Normal,
    /// The ends of the range and what lies beyond them.
    Limit,
    /// An input that is absent, too old, or valid and wrong.
    Invalid,
    /// An injected failure.
    Failure,
}

impl Case {
    /// Every case, in the order they are listed.
    pub const ALL: [Self; 4] = [Self::Normal, Self::Limit, Self::Invalid, Self::Failure];

    fn word(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Limit => "limit",
            Self::Invalid => "invalid",
            Self::Failure => "failure",
        }
    }

    /// Splits the case off the end of a tag. A tag without one is returned whole.
    pub fn split(tag: &str) -> (&str, Option<Self>) {
        Self::ALL
            .into_iter()
            .find_map(|case| {
                let rest = tag.trim_end().strip_suffix(case.word())?;
                rest.ends_with(' ').then(|| (rest.trim_end(), Some(case)))
            })
            .unwrap_or((tag, None))
    }
}

impl fmt::Display for Case {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}
