// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use cockpit_link::{End as Side, FromDeck, HEAD, Head};

use super::*;

const SIZE: [u16; 2] = [700, 500];
const ONE: NonZeroU64 = NonZeroU64::MIN;

fn pixels(of: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    let [width, height] = SIZE.map(usize::from);
    let all = (0..height).flat_map(|down| (0..width).map(move |across| (across, down)));
    all.flat_map(|(across, down)| {
        let [red, green, blue] = of(across, down);
        // The fourth byte means nothing.
        [red, green, blue, 0]
    })
    .collect()
}

fn ramp() -> Vec<u8> {
    pixels(|across, down| [(across % 256) as u8, (down % 256) as u8, 9])
}

/// Does what a page does with the messages: draws them over the picture it has.
fn draw(canvas: &mut [u8], messages: &[(Packet, Vec<u8>)]) -> Vec<Picture> {
    let mut drawn = Vec::new();
    for (fields, file) in messages {
        let bytes = [fields.as_bytes(), file].concat();
        let (head, body) = bytes.split_first_chunk::<HEAD>().unwrap();
        let head = Head::read(*head, Side::Deck).unwrap();
        let (fields, file) = body.split_at(head.fields());
        assert_eq!(file.len(), head.rest());
        let Some(FromDeck::Picture(picture)) = FromDeck::read(&head, fields).unwrap() else {
            panic!("no picture")
        };
        let mut reader = png::Decoder::new(std::io::Cursor::new(file))
            .read_info()
            .unwrap();
        let mut part = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut part).unwrap();
        let [width, height] = picture.part();
        assert_eq!([info.width, info.height], [width.into(), height.into()]);
        let each = info.color_type.samples();
        for (index, pixel) in part.chunks(each).enumerate() {
            let [left, top] = picture.at().map(usize::from);
            let (down, across) = (index / usize::from(width), index % usize::from(width));
            let place = ((top + down) * usize::from(SIZE[0]) + left + across) * 4;
            if pixel.get(3).is_none_or(|alpha| *alpha == 255) {
                canvas[place..place + 3].copy_from_slice(&pixel[..3]);
            } else {
                assert_eq!(pixel, [0; 4], "a pixel is there or not");
            }
        }
        drawn.push(picture);
    }
    drawn
}

#[test]
fn a_page_without_a_picture_gets_all_of_it() {
    let rgba = ramp();
    let messages = messages(ONE, SIZE, None, &rgba).unwrap();
    let mut canvas = vec![0; rgba.len()];
    let drawn = draw(&mut canvas, &messages);
    assert_eq!(canvas, rgba);
    let more: Vec<u16> = drawn.iter().map(Picture::more).collect();
    assert_eq!(more, [3, 2, 1, 0]);
    let stands_alone = |part: &Picture| part.builds_on().is_none() && part.number() == ONE;
    assert!(drawn.iter().all(stands_alone));
}

#[test]
fn a_page_with_the_picture_before_gets_what_has_changed() {
    let before = ramp();
    // A line across two parts, and a dot in a third.
    let rgba = pixels(|across, down| match (across, down) {
        (500..=520, 100) => [255, 0, 0],
        (3, 450) => [0, 255, 0],
        _ => [(across % 256) as u8, (down % 256) as u8, 9],
    });
    let two = NonZeroU64::new(2).unwrap();
    let messages = messages(two, SIZE, Some((ONE, &before)), &rgba).unwrap();
    let mut canvas = before.clone();
    let drawn = draw(&mut canvas, &messages);
    assert_eq!(canvas, rgba);
    let areas: Vec<_> = drawn.iter().map(|part| (part.at(), part.part())).collect();
    let expected = [
        ([500, 100], [12, 1]),
        ([512, 100], [9, 1]),
        ([3, 450], [1, 1]),
    ];
    assert_eq!(areas, expected);
    assert!(drawn.iter().all(|part| part.builds_on() == Some(ONE)));
    assert!(messages.iter().all(|(_, file)| file.len() < 200));
}

#[test]
fn what_is_as_before_is_left_to_the_page() {
    let before = ramp();
    let mut rgba = before.clone();
    let row = usize::from(SIZE[0]) * 4;
    // Two dots with much between them that stays.
    for place in [0, 200 * row + 400] {
        rgba[place] ^= 0xFF;
    }
    let two = NonZeroU64::new(2).unwrap();
    let messages = messages(two, SIZE, Some((ONE, &before)), &rgba).unwrap();
    let mut empty = vec![0; rgba.len()];
    draw(&mut empty, &messages);
    let coloured = empty
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| **pixel != [0; 4]);
    assert_eq!(coloured.count(), 2);
}

#[test]
fn the_same_picture_needs_no_message() {
    let rgba = ramp();
    let two = NonZeroU64::new(2).unwrap();
    assert!(
        messages(two, SIZE, Some((ONE, &rgba)), &rgba)
            .unwrap()
            .is_empty()
    );
}
