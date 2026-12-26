// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use crate::Due::{self, Nothing, Now, Soon};
use crate::Turns;

/// The places of those that are drawn.
fn drawn<const N: usize>(turns: &mut Turns, due: [Due; N]) -> Vec<usize> {
    let drawn = turns.take(due).into_iter().enumerate();
    drawn
        .filter(|(_, is)| *is)
        .map(|(place, _)| place)
        .collect()
}

#[test]
fn those_that_can_wait_are_drawn_one_in_each_frame_and_in_turn() {
    let mut turns = Turns::new();
    let mut frames = |due: [Due; 3], count: usize| -> Vec<Vec<usize>> {
        (0..count).map(|_| drawn(&mut turns, due)).collect()
    };
    assert_eq!(frames([Soon; 3], 4), [[0], [1], [2], [0]]);
    // The next in turn has nothing new, and nobody waits for it.
    assert_eq!(frames([Soon, Nothing, Soon], 3), [[2], [0], [2]]);
    assert_eq!(frames([Nothing, Soon, Nothing], 2), [[1], [1]]);
    assert_eq!(frames([Soon; 3], 1), [[2]]);
}

#[test]
fn all_that_cannot_wait_are_drawn_at_once_and_the_others_wait_for_them() {
    let mut turns = Turns::new();
    assert_eq!(drawn(&mut turns, [Now; 3]), [0, 1, 2]);
    assert_eq!(drawn(&mut turns, [Soon, Now, Now]), [1, 2]);
    assert_eq!(drawn(&mut turns, [Soon, Now, Soon]), [1]);
    assert_eq!(drawn(&mut turns, [Soon; 3]), [2], "the one behind the last");
}

#[test]
fn when_nothing_is_new_nothing_is_drawn_and_the_turn_is_kept() {
    let mut turns = Turns::new();
    assert_eq!(drawn(&mut turns, [Soon; 2]), [0]);
    assert_eq!(drawn(&mut turns, [Nothing; 2]), [0; 0]);
    assert_eq!(drawn(&mut turns, [Soon; 2]), [1]);
    assert_eq!(drawn(&mut turns, []), [0; 0]);
}
