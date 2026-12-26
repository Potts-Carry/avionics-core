// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Where a click in the cockpit lands on the picture.

use super::*;

const SIZE: [u16; 2] = [1_024, 768];

fn touched(said: Option<FromCockpit>) -> (Phase, [f32; 2]) {
    match said {
        Some(FromCockpit::Touch { phase, at, .. }) => (phase, at),
        other => panic!("no touch but {other:?}"),
    }
}

#[test]
fn the_lowest_texel_is_the_last_row() {
    let mut mouse = Mouse::new(SIZE);
    mouse.point(Some([0, 0]));
    assert_eq!(touched(mouse.press()), (Phase::Down, [0.5, 767.5]));
    mouse.point(Some([1_023, 767]));
    assert_eq!(touched(mouse.drag()), (Phase::Moved, [1_023.5, 0.5]));
}

#[test]
fn a_finger_that_leaves_the_screen_is_lifted_at_its_edge() {
    let mut mouse = Mouse::new(SIZE);
    mouse.point(Some([10, 10]));
    mouse.press();
    mouse.point(None);
    assert_eq!(mouse.drag(), None);
    assert!(mouse.takes_clicks());
    assert_eq!(touched(mouse.lift(Phase::Up)), (Phase::Up, [10.5, 757.5]));
    assert!(!mouse.takes_clicks());
    assert_eq!(mouse.lift(Phase::Up), None);
}

#[test]
fn beside_the_screen_nothing_is_touched() {
    let mut mouse = Mouse::new(SIZE);
    assert_eq!(mouse.press(), None);
    assert_eq!(mouse.turn_wheel(1), None);
    mouse.point(Some([5, 5]));
    assert_eq!(mouse.turn_wheel(0), None);
    let turned = FromCockpit::Wheel {
        at: [5.5, 762.5],
        rows: -2.0,
    };
    assert_eq!(mouse.turn_wheel(-2), Some(turned));
}
