// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::collections::BTreeMap;
use std::ops::Range;

use indicate_instrument_glyphs::typeface::{Triangle, tessellate_run};

use super::*;

/// Cells to a pixel's side when a sign's ink is measured.
const FINE: usize = 16;
/// Pixels to the side of the square a sign is measured in.
const BOX: usize = 9;
/// Pixels of ink that tell two signs apart for sure. The pen is one pixel wide at the
/// smallest size, so a whole corner is one pixel, and a rounded one leaves less than half
/// of it.
const CLEAR: f32 = 0.65;

const LEFT: Range<f32> = 0.0..0.5;
const RIGHT: Range<f32> = 0.5..1.0;
const TOP: Range<f32> = 0.0..0.333;
const MIDDLE: Range<f32> = 0.333..0.667;
const FOOT: Range<f32> = 0.667..1.0;

/// Part of a sign: a share of its width and one of its height.
type Place = (Range<f32>, Range<f32>);

const CORNERS: [Place; 4] = [(LEFT, TOP), (RIGHT, TOP), (LEFT, FOOT), (RIGHT, FOOT)];

/// Signs that one could take for another, and where the guide's pages tell them apart.
const ALIKE: [(char, char, &[Place]); 15] = [
    ('5', 'S', &[(LEFT, TOP)]),
    ('8', 'B', &[(LEFT, TOP), (LEFT, FOOT)]),
    ('0', 'O', &CORNERS),
    ('0', 'D', &CORNERS),
    ('O', 'D', &[(LEFT, TOP), (LEFT, FOOT)]),
    ('2', 'Z', &[(LEFT, TOP), (RIGHT, TOP)]),
    ('1', 'I', &[(LEFT, TOP), (RIGHT, TOP)]),
    ('6', 'G', &[(LEFT, MIDDLE), (RIGHT, MIDDLE)]),
    ('U', 'V', &[(LEFT, FOOT), (RIGHT, FOOT)]),
    ('E', 'F', &[(RIGHT, FOOT)]),
    ('P', 'R', &[(RIGHT, FOOT)]),
    ('5', '6', &[(LEFT, MIDDLE)]),
    ('3', '8', &[(LEFT, TOP), (LEFT, FOOT)]),
    ('6', '8', &[(RIGHT, TOP)]),
    ('8', '9', &[(LEFT, FOOT)]),
];

/// The fine cells a sign's ink covers in `slot` at the cap height `size`, counted from its
/// left edge and its top.
fn ink(faces: &Faces, slot: FaceId, size: f32, sign: char) -> Vec<[usize; 2]> {
    let mut triangles: Vec<Triangle> = Vec::new();
    let table = faces.table();
    let face = table.face(slot as u8);
    let sink = |triangle| triangles.push(triangle);
    tessellate_run(&face, size, &sign.to_string(), 0.01, sink).unwrap();
    let edge = |axis: usize| {
        let points = triangles.iter().flatten();
        points.map(|p| p[axis]).fold(f32::INFINITY, f32::min)
    };
    let (left, top) = (edge(0), edge(1));
    let cells = (0..BOX * FINE).flat_map(|y| (0..BOX * FINE).map(move |x| [x, y]));
    let middle = |cell: usize| (cell as f32 + 0.5) / FINE as f32;
    cells
        .filter(|[x, y]| {
            let at = [left + middle(*x), top + middle(*y)];
            triangles.iter().any(|triangle| inside(triangle, at))
        })
        .collect()
}

fn inside(triangle: &Triangle, [x, y]: [f32; 2]) -> bool {
    let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
    let [a, b, c] = *triangle;
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

/// How much of each pixel `ink` covers when the pixels begin `shift` cells before it.
fn pixels(ink: &[[usize; 2]], shift: [usize; 2]) -> BTreeMap<[usize; 2], f32> {
    let mut pixels = BTreeMap::new();
    for [x, y] in ink {
        let pixel = [(x + shift[0]) / FINE, (y + shift[1]) / FINE];
        *pixels.entry(pixel).or_default() += ((FINE * FINE) as f32).recip();
    }
    pixels
}

/// Pixels of ink by which two signs differ in `places`, where the pixel grid shows it
/// least.
///
/// The signs stand on one line and begin at one edge, as they do in one column of a
/// readout, so the eye compares them in place. Only the places that tell them apart
/// count: over the whole sign the end of a hook or the slope of a bar adds up to more than
/// a corner does, and two signs that read the same would pass.
fn apart(one: &[[usize; 2]], other: &[[usize; 2]], places: &[Place]) -> f32 {
    let size = [0, 1].map(|axis| {
        let cells = one.iter().chain(other).map(|cell| cell[axis] + 1);
        cells.max().unwrap() as f32
    });
    let cut = |ink: &[[usize; 2]], (across, down): &Place| -> Vec<[usize; 2]> {
        let within = |cell: usize, size: f32, of: &Range<f32>| of.contains(&(cell as f32 / size));
        let cells = ink.iter().copied();
        cells
            .filter(|[x, y]| within(*x, size[0], across) && within(*y, size[1], down))
            .collect()
    };
    let differ = |place: &Place, shift: [usize; 2]| {
        let [one, other] = [one, other].map(|ink| pixels(&cut(ink, place), shift));
        let every = one
            .keys()
            .chain(other.keys().filter(|at| !one.contains_key(*at)));
        let ink = |sign: &BTreeMap<_, f32>, at| sign.get(at).copied().unwrap_or(0.0);
        every
            .map(|at| (ink(&one, at) - ink(&other, at)).abs())
            .sum::<f32>()
    };
    let shifts = (0..FINE).step_by(4);
    let shifts = shifts.flat_map(|x| (0..FINE).step_by(4).map(move |y| [x, y]));
    shifts
        .map(|shift| places.iter().map(|place| differ(place, shift)).sum())
        .fold(f32::INFINITY, f32::min)
}

/// The signs of `slot` that read the same at the cap height `size`.
fn close(slot: FaceId, size: f32) -> Vec<(char, char, f32)> {
    let faces = Faces::load().unwrap();
    let ink = |sign: char| ink(&faces, slot, size, sign);
    let pairs = ALIKE.iter().map(|(one, other, places)| {
        let apart = apart(&ink(*one), &ink(*other), places);
        (*one, *other, apart)
    });
    pairs.filter(|(.., apart)| *apart < CLEAR).collect()
}

#[test]
fn no_sign_of_the_flight_face_can_be_taken_for_another() {
    let close = close(FaceId::Flight, Faces::SMALLEST_FLIGHT);
    assert!(close.is_empty(), "read the same: {close:?}");
}

/// Its heavier pen fills more of a small sign, so the plain face does not answer for it.
#[test]
fn no_sign_lettered_with_an_edge_can_be_taken_for_another() {
    let close = close(FaceId::FlightBold, crate::FlightCaps::UNIT);
    assert!(close.is_empty(), "read the same: {close:?}");
}

/// At the size of the box with the wind, the smallest a direction is lettered at.
#[test]
fn the_degree_sign_is_a_ring_and_not_a_dot() {
    let ink = ink(&Faces::load().unwrap(), FaceId::Flight, 10.5, '°');
    let last = ink.iter().map(|[_, y]| *y).max().unwrap();
    let mut across: Vec<usize> = ink
        .iter()
        .filter(|[_, y]| *y == last / 2)
        .map(|[x, _]| *x)
        .collect();
    across.sort_unstable();
    let open = across.windows(2).map(|pair| pair[1] - pair[0] - 1).max();
    assert!(open > Some(FINE), "less than a pixel is open: {open:?}");
}

/// A number keeps its place when a digit of it changes or goes blank.
#[test]
fn every_digit_of_the_flight_face_is_as_wide_as_the_next() {
    let faces = Faces::load().unwrap();
    let width = |digit: char| {
        faces
            .width(FaceId::Flight, 100.0, &digit.to_string())
            .unwrap()
    };
    let widths: Vec<f32> = ('0'..='9').chain([' ']).map(width).collect();
    assert!(
        widths.iter().all(|w| (w - widths[0]).abs() < 0.01),
        "{widths:?}"
    );
}

/// Airports have the names their countries give them. The font has the letters of western Europe,
/// and few of those beyond.
#[test]
fn names_of_places_keep_their_accents() {
    let faces = Faces::load().unwrap();
    for face in [FaceId::Regular, FaceId::Bold, FaceId::Condensed] {
        let names = "Dübendorf, Málaga, Tromsø, Besançon, Þórshöfn, Škofja Loka";
        let letters = names.chars().chain(('À'..='ÿ').filter(|ch| *ch != '÷'));
        let missing: String = letters.filter(|ch| !faces.has(face, *ch)).collect();
        assert_eq!(missing, "", "{face:?}");
    }
}
