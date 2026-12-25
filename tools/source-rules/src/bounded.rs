// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Loops without a limit and functions that call themselves, for the pure logic.
use std::path::Path;

use rows::tokens::{Kind, Token};

use crate::code::{angle, around, closing, is_punct, is_word, path_end, word};
use crate::finding::Finding;
use crate::recursion::calls_itself;

/// Iterators that never end by themselves.
const ENDLESS: [&str; 5] = ["repeat", "repeat_with", "cycle", "successors", "from_fn"];

/// The comment that names the limit of the line below it.
const REASON: &str = "// bounded: ";

/// Everything in one file that may not end. A line whose predecessor is a comment `// bounded:`
/// with a reason is passed over.
pub fn check(file: &Path, text: &str, tokens: &[Token]) -> Vec<Finding> {
    let lines: Vec<&str> = text.lines().collect();
    let explained = |at: usize| {
        at.checked_sub(1)
            .and_then(|before| lines.get(before))
            .and_then(|line| line.trim().strip_prefix(REASON))
            .is_some_and(|reason| !reason.trim().is_empty())
    };
    let stem = file.file_stem().and_then(|stem| stem.to_str());
    let module = stem
        .filter(|stem| !["lib", "main"].contains(stem))
        .unwrap_or("crate");
    let mut findings = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let what = endless(tokens, at).or_else(|| calls_itself(tokens, at, module));
        if let Some(what) = what
            && !explained(token.at)
        {
            findings.push(Finding::at(file, token.at, what));
        }
    }
    findings
}

fn endless(tokens: &[Token], at: usize) -> Option<String> {
    match &tokens.get(at)?.kind {
        Kind::Word(word) if word == "while" || word == "loop" => {
            Some(format!("`{word}` has no limit that a reader can see"))
        }
        Kind::Word(word) if ENDLESS.contains(&word.as_str()) => {
            Some(format!("`{word}` never ends by itself"))
        }
        Kind::Punct('.') if open_range(tokens, at) => {
            Some("a range without an end never ends by itself".into())
        }
        _ => None,
    }
}

/// `0..` followed by what closes an expression, unless it cuts a slice, which has an end, is only
/// asked what it contains, or is a pattern.
fn open_range(tokens: &[Token], at: usize) -> bool {
    let after = tokens.get(at.saturating_add(2)).map(|token| &token.kind);
    let before = at.checked_sub(1).and_then(|before| tokens.get(before));
    is_punct(tokens.get(at.saturating_add(1)), '.')
        && matches!(after, Some(Kind::Punct(')' | '{' | '}' | ';' | ',')))
        && matches!(
            before.map(|token| &token.kind),
            Some(Kind::Word(_) | Kind::Punct(')' | ']' | '?'))
        )
        && !cuts(tokens, at)
        && !is_pattern(tokens, at)
}

/// Methods that take a range of the slice they are called on.
const CUTS: [&str; 4] = ["get", "get_mut", "copy_within", "drain"];

/// Whether the brackets around `at` are those of one of [`CUTS`], or `(…).contains`.
fn cuts(tokens: &[Token], at: usize) -> bool {
    let Some(open) = around(tokens, at) else {
        return false;
    };
    let name = open.checked_sub(1).and_then(|name| tokens.get(name));
    let next = closing(tokens, open).saturating_add(1);
    CUTS.iter().any(|cut| is_word(name, cut))
        || (is_punct(tokens.get(next), '.')
            && is_word(tokens.get(next.saturating_add(1)), "contains"))
}

/// Whether the brackets around `at`, from the inside out, end where a pattern ends: before `=`,
/// `=>`, `|` or `if`, or in `matches!`. A pattern calls nothing, and takes a struct apart by its
/// name and its fields.
fn is_pattern(tokens: &[Token], at: usize) -> bool {
    let mut at = at;
    while let Some(open) = around(tokens, at) {
        let before = |steps| open.checked_sub(steps).and_then(|at| tokens.get(at));
        if is_word(before(2), "matches") && is_punct(before(1), '!') {
            return true;
        }
        let name = name_before(tokens, open);
        let named = name.is_some_and(|name| name.starts_with(|c: char| c.is_ascii_uppercase()));
        let calls = name.map_or_else(
            || [')', '>', '!'].iter().any(|c| is_punct(before(1), *c)),
            |name| !named && name != "let" && name != "mut",
        );
        let block = is_punct(tokens.get(open), '{') && !(named && in_field(tokens, open, at));
        if calls || block {
            return false;
        }
        let after = closing(tokens, open).saturating_add(1);
        let single = |c: char| {
            is_punct(tokens.get(after), c) && !is_punct(tokens.get(after.saturating_add(1)), c)
        };
        if single('=') || single('|') || is_word(tokens.get(after), "if") {
            return true;
        }
        if ![')', ']', '}', ',']
            .iter()
            .any(|c| is_punct(tokens.get(after), *c))
        {
            return false;
        }
        at = open;
    }
    false
}

/// The word in front of the bracket at `open`, or in front of the `::<…>` before it.
fn name_before(tokens: &[Token], open: usize) -> Option<&str> {
    let mut last = open.checked_sub(1)?;
    if is_punct(tokens.get(last), '>') {
        last = path_end(tokens, angle(tokens, last)?)?;
    }
    word(tokens, last)
}

/// Whether `at` belongs to a `field: …` inside the braces at `open`, and not to a statement.
fn in_field(tokens: &[Token], open: usize, at: usize) -> bool {
    let comma = |at: &usize| is_punct(tokens.get(*at), ',') && around(tokens, *at) == Some(open);
    let first = (open..at)
        .rev()
        .find(comma)
        .unwrap_or(open)
        .saturating_add(1);
    let colon = |steps| is_punct(tokens.get(first.saturating_add(steps)), ':');
    word(tokens, first).is_some() && colon(1) && !colon(2)
}

#[cfg(test)]
mod tests;
