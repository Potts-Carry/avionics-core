// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// The words that are left of `text` once its tests are gone.
fn left(text: &str) -> Vec<String> {
    let word = |token: Token| match token.kind {
        Kind::Word(word) => Some(word),
        _ => None,
    };
    without_tests(&code(text))
        .into_iter()
        .filter_map(word)
        .collect()
}

#[test]
fn only_what_stands_under_the_attribute_goes() {
    for test in [
        "fn t() { a; }",
        "fn t<A, B>(a: A, b: B) -> C<{ 1 }> where A: X, B: Y { a; }",
        "#[test]\nfn t() {}",
        "pub(crate) fn t<A, B>() {}",
        "mod t;",
        "mod t { fn a() {} }",
        "use t::{a, b};",
        "const T: [u8; 2] = [1, 2];",
        "let t: Map<A, B> = c;",
    ] {
        let text = format!("#[cfg(test)]\n{test}\nfn kept() {{}}\n");
        assert_eq!(left(&text), ["fn", "kept"], "{test}");
    }
}

#[test]
fn a_field_a_variant_and_an_arm_end_with_themselves() {
    for (holder, last) in [
        ("struct S { #[cfg(test)] t: u8, }", "S"),
        ("struct S { #[cfg(test)] pub t: u8 }", "S"),
        ("struct S { #[cfg(test)] pub(crate) t: [u8; 2], }", "S"),
        ("enum S { #[cfg(test)] T, }", "S"),
        ("enum S { #[cfg(test)] T(u8) }", "S"),
    ] {
        let text = format!("{holder}\nfn kept() {{}}\n");
        let left = left(&text);
        assert_eq!(left[1..], [last, "fn", "kept"], "{holder}");
    }
    let arms = "match a { #[cfg(test)] T => { t } B => kept(), }";
    assert_eq!(left(arms), ["match", "a", "B", "kept"]);
}

#[test]
fn a_brace_around_a_generic_argument_opens_no_body() {
    let tokens = code("fn f() -> A<{ N }, { M }> { body }");
    let open = opening(&tokens, 0, &['{']).unwrap();
    assert!(is_word(tokens.get(open + 1), "body"));
    assert_eq!(opening(&code("fn f() -> A<{ N }>;"), 0, &['{']), None);
}
