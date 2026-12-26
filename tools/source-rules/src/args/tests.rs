// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn read(line: &str) -> Result<Args, Error> {
    parse(line.split_whitespace().map(String::from))
}

#[test]
fn every_flag_is_read() {
    let args =
        read("--root . --words w.txt --words-exempt a --words-exempt b --logic c --unsafe d.rs")
            .unwrap();
    assert_eq!(args.root, PathBuf::from("."));
    assert_eq!(args.words, PathBuf::from("w.txt"));
    assert_eq!(args.exempt, [PathBuf::from("a"), PathBuf::from("b")]);
    assert_eq!(args.logic, [PathBuf::from("c")]);
    assert_eq!(args.unsafe_files, [PathBuf::from("d.rs")]);
}

#[test]
fn a_wrong_line_says_how_it_is_written() {
    for line in [
        "",
        "--root .",
        "--words w.txt",
        "--root . --words",
        "--root --words w.txt",
        "--root . --words w.txt --other x",
    ] {
        let error = read(line).unwrap_err().to_string();
        assert!(error.contains(USAGE), "{line}: {error}");
    }
}
