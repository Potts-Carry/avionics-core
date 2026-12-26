// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

const WORKSPACE: &str = "[workspace]\nmembers = [\"a\"]\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n\n[workspace.lints.clippy]\npanic = \"forbid\"\nexit = \"forbid\"\n";

fn found(text: &str) -> Vec<String> {
    all(text, false)
}

fn all(text: &str, logic: bool) -> Vec<String> {
    let has_unsafe = false;
    let kind = Kind { logic, has_unsafe };
    check(Path::new("Cargo.toml"), text, WORKSPACE, kind)
        .into_iter()
        .map(|finding| finding.what)
        .collect()
}

#[test]
fn a_crate_inherits_the_lints_or_repeats_them_all() {
    let package = "[package]\nname = \"a\"\n";
    assert_eq!(
        found(&format!("{package}\n[lints]\nworkspace = true\n")),
        [""; 0]
    );
    let rust = "[lints.rust]\nunsafe_code=\"forbid\"\n";
    let clippy = "[lints.clippy]\nexit = \"forbid\"\n# why\npanic = \"forbid\"\nmore = \"deny\"\n";
    assert_eq!(found(&format!("{package}{rust}{clippy}")), [""; 0]);
    assert_eq!(found(package).len(), 3);
    assert_eq!(
        found(&format!("{package}[lints]\nworkspace = false\n")).len(),
        3
    );
    let weaker = clippy.replace("exit = \"forbid\"", "exit = \"warn\"");
    assert_eq!(
        found(&format!("{package}{rust}{weaker}")),
        ["[lints.clippy] lacks `exit=\"forbid\"` of the workspace"]
    );
}

#[test]
fn a_crate_with_unsafe_code_denies_it_and_is_careful() {
    let kind = Kind {
        has_unsafe: true,
        ..Kind::default()
    };
    let found = |text: &str| {
        let found = check(Path::new("Cargo.toml"), text, WORKSPACE, kind).into_iter();
        found.map(|finding| finding.what).collect::<Vec<_>>()
    };
    let rust = "[lints.rust]\nunsafe_code = \"deny\"\nunsafe_op_in_unsafe_fn = \"deny\"\n";
    let clippy = "[lints.clippy]\nexit = \"forbid\"\npanic = \"forbid\"\n\
        undocumented_unsafe_blocks = \"deny\"\nmultiple_unsafe_ops_per_block = \"deny\"\n";
    let whole = format!("[package]\n{rust}{clippy}");
    assert_eq!(found(&whole), [""; 0]);
    for line in whole.lines().filter(|line| line.contains(" = ")) {
        let without = whole.replace(&format!("{line}\n"), "");
        assert_eq!(found(&without).len(), 1, "{line}");
    }
    let allowed = whole.replace("unsafe_code = \"deny\"", "unsafe_code = \"allow\"");
    assert_eq!(
        found(&allowed),
        ["[lints.rust] lacks `unsafe_code=\"deny\"` of the workspace"]
    );
    // It is stricter than it has to be.
    assert_eq!(found("[package]\n[lints]\nworkspace = true\n"), [""; 0]);
    // No other crate may do so.
    assert_eq!(all(&whole, false).len(), 1);
}

#[test]
fn the_workspace_leaves_no_crate_out() {
    assert_eq!(found(WORKSPACE), [""; 0]);
    let without = WORKSPACE.replace("[workspace]\n", "[workspace]\nexclude = [\"b\"]\n");
    assert_eq!(found(&without).len(), 1);
}

#[test]
fn a_crate_may_inherit_in_any_form_that_cargo_reads() {
    for text in [
        "[package]\n[lints]\nworkspace = true # as all do\n",
        "[package] # a\nname = \"#\"\n[lints]\nworkspace=true\n",
        "lints.workspace = true\n[package]\n",
        "lints = { workspace = true }\n[package]\n",
    ] {
        assert_eq!(found(text), [""; 0], "{text}");
    }
    assert_eq!(found("[package]\n[lints]\n# workspace = true\n").len(), 3);
}

#[test]
fn pure_logic_decides_about_overflow() {
    let lints = "[lints.rust]\nunsafe_code = \"forbid\"\n[lints.clippy]\nexit = \"forbid\"\npanic = \"forbid\"\n";
    let text = format!("[package]\n{lints}");
    assert_eq!(all(&text, false), [""; 0]);
    assert_eq!(all(&text, true).len(), 1);
    assert_eq!(
        all(&format!("{text}arithmetic_side_effects = \"warn\"\n"), true).len(),
        1
    );
    assert_eq!(
        all(&format!("{text}arithmetic_side_effects = \"deny\"\n"), true),
        [""; 0]
    );
    assert_eq!(all("[package]\n[lints]\nworkspace = true\n", true).len(), 1);
}

#[test]
fn a_crate_is_checked_however_its_manifest_is_written() {
    let unread = "a crate says what it is under [package], or its lints are not checked";
    for text in [
        "package.name = \"a\"\n",
        "package = { name = \"a\" }\n",
        "package.name = \"a\"\n[workspace]\n",
    ] {
        assert_eq!(found(text), [unread], "{text}");
    }
    for text in ["[ package ]\n", "[\"package\"]\n", "[package]\n[lints]\n"] {
        assert_eq!(found(text).len(), 3, "{text}");
    }
    let quoted = "[\"package\"]\n[\"lints\"]\n\"workspace\"\t=\ttrue\n";
    assert_eq!(found(quoted), [""; 0]);
}
