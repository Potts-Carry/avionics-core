// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::code::{code, without_tests};

fn found(text: &str) -> usize {
    check(Path::new("a.rs"), &without_tests(&code(text))).len()
}

#[test]
fn code_from_elsewhere_is_found() {
    for text in [
        "include!(\"a.inc\");",
        "core::include!(\"a.inc\");",
        "#[path = \"b.txt\"]\nmod b;",
        "include![\"a.inc\"];",
        "use core::include as text;",
        "use core::{concat, include as text};",
        "use core::{fmt::*, include as text};",
        "#[cfg_attr(all(), path = \"b.txt\")]\nmod b;",
        "pub mod tests;",
        "mod tests { fn f() {} }",
        "#[cfg(any(test, x))]\nmod tests;",
    ] {
        assert_eq!(found(text), 1, "{text}");
    }
}

#[test]
fn data_and_marked_tests_pass() {
    for text in [
        "const A: &str = include_str!(\"a.tsv\");",
        "#[cfg(test)]\nmod tests;",
        "fn path(path: &str) {}",
        "let include = 1;",
        "use a::b;\nfn c() { d(e, include as u32) }",
        "let a = include != 1;",
        "let a = [path, 1];",
        "a[path] = 1;",
        "#[other(path = \"b\")]\nfn a() {}",
    ] {
        assert_eq!(found(text), 0, "{text}");
    }
}
