// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A Rust file as tokens, without comments and without its tests.
use rows::tokens::{Kind, Token, tokens};

/// The tokens that are code. Strings stay, as one token each.
pub fn code(text: &str) -> Vec<Token> {
    tokens(text)
        .into_iter()
        .filter(|token| !matches!(token.kind, Kind::Doc(_) | Kind::OtherDoc(_)))
        .collect()
}

/// Whether `token` is the word `text`.
pub fn is_word(token: Option<&Token>, text: &str) -> bool {
    matches!(token, Some(Token { kind: Kind::Word(word), .. }) if word == text)
}

/// Whether `token` is the character `c`.
pub fn is_punct(token: Option<&Token>, c: char) -> bool {
    matches!(token, Some(Token { kind: Kind::Punct(p), .. }) if *p == c)
}

/// The word at `at`.
pub fn word(tokens: &[Token], at: usize) -> Option<&str> {
    match &tokens.get(at)?.kind {
        Kind::Word(word) => Some(word),
        _ => None,
    }
}

/// Index of the bracket that closes the one at `open`, or the last index of an unfinished file.
pub fn closing(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0_usize;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token.kind {
            Kind::Punct('(' | '[' | '{') => depth = depth.saturating_add(1),
            Kind::Punct(')' | ']' | '}') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at;
                }
            }
            _ => {}
        }
    }
    tokens.len().saturating_sub(1)
}

/// Index of the innermost bracket that is still open before `at`; for a closing bracket at `at`
/// the one it closes.
pub fn around(tokens: &[Token], at: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for open in (0..at).rev() {
        match tokens.get(open)?.kind {
            Kind::Punct(')' | ']' | '}') => depth = depth.saturating_add(1),
            Kind::Punct('(' | '[' | '{') if depth == 0 => return Some(open),
            Kind::Punct('(' | '[' | '{') => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// Index of what stands before the `::` in front of `at`.
pub fn path_end(tokens: &[Token], at: usize) -> Option<usize> {
    let colons = at.checked_sub(2)?;
    let both = [colons, colons.saturating_add(1)];
    let path = both.iter().all(|at| is_punct(tokens.get(*at), ':'));
    path.then(|| colons.checked_sub(1))?
}

/// Index of the `<` that the `>` at `end` closes.
pub fn angle(tokens: &[Token], end: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for at in (0..=end).rev() {
        if is_punct(tokens.get(at), '>') && !is_arrow(tokens, at) {
            depth = depth.saturating_add(1);
        } else if is_punct(tokens.get(at), '<') {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(at);
            }
        }
    }
    None
}

/// Whether the `>` at `at` belongs to `->`.
pub fn is_arrow(tokens: &[Token], at: usize) -> bool {
    is_punct(at.checked_sub(1).and_then(|at| tokens.get(at)), '-')
}

/// The same tokens without items under `#[cfg(test)]`.
pub fn without_tests(tokens: &[Token]) -> Vec<Token> {
    const GATE: [&str; 7] = ["#", "[", "cfg", "(", "test", ")", "]"];
    let gate = |at: usize| {
        GATE.iter().enumerate().all(|(step, wanted)| {
            tokens
                .get(at.saturating_add(step))
                .is_some_and(|token| match &token.kind {
                    Kind::Word(word) => word == wanted,
                    Kind::Punct(c) => wanted.chars().eq([*c]),
                    _ => false,
                })
        })
    };
    let mut out = Vec::new();
    let mut resume = 0;
    for (at, token) in tokens.iter().enumerate() {
        if at < resume {
            continue;
        }
        if gate(at) {
            resume = item_end(tokens, at.saturating_add(GATE.len()));
        } else {
            out.push(token.clone());
        }
    }
    out
}

/// The words that start an item or a `let`. Anything else under an attribute is a field, a variant
/// or an arm, which a comma ends.
const ITEMS: [&str; 16] = [
    "fn",
    "mod",
    "use",
    "struct",
    "enum",
    "impl",
    "const",
    "static",
    "trait",
    "type",
    "extern",
    "unsafe",
    "async",
    "macro_rules",
    "pub",
    "let",
];

/// Index after what stands at `from` under an attribute, or of the bracket that closes around it.
/// Where that is not certain it ends early, so that too much is checked and not too little.
fn item_end(tokens: &[Token], from: usize) -> usize {
    let mut at = from;
    while is_punct(tokens.get(at), '#') {
        at = closing(tokens, at.saturating_add(1)).saturating_add(1);
    }
    let item = ITEMS.iter().any(|word| is_word(tokens.get(at), word)) && !public_field(tokens, at);
    while let Some(token) = tokens.get(at) {
        match token.kind {
            Kind::Punct(';') => return at.saturating_add(1),
            Kind::Punct(',') if !item => return at.saturating_add(1),
            Kind::Punct('}' | ')' | ']') => return at,
            Kind::Punct('{') if !is_argument(tokens, at) => {
                return closing(tokens, at).saturating_add(1);
            }
            Kind::Punct('(' | '[' | '{') => at = closing(tokens, at),
            _ => {}
        }
        at = at.saturating_add(1);
    }
    at
}

/// Whether `pub` or `pub(…)` at `at` is followed by `name:`.
fn public_field(tokens: &[Token], at: usize) -> bool {
    if !is_word(tokens.get(at), "pub") {
        return false;
    }
    let mut name = at.saturating_add(1);
    if is_punct(tokens.get(name), '(') {
        name = closing(tokens, name).saturating_add(1);
    }
    is_punct(tokens.get(name.saturating_add(1)), ':')
}

/// Whether the `{` at `open` stands around a generic argument, as in `A<{ N }>`.
fn is_argument(tokens: &[Token], open: usize) -> bool {
    let after = tokens.get(closing(tokens, open).saturating_add(1));
    is_punct(after, '>') || is_punct(after, ',')
}

/// Index of the first of the brackets `wanted` that opens the body of the item at `at`; none if a
/// `;` comes first.
pub fn opening(tokens: &[Token], at: usize, wanted: &[char]) -> Option<usize> {
    let mut at = at;
    loop {
        match tokens.get(at)?.kind {
            Kind::Punct(';') => return None,
            Kind::Punct('{') if is_argument(tokens, at) => at = closing(tokens, at),
            Kind::Punct(c) if wanted.contains(&c) => return Some(at),
            Kind::Punct('(' | '[' | '{') => at = closing(tokens, at),
            _ => {}
        }
        at = at.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
