// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::seen::{Scale, scales};

fn ticks(lines: &str, view: [f32; 2]) -> Vec<(f32, Mark)> {
    let mut out = Vec::new();
    scales(lines)
        .ticks(Scale::Tape, view, |value, mark| out.push((value, mark)))
        .unwrap();
    out
}

#[test]
fn a_short_tick_is_left_out_where_a_long_one_stands() {
    // The feet of 02177-03b#s2-1-altimeter and those of 02537-03a#s2-1-altimeter.
    let small = "tape major 100 - -\ntape minor 20 - -";
    let large = "tape major 500 - -\ntape minor 100 - -";
    let (long, short) = (Mark::Major, Mark::Minor);
    assert_eq!(
        ticks(small, [1_070.0, 1_150.0]),
        [
            (1_100.0, long),
            (1_080.0, short),
            (1_120.0, short),
            (1_140.0, short)
        ]
    );
    assert_eq!(
        ticks(large, [1_400.0, 1_600.0]),
        [(1_500.0, long), (1_400.0, short), (1_600.0, short)]
    );
}

#[test]
fn a_long_tick_that_ends_earlier_leaves_the_short_one_beyond_it() {
    let all = ticks("tape major 10 -10 10\ntape minor 10 -20 20", [-90.0, 90.0]);
    let short = all.into_iter().filter(|(_, mark)| *mark == Mark::Minor);
    let short: Vec<f32> = short.map(|(value, _)| value).collect();
    assert_eq!(short, [-20.0, 20.0]);
}

#[test]
fn a_scale_has_only_its_own_marks() {
    let all = scales("tape label 10 - -\ncard label 30 - -\ncard major 10 - -");
    let every = |scale, mark| {
        all.of(scale, mark)
            .map(|marks| marks.every)
            .collect::<Vec<_>>()
    };
    assert_eq!(every(Scale::Tape, Mark::Label), [10.0]);
    assert_eq!(every(Scale::Card, Mark::Label), [30.0]);
    assert_eq!(every(Scale::Tape, Mark::Major), []);
}

#[test]
fn a_view_that_is_no_number_has_no_ticks_and_one_that_is_too_wide_is_an_error() {
    let lines = "tape major 10 - -";
    assert_eq!(ticks(lines, [f32::NAN; 2]), []);
    let wide = scales(lines).ticks(Scale::Tape, [0.0, 1e4], |_, _| ());
    assert_eq!(wide, Err(TooManyMarks));
}
