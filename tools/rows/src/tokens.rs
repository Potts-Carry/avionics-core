// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Enough of Rust's lexical grammar that strings and comments are never read as code.

/// What a token is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// The text of one `///` line.
    Doc(String),
    /// A doc comment that is not `///`: `/** */`, `//!` or `/*! */`.
    OtherDoc(String),
    /// An identifier, keyword or number.
    Word(String),
    /// The inside of a string literal.
    Literal(String),
    /// Any other character.
    Punct(char),
}

/// A token and its zero-based line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// What it is.
    pub kind: Kind,
    /// Where it starts.
    pub at: usize,
}

struct Reader<'a> {
    rest: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, bytes: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at_checked(bytes).unwrap_or((self.rest, ""));
        self.at = self.at.saturating_add(taken.matches('\n').count());
        self.rest = rest;
        taken
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.rest.chars().next()?;
        self.take(c.len_utf8());
        Some(c)
    }

    fn until(&mut self, end: &str) -> &'a str {
        let body = self.take(self.rest.find(end).unwrap_or(self.rest.len()));
        self.take(end.len());
        body
    }

    /// Past a quoted body with backslash escapes, the opening quote already taken.
    fn quoted(&mut self, quote: char) -> &'a str {
        let mut escaped = false;
        let end = self.rest.find(|c: char| {
            let closes = c == quote && !escaped;
            escaped = c == '\\' && !escaped;
            closes
        });
        let body = self.take(end.unwrap_or(self.rest.len()));
        self.take(1);
        body
    }

    /// A block comment, `/*` not yet taken; they nest.
    fn block(&mut self) -> &'a str {
        let whole = self.rest;
        let mut depth = 0_usize;
        loop {
            if self.rest.starts_with("/*") {
                depth = depth.saturating_add(1);
                self.take(2);
            } else if self.rest.starts_with("*/") {
                depth = depth.saturating_sub(1);
                self.take(2);
            } else if self.bump().is_none() {
                break;
            }
            if depth == 0 {
                break;
            }
        }
        whole.get(..whole.len() - self.rest.len()).unwrap_or(whole)
    }

    fn comment(&mut self) -> Option<Kind> {
        if self.rest.starts_with("//") {
            let line = self.take(self.rest.find('\n').unwrap_or(self.rest.len()));
            if line.starts_with("//!") {
                return Some(Kind::OtherDoc(line.into()));
            }
            let doc = line.strip_prefix("///").filter(|d| !d.starts_with('/'));
            return doc.map(|doc| Kind::Doc(doc.trim().into()));
        }
        let body = self.block();
        let outer = body.starts_with("/**") && !body.starts_with("/***") && body != "/**/";
        (outer || body.starts_with("/*!")).then(|| Kind::OtherDoc(body.into()))
    }

    /// An identifier, or the literal or raw identifier it prefixes.
    fn word(&mut self) -> Kind {
        let end = self
            .rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(self.rest.len());
        let word = self.take(end);
        if matches!(word, "r" | "br" | "cr") {
            let hashes = self.rest.len() - self.rest.trim_start_matches('#').len();
            if self.rest.trim_start_matches('#').starts_with('"') {
                self.take(hashes + 1);
                let close = format!("\"{}", "#".repeat(hashes));
                return Kind::Literal(self.until(&close).into());
            }
            if word == "r" && hashes == 1 {
                self.take(1);
                return self.word();
            }
        }
        if matches!(word, "b" | "c") && self.rest.starts_with('"') {
            self.take(1);
            return Kind::Literal(self.quoted('"').into());
        }
        Kind::Word(word.into())
    }

    /// After a `'`: a character literal is passed over, a lifetime's name is left to be read.
    fn tick(&mut self) {
        let mut chars = self.rest.chars();
        let (first, second) = (chars.next(), chars.next());
        if first == Some('\\') || second == Some('\'') {
            self.quoted('\'');
        }
    }
}

/// Splits a source file.
pub fn tokens(text: &str) -> Vec<Token> {
    let mut reader = Reader { rest: text, at: 0 };
    let mut out = Vec::new();
    while let Some(first) = reader.rest.chars().next() {
        let at = reader.at;
        let kind = if reader.rest.starts_with("//") || reader.rest.starts_with("/*") {
            reader.comment()
        } else if first.is_alphanumeric() || first == '_' {
            Some(reader.word())
        } else {
            reader.bump();
            match first {
                '"' => Some(Kind::Literal(reader.quoted('"').into())),
                '\'' => {
                    reader.tick();
                    None
                }
                c if c.is_whitespace() => None,
                c => Some(Kind::Punct(c)),
            }
        };
        if let Some(kind) = kind {
            out.push(Token { kind, at });
        }
    }
    out
}

#[cfg(test)]
mod tests;
