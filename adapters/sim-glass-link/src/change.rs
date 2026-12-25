// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A state told by what is different from the one before.
//!
//! Much of a state stands still between two of them: the weather, the ground, the plan, the
//! logs. What comes after something that grew has moved, so the parts that are the same are
//! looked for wherever they are, a block at a time.
//!
//! A change is a row of steps, each two numbers: how many bytes to copy from the state
//! before and from where, or how many new ones follow.

use std::collections::HashMap;

use crate::error::LinkError;

/// Bytes that must be the same before they are worth a step of their own.
const BLOCK: usize = 48;
/// In place of where to copy from, that the bytes follow.
const FOLLOW: u32 = u32::MAX;
const SHORT: LinkError = LinkError::Foreign("a change of the state is cut short");

/// A number for the bytes in a window, which can go on by one byte at a time.
#[derive(Debug, Clone, Copy)]
struct Rolling(u64);

impl Rolling {
    const FACTOR: u64 = 0x0100_0000_01b3;

    fn over(block: &[u8]) -> Self {
        let mix = |sum: u64, byte: &u8| {
            sum.wrapping_mul(Self::FACTOR)
                .wrapping_add(u64::from(*byte))
        };
        Self(block.iter().fold(0, mix))
    }

    /// The factor the oldest byte of a window has been taken by.
    fn oldest() -> u64 {
        (1..BLOCK).fold(1, |factor: u64, _| factor.wrapping_mul(Self::FACTOR))
    }

    fn go_on(self, leaves: u8, comes: u8, oldest: u64) -> Self {
        let rest = self.0.wrapping_sub(u64::from(leaves).wrapping_mul(oldest));
        Self(rest.wrapping_mul(Self::FACTOR).wrapping_add(comes.into()))
    }
}

/// How many bytes are the same at the beginning of both.
fn alike(one: &[u8], other: &[u8]) -> usize {
    one.iter().zip(other).take_while(|(a, b)| a == b).count()
}

fn tail(bytes: &[u8], from: usize) -> &[u8] {
    bytes.get(from..).unwrap_or_default()
}

fn block(bytes: &[u8], from: usize) -> Option<&[u8]> {
    bytes.get(from..from.checked_add(BLOCK)?)
}

/// The state before, and where in it each of its blocks is.
struct Before<'a> {
    bytes: &'a [u8],
    blocks: HashMap<u64, usize>,
}

impl<'a> Before<'a> {
    fn of(bytes: &'a [u8]) -> Self {
        let (blocks, _) = bytes.as_chunks::<BLOCK>();
        // Of blocks that are the same the first is kept.
        let blocks = blocks
            .iter()
            .enumerate()
            .rev()
            .map(|(place, block)| (Rolling::over(block).0, place * BLOCK))
            .collect();
        Self { bytes, blocks }
    }

    /// Where the block that `rest` begins with was: where it would be had nothing moved since
    /// the last step, or else anywhere.
    fn find(&self, rest: &[u8], unmoved: usize, sum: Rolling) -> Option<usize> {
        let wanted = block(rest, 0)?;
        let is_there = |place: &usize| block(self.bytes, *place) == Some(wanted);
        let known = self.blocks.get(&sum.0).copied();
        Some(unmoved).filter(is_there).or(known.filter(is_there))
    }
}

fn step(change: &mut Vec<u8>, long: usize, from: u32) {
    change.extend_from_slice(&(long as u32).to_le_bytes());
    change.extend_from_slice(&from.to_le_bytes());
}

fn follow(change: &mut Vec<u8>, bytes: &[u8]) {
    if !bytes.is_empty() {
        step(change, bytes.len(), FOLLOW);
        change.extend_from_slice(bytes);
    }
}

/// What makes `now` out of `before`.
pub(crate) fn between(before: &[u8], now: &[u8]) -> Vec<u8> {
    let old = Before::of(before);
    let oldest = Rolling::oldest();
    let mut change = Vec::new();
    // What is new begins here, and ends where something known does.
    let mut new = 0;
    let mut at = 0;
    let mut unmoved = 0;
    let mut sum = block(now, 0).map(Rolling::over);
    while let Some(window) = sum {
        let rest = tail(now, at);
        if let Some(from) = old.find(rest, unmoved, window) {
            let long = alike(rest, tail(before, from));
            follow(&mut change, now.get(new..at).unwrap_or_default());
            step(&mut change, long, from as u32);
            at += long;
            unmoved = from + long;
            new = at;
            sum = block(now, at).map(Rolling::over);
            continue;
        }
        sum = rest
            .first()
            .zip(rest.get(BLOCK))
            .map(|(leaves, comes)| window.go_on(*leaves, *comes, oldest));
        at = at.saturating_add(1);
        unmoved = unmoved.saturating_add(1);
    }
    follow(&mut change, tail(now, new));
    change
}

/// Makes a state of at most `longest` bytes out of the one before and its change.
pub(crate) fn apply(before: &[u8], change: &[u8], longest: usize) -> Result<Vec<u8>, LinkError> {
    let mut now = Vec::with_capacity(before.len().min(longest));
    let mut rest = change;
    while !rest.is_empty() {
        let (long, after) = rest.split_first_chunk().ok_or(SHORT)?;
        let (from, after) = after.split_first_chunk().ok_or(SHORT)?;
        let (long, from) = (
            u32::from_le_bytes(*long) as usize,
            u32::from_le_bytes(*from),
        );
        rest = after;
        let bytes = if from == FOLLOW {
            let (bytes, after) = rest.split_at_checked(long).ok_or(SHORT)?;
            rest = after;
            bytes
        } else {
            let from = from as usize;
            let known = from.checked_add(long).and_then(|to| before.get(from..to));
            known.ok_or(LinkError::Foreign("a change is of another state"))?
        };
        if now.len() + bytes.len() > longest {
            return Err(LinkError::Foreign("a state is too long"));
        }
        now.extend_from_slice(bytes);
    }
    Ok(now)
}

#[cfg(test)]
mod tests;
