// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Names of files, and how much may stand in a file, a function, a struct and an enum.
use std::path::Path;

use rows::tokens::{Kind, Token};

use crate::code::{closing, is_punct, opening};
use crate::finding::Finding;

const FILE_LINES: usize = 500;
const LIB_LINES: usize = 100;
const FUNCTION_LINES: usize = 80;
const MEMBERS: usize = 30;

/// Whether a file's name breaks a rule, whatever is in it.
pub fn name(file: &Path) -> Option<Finding> {
    let name = file.file_name()?.to_string_lossy();
    let copy = [".bak", ".orig"].iter().any(|end| name.ends_with(end))
        || file
            .file_stem()
            .is_some_and(|stem| stem.to_string_lossy().ends_with(" 2"));
    let what = match name.as_ref() {
        "mod.rs" => "write name.rs with a folder name/, not mod.rs",
        "utils.rs" | "helpers.rs" | "common.rs" => "name a module after what it is about",
        _ if copy => "a stray copy",
        _ => return None,
    };
    Some(Finding::at(file, 0, what))
}

/// Everything about the sizes in one Rust file, whose `tokens` hold no comments.
pub fn check(file: &Path, text: &str, tokens: &[Token]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let lines = text.lines().count();
    let library = file.file_name().is_some_and(|name| name == "lib.rs");
    let limit = if library { LIB_LINES } else { FILE_LINES };
    if lines > limit {
        let what = format!("{lines} lines, at most {limit}");
        findings.push(Finding::at(file, 0, what));
    }
    if library {
        findings.extend(library_only_lists(file, text, tokens));
    }
    for (at, token) in tokens.iter().enumerate() {
        let Kind::Word(word) = &token.kind else {
            continue;
        };
        let named = tokens.get(at.saturating_add(1));
        let Some(Kind::Word(name)) = named.map(|token| &token.kind) else {
            continue;
        };
        let found = match word.as_str() {
            "fn" => long_function(tokens, at, name),
            "struct" | "enum" => many_members(tokens, at, word, name),
            _ => None,
        };
        findings.extend(found.map(|what| Finding::at(file, token.at, what)));
    }
    findings
}

/// A `lib.rs` opens with what the crate is for and lists modules; items live in the modules.
fn library_only_lists(file: &Path, text: &str, tokens: &[Token]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let first = text.lines().find(|line| !line.starts_with("// "));
    if !first.is_some_and(|line| line.starts_with("//!")) {
        let what = "lib.rs starts with a //! line about the crate";
        findings.push(Finding::at(file, 0, what));
    }
    let item = tokens.iter().find(|token| {
        let Kind::Word(word) = &token.kind else {
            return false;
        };
        ["fn", "struct", "enum", "impl", "trait", "const", "static"].contains(&word.as_str())
    });
    if let Some(item) = item {
        let what = "lib.rs holds only modules and re-exports";
        findings.push(Finding::at(file, item.at, what));
    }
    findings
}

fn long_function(tokens: &[Token], at: usize, name: &str) -> Option<String> {
    let end = closing(tokens, opening(tokens, at, &['{'])?);
    let from = tokens.get(at)?.at;
    let lines = tokens.get(end)?.at.saturating_sub(from).saturating_add(1);
    (lines > FUNCTION_LINES)
        .then(|| format!("function {name} has {lines} lines, at most {FUNCTION_LINES}"))
}

fn many_members(tokens: &[Token], at: usize, kind: &str, name: &str) -> Option<String> {
    let open = opening(tokens, at, &['{', '('])?;
    let count = members(tokens, open, kind == "struct");
    let of = if kind == "struct" {
        "fields"
    } else {
        "variants"
    };
    (count > MEMBERS).then(|| format!("{kind} {name} has {count} {of}, at most {MEMBERS}"))
}

/// How many members stand between commas inside the bracket at `open`. A comma inside `<…>` belongs
/// to a type, but only a struct's own list has types at this depth: in an enum `<` is a shift.
fn members(tokens: &[Token], open: usize, types: bool) -> usize {
    let end = closing(tokens, open);
    let (mut count, mut angles, mut member) = (0_usize, 0_usize, false);
    let mut at = open.saturating_add(1);
    while at < end {
        match tokens.get(at).map(|token| &token.kind) {
            Some(Kind::Punct('(' | '[' | '{')) => at = closing(tokens, at),
            Some(Kind::Punct('<')) if types => angles = angles.saturating_add(1),
            Some(Kind::Punct('>')) if types && !is_punct(tokens.get(at.saturating_sub(1)), '-') => {
                angles = angles.saturating_sub(1);
            }
            Some(Kind::Punct(',')) if angles == 0 => {
                count = count.saturating_add(usize::from(member));
                member = false;
            }
            Some(Kind::Word(_)) => member = true,
            _ => {}
        }
        at = at.saturating_add(1);
    }
    count.saturating_add(usize::from(member))
}

/// Places where a counter grows by `+= 1`, which stops or wraps by accident at its end.
pub fn counters(file: &Path, tokens: &[Token]) -> Vec<Finding> {
    let grows = |at: usize| {
        is_punct(tokens.get(at), '+')
            && is_punct(tokens.get(at.saturating_add(1)), '=')
            && is_one(tokens.get(at.saturating_add(2)))
            && !is_punct(tokens.get(at.saturating_add(3)), '.')
    };
    let what = "`+= 1`: say what happens at the end, wrapping_add(1) for ids and epochs";
    tokens
        .iter()
        .enumerate()
        .filter(|(at, _)| grows(*at))
        .map(|(_, token)| Finding::at(file, token.at, what))
        .collect()
}

/// `1`, also with its type behind it.
fn is_one(token: Option<&Token>) -> bool {
    let Some(Kind::Word(word)) = token.map(|token| &token.kind) else {
        return false;
    };
    let kind = word
        .strip_prefix('1')
        .map(|rest| rest.trim_start_matches('_'));
    kind.is_some_and(|kind| kind.is_empty() || kind.starts_with(['u', 'i']))
}

#[cfg(test)]
mod tests;
