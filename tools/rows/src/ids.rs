// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Row ids and what stands inside a citation, such as `2: SYS-064, 081; 3: XPR-007`.
use std::collections::BTreeSet;

/// Deck, group and number: `2: CNS-122`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowId {
    /// Which deck's table.
    pub deck: String,
    /// Capital letters before the number.
    pub group: String,
    /// The number.
    pub number: u32,
}

impl std::fmt::Display for RowId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}-{:03}", self.deck, self.group, self.number)
    }
}

/// An id cell such as `CNS-122`.
pub fn row_id(deck: &str, text: &str) -> Option<RowId> {
    let (group, number) = text.split_once('-')?;
    let ok = (2..=4).contains(&group.len()) && number.len() == 3;
    ok.then(|| span(deck, group, number))??.pop()
}

/// Reads the inside of one bracket. A deck holds until `;`, a group until the next group.
pub fn cited(inside: &str) -> Option<BTreeSet<RowId>> {
    let mut out = BTreeSet::new();
    for part in inside.split(';') {
        let (deck, list) = part.trim().split_once(": ")?;
        if deck.is_empty() || !deck.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut group = "";
        for item in list.split(',').map(str::trim) {
            let (named, numbers) =
                item.split_at_checked(item.find(|c: char| c.is_ascii_digit())?)?;
            if !named.is_empty() {
                group = named.strip_suffix('-')?;
            }
            out.extend(span(deck, group, numbers)?);
        }
    }
    Some(out)
}

/// `064` or `044-048` in one group.
pub fn span(deck: &str, group: &str, numbers: &str) -> Option<Vec<RowId>> {
    let (first, last) = numbers.split_once('-').unwrap_or((numbers, numbers));
    let ok = !group.is_empty() && group.bytes().all(|b| b.is_ascii_uppercase());
    let digits = |n: &str| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit());
    (ok && digits(first) && digits(last)).then_some(())?;
    let (first, last): (u32, u32) = (first.parse().ok()?, last.parse().ok()?);
    let rows = (first..=last).map(|number| RowId {
        deck: deck.into(),
        group: group.into(),
        number,
    });
    (first <= last).then(|| rows.collect())
}

#[cfg(test)]
mod tests;
