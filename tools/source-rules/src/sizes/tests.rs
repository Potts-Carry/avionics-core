// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::code::code;

fn found(file: &str, text: &str) -> Vec<String> {
    check(Path::new(file), text, &code(text))
        .into_iter()
        .map(|finding| finding.to_string())
        .collect()
}

#[test]
fn names_that_say_nothing_are_found() {
    for file in [
        "a/mod.rs",
        "a/utils.rs",
        "helpers.rs",
        "common.rs",
        "a/b 2.rs",
        "a.rs.bak",
        "a.toml.orig",
        "folder 2",
    ] {
        assert!(name(Path::new(file)).is_some(), "{file}");
    }
    for file in ["a/model.rs", "a2.rs", "utils/a.rs", "requirements.md"] {
        assert_eq!(name(Path::new(file)), None, "{file}");
    }
}

#[test]
fn a_file_has_a_limit() {
    assert_eq!(found("a.rs", &"// x\n".repeat(FILE_LINES)), [""; 0]);
    assert_eq!(
        found("a.rs", &"// x\n".repeat(FILE_LINES + 1)),
        ["a.rs:1: 501 lines, at most 500"]
    );
}

#[test]
fn a_library_file_only_lists() {
    let good = "// SPDX\n//! About.\n#![no_std]\npub mod a;\npub use a::B;\n";
    assert_eq!(found("lib.rs", good), [""; 0]);
    assert_eq!(
        found("lib.rs", "// SPDX\nmod a;\n"),
        ["lib.rs:1: lib.rs starts with a //! line about the crate"]
    );
    assert_eq!(
        found("lib.rs", &format!("{good}fn f() {{}}\n")),
        ["lib.rs:6: lib.rs holds only modules and re-exports"]
    );
    let long = format!("{good}{}", "mod x;\n".repeat(LIB_LINES));
    assert_eq!(found("lib.rs", &long).len(), 1);
}

#[test]
fn a_function_has_a_limit() {
    let function = |lines: usize| {
        let body = "    a();\n".repeat(lines - 2);
        format!("struct S;\nfn big(\"{{\", x: [u8; 2]) {{\n{body}}}\nfn small() {{}}\n")
    };
    assert_eq!(found("a.rs", &function(FUNCTION_LINES)), [""; 0]);
    assert_eq!(
        found("a.rs", &function(FUNCTION_LINES + 1)),
        ["a.rs:2: function big has 81 lines, at most 80"]
    );
}

#[test]
fn a_struct_has_a_limit_of_fields() {
    let fields = |n: usize| "    #[a(b, c)]\n    x: Map<u8, fn(u8, u8) -> Vec<u8>>,\n".repeat(n);
    let named = |n: usize| format!("struct Big<T: A<u8>> where T: B {{\n{}}}\n", fields(n));
    assert_eq!(found("a.rs", &named(MEMBERS)), [""; 0]);
    assert_eq!(
        found("a.rs", &named(MEMBERS + 1)),
        ["a.rs:1: struct Big has 31 fields, at most 30"]
    );
    let tuple = |n: usize| format!("struct Big({});\n", vec!["pub Pair<u8, u8>"; n].join(", "));
    assert_eq!(found("a.rs", &tuple(MEMBERS)), [""; 0]);
    assert_eq!(found("a.rs", &tuple(MEMBERS + 1)).len(), 1);
    assert_eq!(found("a.rs", "struct Unit;\n"), [""; 0]);
}

#[test]
fn an_enum_has_a_limit_of_variants() {
    let named = |n: usize| {
        let variants = "    A(u8, u8),\n    B { x: u8, y: u8 },\n    C = 1 << 3,\n".repeat(n / 3);
        format!(
            "enum Big {{\n{variants}{}}}\n",
            "    /// Word, word.\n    D,\n".repeat(n % 3)
        )
    };
    assert_eq!(found("a.rs", &named(MEMBERS)), [""; 0]);
    assert_eq!(
        found("a.rs", &named(MEMBERS + 1)),
        ["a.rs:1: enum Big has 31 variants, at most 30"]
    );
}

#[test]
fn a_counter_says_what_happens_at_its_end() {
    let found = |text: &str| counters(Path::new("a.rs"), &code(text)).len();
    assert_eq!(found("n += 1;"), 1);
    assert_eq!(found("*n +=1 ;"), 1);
    assert_eq!(found("n += 1u32; n += 1_usize;"), 2);
    for good in [
        "n += 10;",
        "n += 1_000;",
        "n += 1.5;",
        "n += step;",
        "n = n.wrapping_add(1);",
        "// n += 1;",
    ] {
        assert_eq!(found(good), 0, "{good}");
    }
}
