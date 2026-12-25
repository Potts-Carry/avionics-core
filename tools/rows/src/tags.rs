// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Finds the test functions that carry tags, and reports every tag that reaches none.
//!
//! A test this reads wrongly has no result under the name it gets, so it fails as not run.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::case::Case;
use crate::finding::{Finding, Place};
use crate::ids::RowId;
use crate::tokens::{Kind, Token, tokens};

mod notes;

/// One tag line on a test. `picture` is the file the test leaves behind for a row judged by eye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// Cited rows.
    pub rows: BTreeSet<RowId>,
    /// Named picture.
    pub picture: Option<PathBuf>,
    /// Which side of the rows the test tries.
    pub case: Option<Case>,
    /// Modules inside the file, then the function.
    pub path: Vec<String>,
    /// The function's line.
    pub place: Place,
}

/// The tags of one file, and what is wrong with the others.
#[derive(Debug, Default)]
pub struct Scanned {
    /// Tags on tests.
    pub tags: Vec<Tag>,
    /// Broken rules.
    pub findings: Vec<Finding>,
}

struct Scan<'a> {
    file: &'a Path,
    tokens: Vec<Token>,
    next: usize,
    depth: usize,
    modules: Vec<(String, usize)>,
    docs: Vec<(usize, String)>,
    test: bool,
    out: Scanned,
}

/// Reads one source file.
pub fn scan(file: &Path, text: &str) -> Scanned {
    let mut scan = Scan {
        file,
        tokens: tokens(text),
        next: 0,
        depth: 0,
        modules: Vec::new(),
        docs: Vec::new(),
        test: false,
        out: Scanned::default(),
    };
    while let Some(token) = scan.tokens.get(scan.next).cloned() {
        scan.next = scan.next.saturating_add(1);
        scan.step(token);
    }
    scan.abandon();
    scan.out
}

impl Scan<'_> {
    fn kind(&self, ahead: usize) -> Option<&Kind> {
        self.tokens.get(self.next + ahead).map(|token| &token.kind)
    }

    fn word(&self, ahead: usize) -> Option<String> {
        match self.kind(ahead) {
            Some(Kind::Word(word)) => Some(word.clone()),
            _ => None,
        }
    }

    fn step(&mut self, token: Token) {
        let place = Place::at(self.file, token.at);
        match token.kind {
            Kind::Doc(doc) => self.docs.push((token.at, doc)),
            Kind::OtherDoc(doc) => {
                self.hidden(place, &doc, "a doc comment other than ///");
            }
            Kind::Punct('#') => self.attribute(place),
            Kind::Word(word) => match word.as_str() {
                "pub" => {
                    self.group('(');
                }
                "extern" if matches!(self.kind(0), Some(Kind::Literal(_))) => {
                    self.next = self.next.saturating_add(1)
                }
                "async" | "const" | "unsafe" | "extern" => {}
                "fn" => self.function(place),
                "mod" => self.module(),
                "macro_rules" => self.macro_rules(),
                _ => self.abandon(),
            },
            Kind::Punct('{') => {
                self.abandon();
                self.depth = self.depth.saturating_add(1);
            }
            Kind::Punct('}') => {
                self.abandon();
                self.depth = self.depth.saturating_sub(1);
                if self.modules.last().is_some_and(|(_, at)| *at == self.depth) {
                    self.modules.pop();
                }
            }
            Kind::Literal(_) | Kind::Punct(_) => self.abandon(),
        }
    }

    /// Ends the item the pending docs belong to without a test having taken them.
    fn abandon(&mut self) {
        for (at, doc) in std::mem::take(&mut self.docs) {
            if notes::has_tag(&doc) {
                let place = Place::at(self.file, at);
                self.out.findings.push(Finding::TagNotOnTest { place });
            }
        }
        self.test = false;
    }

    fn hidden(&mut self, place: Place, text: &str, inside: &'static str) {
        if notes::has_tag(text) {
            self.out.findings.push(Finding::HiddenTag { place, inside });
        }
    }

    /// Takes a bracketed group if one opens here, and returns what it holds.
    fn group(&mut self, open: char) -> Vec<Token> {
        let close = match open {
            '(' => ')',
            '[' => ']',
            _ => '}',
        };
        let mut depth = 0_usize;
        let start = self.next;
        while let Some(token) = self.tokens.get(self.next) {
            if token.kind == Kind::Punct(open) {
                depth = depth.saturating_add(1);
            } else if depth == 0 {
                break;
            } else if token.kind == Kind::Punct(close) {
                depth -= 1;
            }
            self.next = self.next.saturating_add(1);
            if depth == 0 {
                break;
            }
        }
        self.tokens
            .get(start..self.next)
            .map(<[Token]>::to_vec)
            .unwrap_or_default()
    }

    /// `#[…]` or `#![…]`, the `#` already taken.
    fn attribute(&mut self, place: Place) {
        if self.kind(0) == Some(&Kind::Punct('!')) {
            self.next = self.next.saturating_add(1);
        }
        let inside = self.group('[');
        let kinds: Vec<&Kind> = inside.iter().skip(1).map(|token| &token.kind).collect();
        let path: String = kinds
            .iter()
            .map_while(|kind| match kind {
                Kind::Word(word) => Some(word.as_str()),
                Kind::Punct(':') => Some(":"),
                _ => None,
            })
            .collect();
        self.test |= path == "test" || path.ends_with("::test");
        let conditional = path == "cfg_attr";
        let moves = kinds
            .windows(2)
            .any(|pair| matches!(pair, [Kind::Word(word), Kind::Punct('=')] if word == "path"));
        if moves && (path == "path" || conditional) {
            let place = place.clone();
            self.out.findings.push(Finding::PathAttribute { place });
        }
        if path == "doc" || conditional {
            for kind in kinds {
                if let Kind::Literal(text) = kind {
                    self.hidden(place.clone(), text, "a #[doc] attribute");
                }
            }
        }
    }

    fn module(&mut self) {
        let name = self.word(0);
        self.abandon();
        if let Some(name) = name.filter(|_| self.kind(1) == Some(&Kind::Punct('{'))) {
            self.modules.push((name, self.depth));
            self.next = self.next.saturating_add(1);
        }
    }

    /// Tags in a macro's body name no function that exists, so the body is not read as code.
    fn macro_rules(&mut self) {
        self.abandon();
        self.next += 2; // `!` and the macro's name
        let open = match self.kind(0) {
            Some(Kind::Punct(open)) => *open,
            _ => return,
        };
        for token in self.group(open) {
            let place = Place::at(self.file, token.at);
            match &token.kind {
                Kind::Doc(text) | Kind::OtherDoc(text) | Kind::Literal(text) => {
                    self.hidden(place, text, "macro_rules!");
                }
                _ => {}
            }
        }
    }

    fn function(&mut self, place: Place) {
        let Some(name) = self.word(0).filter(|_| self.test) else {
            self.abandon();
            return;
        };
        self.next = self.next.saturating_add(1);
        let modules = self.modules.iter().map(|(name, _)| name.clone());
        let path: Vec<String> = modules.chain([name]).collect();
        for (at, doc) in std::mem::take(&mut self.docs) {
            match notes::read(&doc) {
                Ok(found) => self.out.tags.extend(found.into_iter().map(|cited| Tag {
                    rows: cited.rows,
                    picture: cited.picture,
                    case: cited.case,
                    path: path.clone(),
                    place: place.clone(),
                })),
                Err(fault) => {
                    let line = Place::at(self.file, at);
                    self.out.findings.push(fault.at(line));
                }
            }
        }
        self.test = false;
    }
}

#[cfg(test)]
mod tests;
