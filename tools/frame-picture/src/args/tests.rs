// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn read(line: &str) -> Result<Vec<Job>, Error> {
    parse(line.split_whitespace().map(str::to_owned))
}

#[test]
fn every_group_is_a_job() {
    let jobs = read("--size 1920x1200 --out a.png a.frame --out b/b.PNG --size 8x6 b.frame");
    let job = |size, out: &str, frame: &str| Job {
        size,
        out: out.into(),
        frame: frame.into(),
    };
    let right = [
        job([1920, 1200], "a.png", "a.frame"),
        job([8, 6], "b/b.PNG", "b.frame"),
    ];
    assert_eq!(jobs.expect("two groups"), right);
}

#[test]
fn a_line_that_is_not_whole_is_refused() {
    for line in [
        "",
        "a.frame",
        "--size 8x6 a.frame",
        "--out a.png a.frame",
        "--size 8x6 --out a.png",
        "--size 8x6 --out a.png a.frame b.frame",
        "--size 8x6 --size 8x6 --out a.png a.frame",
        "--size 8x6 --out a.png a.frame --size 8x6 --out a.png b.frame",
        "--size 0x6 --out a.png a.frame",
        "--size 8 --out a.png a.frame",
        "--size 8x-6 --out a.png a.frame",
        "--size 8x6 --out a.frame a.frame",
        "--size 8x6 --out a.png a.png",
        "--size 8x6 --out a.png --frame a.frame",
    ] {
        assert!(matches!(read(line), Err(Error::Usage(_))), "{line}");
    }
}
