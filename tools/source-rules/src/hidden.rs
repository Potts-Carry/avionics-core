// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Ways to compile code that the other rules do not look at.
use std::path::Path;

use rows::tokens::{Kind, Token};

use crate::code::{closing, is_punct, is_word};
use crate::finding::Finding;

/// Everything in the product code of one file that brings in code from elsewhere, and a module of
/// tests that is not marked as one: the rules take a file by its name for a test.
pub fn check(file: &Path, product: &[Token]) -> Vec<Finding> {
    let word = |at: usize, text: &str| is_word(product.get(at), text);
    let punct = |at: usize, c: char| is_punct(product.get(at), c);
    let mut findings = Vec::new();
    for (at, token) in product.iter().enumerate() {
        let next = at.saturating_add(1);
        let body = at.saturating_add(2);
        let runs = punct(next, '!') && ['(', '[', '{'].iter().any(|open| punct(body, *open));
        let what = if word(at, "include") && (runs || (word(next, "as") && imported(product, at))) {
            "include! compiles text that no rule reads"
        } else if punct(at, '#') && punct(next, '[') && moves(product, next) {
            "a module lies where its name says, without #[path]"
        } else if word(at, "mod") && word(next, "tests") {
            "a module `tests` needs #[cfg(test)] above it"
        } else {
            continue;
        };
        findings.push(Finding::at(file, token.at, what));
    }
    findings
}

/// Whether the name at `at` stands in a `use`.
fn imported(product: &[Token], at: usize) -> bool {
    let path = |token: &&Token| match &token.kind {
        Kind::Word(word) => word != "use",
        Kind::Punct(c) => [':', '{', '}', ',', '*'].contains(c),
        _ => false,
    };
    let before = product.get(..at).unwrap_or_default().iter();
    is_word(before.rev().find(|token| !path(token)), "use")
}

/// Whether the attribute whose bracket is at `open` is `path = "…"`, alone or in a `cfg_attr`.
fn moves(product: &[Token], open: usize) -> bool {
    let word = |at: usize, text: &str| is_word(product.get(at), text);
    let first = open.saturating_add(1);
    let mut inside = first..closing(product, open);
    (word(first, "path") || word(first, "cfg_attr"))
        && inside.any(|at| word(at, "path") && is_punct(product.get(at.saturating_add(1)), '='))
}

#[cfg(test)]
mod tests;
