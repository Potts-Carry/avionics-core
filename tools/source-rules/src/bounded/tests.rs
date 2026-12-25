// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::code::{code, without_tests};

fn found(text: &str) -> Vec<(usize, String)> {
    let tokens = without_tests(&code(text));
    check(Path::new("a.rs"), text, &tokens)
        .into_iter()
        .map(|finding| (finding.line, finding.what))
        .collect()
}

#[test]
fn loops_without_a_limit_are_found() {
    for line in [
        "while more() {}",
        "loop {}",
        "for i in 0.. {}",
        "for (i, x) in (0..).zip(list) {}",
        "let all = 1..;",
        "for (i, x) in zip(0.., list) {}",
        "take((get(a), 0..))",
        "match n { 1 => zip(0..), _ => none }",
        "same = zip(0.., a) == b;",
        "match n { 1 if any(0..) => {} _ => {} }",
        "t[sum(0..)] = 1;",
        "take(P { a: 0.., b });",
        "take(P { a: Some(0..) });",
        "match N { 1 => Some(0..), _ => c }",
        "take(&mut (0.., 1));",
        "let all = (a + b)..;",
        "let all = { 0.. };",
        "take(P { a: 0.. });",
        "for i in n?.. {}",
        "if A { r = Some(0..) } if b {}",
        "if A { r = Some(0..); } if b {}",
        "if A { a::b(Some(0..)) } if b {}",
        "match n { 1 if any::<u8>(0..) => {} _ => {} }",
        "let all = any::<A<u8>>(0..) | n;",
        "match n { 1 if any!(0..) => {} _ => {} }",
        "match n { 1 if (self.any)(0..) => {} _ => {} }",
        "match n { 1 => (0.., 1), _ => c }",
        "core::iter::repeat(1)",
        "list.iter().cycle()",
        "successors(None, f)",
        "from_fn(f)",
        "repeat_with(f)",
    ] {
        let text = format!("fn f() {{\n    {line}\n}}\n");
        assert_eq!(found(&text).len(), 1, "{line}: {:?}", found(&text));
        assert_eq!(found(&text)[0].0, 2, "{line}");
    }
}

#[test]
fn loops_with_a_limit_pass() {
    for line in [
        "for i in 0..4 {}",
        "for x in list.iter().take(3) {}",
        "let tail = &list[1..];",
        "let tail = list.get(1..=2);",
        "let tail = list.get(1..);",
        "let tail = list.get_mut(at(a)..);",
        "list.copy_within(4.., 0);",
        "if (5..).contains(&n) {}",
        "match n { (5.., 1) => {} _ => {} }",
        "match n { Some(5..) | None => {} _ => {} }",
        "match n { Some((5.., 1)) if a => {} _ => {} }",
        "if let Some(5..) = n {}",
        "let all = matches!(n, Some(5..));",
        "match n { P { a: 5.., b } => {} _ => {} }",
        "match n { P { a: Some(5..) } => {} _ => {} }",
        "match n { P { a: (5.., 1) } => {} _ => {} }",
        "match n { P { a: Q { b: 5.., c } } => {} _ => {} }",
        "if let P { a: Some(5..) } = n {}",
        "if let P { a: 5.. } = n {}",
        "match n { P::<u8> { a: 5.., b } => {} _ => {} }",
        "match n { P { a: (1, 2), b: Some(5..) } => {} _ => {} }",
        "for i in list.get(n?..) {}",
        "match n { &mut (5.., 1) => {} _ => {} }",
        "match n { &mut [5.., 1] => {} _ => {} }",
        "let (5.., b) = n else { return };",
        "let All { a, .. } = all;",
        "let new = All { a, ..old };",
        "if let Some(..) = x {}",
        "match n { 0.. => {} _ => {} }",
        "let word = \"while loop\"; // while loop",
        "#[doc = \"loop\"] let a = 1;",
    ] {
        let text = format!("fn f() {{\n    {line}\n}}\n");
        assert_eq!(found(&text), [], "{line}");
    }
}

#[test]
fn a_value_that_a_function_returns_is_no_pattern() {
    let text = "fn f() -> Pair { Pair(0.., 1) }";
    assert_eq!(found(text).len(), 1);
    assert_eq!(found(&format!("impl Pair {{ {text} }}")).len(), 1);
}

#[test]
fn a_function_that_calls_itself_is_found_at_its_head() {
    let text = "struct S;\nfn f(n: u8) -> u8 {\n    f(n)\n}\n";
    assert_eq!(found(text), [(2, "function f calls itself".into())]);
}

#[test]
fn a_reason_on_the_line_above_is_enough() {
    let with = |above: &str| format!("fn f() {{\n    {above}\n    loop {{}}\n}}\n");
    assert_eq!(found(&with("// bounded: ends after eight, see N")), []);
    for above in ["// bounded:", "// bounded: ", "// why not", ""] {
        assert_eq!(found(&with(above)).len(), 1, "{above:?}");
    }
}

#[test]
fn tests_may_loop() {
    let text = "#[cfg(test)]\nmod tests {\n    fn f() { loop {} }\n}\nfn g() { loop {} }\n";
    assert_eq!(found(text).len(), 1);
    assert_eq!(found(text)[0].0, 5);
}
