// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::code::code;

/// Whether the function `f` in `text` is found, as in a file `a.rs`.
fn found(text: &str) -> bool {
    let tokens = code(text);
    let hits = (0..tokens.len()).filter_map(|at| calls_itself(&tokens, at, "a"));
    let hits: Vec<_> = hits.collect();
    assert!(
        hits.is_empty() || hits == ["function f calls itself"],
        "{text}: {hits:?}"
    );
    !hits.is_empty()
}

#[test]
fn a_function_of_a_module() {
    for call in [
        "f(n)",
        "f::<u8>(n)",
        "self::f(n)",
        "crate::a::f(n)",
        "n.map(self::f)",
    ] {
        assert!(
            found(&format!("fn f(n: u8) -> A<{{ N }}> {{ {call} }}")),
            "{call}"
        );
    }
    for call in [
        "self.f(n)",
        "x.f(n)",
        "b::f(n)",
        "b::a::f(n)",
        "S::f(n)",
        "g(f)",
        "fn f() {}",
    ] {
        assert!(!found(&format!("fn f(n: u8) {{ {call} }}")), "{call}");
    }
}

#[test]
fn a_method() {
    let calls = [
        "self.f(n)",
        "(&self).f(n)",
        "(&mut *self).f(n)",
        "Self::f(n)",
        "Self::f::<u8>(n)",
        "n.map(Self::f)",
        "S::f(n)",
        "S::<u8>::f(n)",
        "S::<A<u8>>::f(n)",
        "<S>::f(n)",
        "<Self>::f(n)",
        "crate::b::S::f(n)",
    ];
    let heads = [
        "impl S",
        "impl<T: A<B>> S<T>",
        "impl<F: Fn(u8) -> u8> S<F>",
        "impl T for S",
        "struct A; unsafe impl<'a> x::T<u8> for S where u8: X",
    ];
    for (head, call) in heads.iter().flat_map(|head| calls.map(|call| (head, call))) {
        assert!(
            found(&format!("{head} {{ fn f(&self) {{ {call} }} }}")),
            "{head}: {call}"
        );
    }
    for call in [
        "f(n)",
        "a::f(n)",
        "self::f(n)",
        "self.inner.f(n)",
        "g(self).f(n)",
        "x::S::f(n)",
    ] {
        assert!(
            !found(&format!("impl S {{ fn f(&self) {{ {call} }} }}")),
            "{call}"
        );
    }
}

#[test]
fn a_type_that_has_the_name_from_a_trait_as_well() {
    let show = |of: &str| {
        let call = "<Self as fmt::Display>::f(self)";
        found(&format!(
            "impl fmt::{of} for S {{ fn f(&self) {{ {call} }} }}"
        ))
    };
    assert!(show("Display"));
    assert!(!show("Debug"));
    let call = |head: &str| found(&format!("{head} {{ fn f(&self) {{ <S as T>::f(self) }} }}"));
    assert!(call("impl T for S"));
    assert!(!call("impl S"));
}

#[test]
fn a_module_of_another_crate_with_the_name_of_ours() {
    assert!(!found("use other::a; fn f(n: u8) { a::f(n) }"));
}

#[test]
fn a_method_that_a_trait_provides() {
    for call in ["self.f()", "Self::f(self)", "T::f(self)"] {
        assert!(
            found(&format!("pub trait T: X {{ fn f(&self) {{ {call} }} }}")),
            "{call}"
        );
    }
    assert!(!found("trait T { fn f(); fn g() { f() } }"));
}

#[test]
fn the_type_behind_an_arrow_holds_no_method() {
    assert!(found("fn g() -> impl T { fn f() { f() } }"));
    assert!(!found("fn g() -> impl T { fn f() { Self::f() } }"));
}
