// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn read(text: &str) -> (Result<(), Error>, Steps) {
    let mut steps = Steps::new();
    let result = parse("2", Path::new("p.md"), text, &mut steps);
    (result, steps)
}

#[test]
fn standard_and_optional_lines_make_one_step() {
    let (result, steps) =
        read("## `fms 7`: 3 rows\n\nstd: CNS 001-002 (2)\nopt: SYS 009 (1)\n## other\n");
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(steps.get("fms 7").map(Vec::len), Some(3));
}

#[test]
fn a_count_that_does_not_match_is_an_error() {
    for text in [
        "## `s`: 2 rows\nstd: CNS 001 (1)\n",
        "## `s`: 1 rows\nstd: CNS 001 (2)\n",
        "## `s`: 1 rows\nstd: CNS 1 (1)\n",
        "## `s`\nstd: CNS 001 (1)\n",
        "## `s`: 0 rows\n## `s`: 0 rows\n",
    ] {
        let (result, _) = read(text);
        assert!(matches!(result, Err(Error::BadStep { .. })), "{text}");
    }
}
