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

/// The gaps are as long as the GPU asks for, and are not empty here: none of their bytes may
/// come into the picture.
#[test]
fn rows_of_any_width_come_without_their_gaps() {
    for width in [1, 3, 63, 64, 65, 127, 1024, 1151] {
        let row = width * BYTES_PER_PIXEL as usize;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        for height in [1, 2, 5] {
            // Of 251 values in turn, so that no row is like the one above it.
            let picture: Vec<u8> = (0..row * height).map(|at| (at % 251) as u8).collect();
            let mut bytes = Vec::new();
            for line in picture.chunks_exact(row) {
                bytes.extend(line);
                bytes.resize(bytes.len() + padded - row, 0xFF);
            }
            bytes.extend(MARK);
            let rgba = rows(&bytes, padded * height, padded, row).expect("a picture");
            assert!(rgba == picture, "{width} by {height} pixels");
        }
    }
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
