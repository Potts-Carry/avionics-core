// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn read(line: &str) -> Result<Args, Error> {
    parse(line.split_whitespace().map(String::from))
}

fn refused(line: &str) -> String {
    match read(line) {
        Err(error @ Error::Usage(_)) => error.to_string(),
        other => format!("accepted: {other:?}"),
    }
}

const FULL: &str = "--table 2=r.md --steps 2=p.md --junit j.xml --src .";

#[test]
fn a_complete_line_is_read() {
    let args = read(&format!("{FULL} --done s1 --pictures d --out o")).unwrap();
    assert_eq!(args.tables, [("2".to_string(), PathBuf::from("r.md"))]);
    assert_eq!(args.done, ["s1"]);
}

#[test]
fn every_missing_argument_is_named() {
    let said = refused("");
    for wanted in [
        "missing --table DECK=FILE",
        "--steps DECK=FILE",
        "--junit FILE",
        "--src DIR",
    ] {
        assert!(said.contains(wanted), "{said}");
    }
    let said = refused("--table 2=r.md --steps 2=p.md --src .");
    assert!(said.starts_with("missing --junit FILE\n"), "{said}");
}

#[test]
fn a_wrong_argument_says_what_it_wants() {
    for (line, wanted) in [
        ("--junit", "--junit needs FILE after it"),
        ("--done --src x", "--done needs STEP after it"),
        (
            "--table r.md",
            "--table needs DECK=FILE with a numeric deck, got `r.md`",
        ),
        ("--steps x=p.md", "--steps needs DECK=FILE"),
        ("--tables 2=r.md", "unknown argument `--tables`"),
        ("--out a --out b", "--out given twice"),
    ] {
        let said = refused(line);
        assert!(said.contains(wanted), "{line}: {said}");
    }
}
