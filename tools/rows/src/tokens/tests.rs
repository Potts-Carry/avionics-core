// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn kinds(text: &str) -> Vec<Kind> {
    tokens(text).into_iter().map(|t| t.kind).collect()
}

fn word(text: &str) -> Kind {
    Kind::Word(text.into())
}

#[test]
fn strings_comments_and_characters_hide_their_contents() {
    let text = "// fn a\n/* /* fn b */ fn c */ \"fn d \\\" e\" r#\"fn \"f\"# b\"g\" '{' '\\'' 'x";
    assert_eq!(
        kinds(text),
        [
            Kind::Literal("fn d \\\" e".into()),
            Kind::Literal("fn \"f".into()),
            Kind::Literal("g".into()),
            word("x"),
        ]
    );
}

#[test]
fn doc_comments_and_raw_identifiers_are_kept() {
    let text = "/// a\n//// b\n//! c\n/** d */ /*! e */\nr#type";
    assert_eq!(
        kinds(text),
        [
            Kind::Doc("a".into()),
            Kind::OtherDoc("//! c".into()),
            Kind::OtherDoc("/** d */".into()),
            Kind::OtherDoc("/*! e */".into()),
            word("type"),
        ]
    );
}

#[test]
fn lines_are_counted_through_multi_line_tokens() {
    let at: Vec<usize> = tokens("\"a\nb\"\n/*\n*/\nfn")
        .iter()
        .map(|t| t.at)
        .collect();
    assert_eq!(at, [0, 4]);
}
