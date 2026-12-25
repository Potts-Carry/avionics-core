// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn named(path: &str, library: bool) -> Option<(String, String)> {
    target(Path::new(path), "probe", library).map(|(b, m)| (b, m.join("::")))
}

/// Binary ids as `cargo nextest list` prints them.
#[test]
fn binary_ids_and_module_paths_follow_the_runner() {
    for (path, binary, module) in [
        ("src/lib.rs", "probe", ""),
        ("src/a/tests.rs", "probe", "a::tests"),
        ("src/main.rs", "probe::bin/probe", ""),
        ("src/bin/one.rs", "probe::bin/one", ""),
        ("src/bin/two/main.rs", "probe::bin/two", ""),
        ("src/bin/two/m.rs", "probe::bin/two", "m"),
        ("tests/it.rs", "probe::it", ""),
        ("tests/multi/main.rs", "probe::multi", ""),
        ("tests/multi/m.rs", "probe::multi", "m"),
    ] {
        let expected = Some((binary.to_string(), module.to_string()));
        assert_eq!(named(path, true), expected, "{path}");
    }
}

#[test]
fn without_a_library_the_modules_belong_to_the_program() {
    let expected = Some(("probe::bin/probe".to_string(), "a".to_string()));
    assert_eq!(named("src/a.rs", false), expected);
}

#[test]
fn other_folders_have_no_name() {
    for path in ["build.rs", "benches/b.rs", "examples/e.rs", "a.rs"] {
        assert_eq!(named(path, true), None, "{path}");
    }
}
