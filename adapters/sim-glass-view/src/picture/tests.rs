// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A picture counts only with the mark behind it.

use super::*;

/// Two rows of one pixel, each with a gap of four bytes.
const LINES: [u8; 16] = [1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0];

#[test]
fn rows_with_the_mark_behind_them_are_the_picture() {
    let whole = [&LINES[..], &MARK].concat();
    let rgba = rows(&whole, 16, 8, 4).expect("a picture");
    assert_eq!(rgba, [1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn rows_that_the_gpu_did_not_finish_are_no_picture() {
    let unwritten = [&LINES[..], &[0; 4]].concat();
    for bytes in [&unwritten[..], &LINES, &LINES[..8], &[]] {
        let refused = rows(bytes, 16, 8, 4);
        assert!(
            matches!(refused, Err(GlassViewError::Unfinished)),
            "{refused:?}"
        );
    }
}
