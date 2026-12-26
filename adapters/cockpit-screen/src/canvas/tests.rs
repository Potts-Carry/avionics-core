// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Parts make the picture that was meant, or none.

use super::*;

const SIZE: [u16; 2] = [3, 2];

fn n(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// The shades of the pixels, all of which have four bytes alike.
fn shades(canvas: &Canvas) -> Vec<u8> {
    canvas.rgba().chunks(4).map(|pixel| pixel[0]).collect()
}

/// Gives `canvas` a part whose pixels are all of `shade`.
fn give(canvas: &mut Canvas, picture: Picture, shade: u8) -> Result<Brought, CockpitError> {
    let pixels = vec![shade; picture.bytes()];
    let mut from = pixels.as_slice();
    let brought = canvas.take(&picture, &mut from);
    if brought.is_ok() {
        assert!(from.is_empty(), "all of it is read");
    }
    brought
}

fn part(numbers: (u64, Option<u64>), place: ([u16; 2], [u16; 2]), more: u16) -> Picture {
    let numbers = (n(numbers.0), numbers.1.map(n));
    Picture::part_of(numbers, SIZE, place, more).unwrap()
}

/// With the picture 4, all of shade 1.
fn painted() -> Canvas {
    let mut canvas = Canvas::new(SIZE);
    let whole = Picture::whole(n(4), SIZE).unwrap();
    assert_eq!(give(&mut canvas, whole, 1).unwrap(), Brought::Whole(n(4)));
    assert_eq!((canvas.size(), shades(&canvas)), (SIZE, vec![1; 6]));
    canvas
}

#[test]
fn a_part_changes_its_rectangle_alone() {
    let mut canvas = painted();
    let changed = part((5, Some(4)), ([1, 1], [2, 1]), 0);
    let brought = give(&mut canvas, changed, 7).unwrap();
    assert_eq!(brought, Brought::Whole(n(5)));
    assert_eq!(shades(&canvas), [1, 1, 1, 1, 7, 7]);
    assert!(canvas.is(n(5)) && !canvas.is(n(4)));
}

#[test]
fn a_picture_is_there_when_its_last_part_has_come() {
    let mut canvas = painted();
    let first = part((5, None), ([0, 0], [1, 2]), 1);
    assert_eq!(give(&mut canvas, first, 7).unwrap(), Brought::Part);
    assert!(!canvas.is(n(4)) && !canvas.is(n(5)));
    let last = part((5, None), ([1, 0], [2, 1]), 0);
    assert_eq!(give(&mut canvas, last, 8).unwrap(), Brought::Whole(n(5)));
    // What no part covers is black, and not what was there.
    assert_eq!(shades(&canvas), [7, 8, 8, 7, 0, 0]);
}

#[test]
fn a_change_of_a_picture_that_is_not_here_is_passed_over() {
    let mut canvas = painted();
    let place = ([0, 0], [1, 1]);
    let brought = give(&mut canvas, part((6, Some(5)), place, 1), 7).unwrap();
    assert_eq!(brought, Brought::Part);
    let brought = give(&mut canvas, part((6, Some(5)), place, 0), 7).unwrap();
    assert_eq!(brought, Brought::Lacks);
    assert!(canvas.is(n(4)) && !canvas.is(n(6)));
    assert_eq!(shades(&canvas), [1; 6]);
    // The next that builds on what is here is taken.
    let brought = give(&mut canvas, part((7, Some(4)), place, 0), 7).unwrap();
    assert_eq!(brought, Brought::Whole(n(7)));
}

#[test]
fn what_does_not_fit_is_refused() {
    let place = ([0, 0], [1, 1]);
    // It would find room in the one that is here.
    let other_size = Picture::whole(n(5), [3, 1]).unwrap();
    let png = part((5, None), place, 0).as_png(4).unwrap();
    let again = part((4, None), place, 0);
    for wrong in [other_size, png, again, part((3, None), place, 0)] {
        let refused = give(&mut painted(), wrong, 7);
        assert!(matches!(refused, Err(CockpitError::Fault(_))), "{wrong:?}");
    }
    for second in [
        part((5, Some(4)), place, 2),
        part((5, Some(4)), place, 0),
        part((5, None), place, 1),
        part((6, Some(4)), place, 1),
    ] {
        let mut canvas = painted();
        give(&mut canvas, part((5, Some(4)), place, 2), 7).unwrap();
        let refused = give(&mut canvas, second, 7);
        assert!(matches!(refused, Err(CockpitError::Fault(_))), "{second:?}");
    }
    let whole = Picture::whole(n(5), SIZE).unwrap();
    let short = painted().take(&whole, &mut [0_u8; 23].as_slice());
    assert!(matches!(short, Err(CockpitError::Broken(_))));
}
