// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use cockpit_link::HEAD;

use super::*;

const SIZE: [u16; 2] = [40, 50];
const BYTES: usize = 40 * 50 * PIXEL;

fn n(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Changes the pixel at `at`.
fn paint(rgba: &mut [u8], [x, y]: [usize; 2]) {
    rgba[(y * 40 + x) * PIXEL + 1] ^= 0xFF;
}

#[test]
fn nothing_but_what_has_changed_is_found() {
    let before = vec![7; BYTES];
    assert_eq!(changed(&before, &before, SIZE), []);
    // The corners, two in one band, and two in bands next to each other.
    for (pixels, parts) in [
        (vec![[0, 0]], vec![([0, 0], [1, 1])]),
        (vec![[39, 49]], vec![([39, 49], [1, 1])]),
        (vec![[5, 3], [9, 12]], vec![([5, 3], [5, 10])]),
        (vec![[9, 3], [5, 12]], vec![([5, 3], [5, 10])]),
        (
            vec![[3, 15], [3, 16]],
            vec![([3, 15], [1, 1]), ([3, 16], [1, 1])],
        ),
    ] {
        let mut now = before.clone();
        for at in &pixels {
            paint(&mut now, *at);
        }
        assert_eq!(changed(&before, &now, SIZE), parts, "{pixels:?}");
    }
}

#[test]
fn a_small_change_is_a_short_message_and_a_large_one_is_sent_whole() {
    let before = vec![7; BYTES];
    let length = |now: &[u8]| message((n(2), now), (n(1), &before), SIZE).map(|sent| sent.len());
    let head = FromDeck::Picture(Picture::whole(n(1), SIZE).unwrap()).packet();
    let head = head.as_bytes().len();
    assert!(head > HEAD);
    let mut now = before.clone();
    // The same pixels under a new number are still a picture.
    assert_eq!(length(&now), Some(head + PIXEL));
    paint(&mut now, [20, 20]);
    assert_eq!(length(&now), Some(head + PIXEL));
    paint(&mut now, [22, 21]);
    assert_eq!(length(&now), Some(head + 6 * PIXEL));
    assert_eq!(length(&[8; BYTES]), None);
    assert_eq!(length(&now[PIXEL..]), None, "it is of another size");
}
