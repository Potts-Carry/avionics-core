// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The credit is legible, in its corner, and never left out in silence.

use sim_glass::{Faces, MapContent, MapDetail, MapProjection, TopDownView};

use super::*;

fn letterer() -> Letterer {
    Letterer::new(CanvasBuffers::new(Faces::load().expect("the faces read")))
}

fn map(rect: Rect) -> MapView {
    MapView {
        id: "map".to_owned(),
        rect,
        content: MapContent::TopDown(TopDownView {
            projection: MapProjection {
                lat_deg: 39.68,
                lon_deg: -75.61,
                zoom: 9.0,
                up_true_deg: 0.0,
                rect,
            },
            detail: MapDetail::default(),
        }),
    }
}

fn placed(rect: Rect, seen: Rect, corner: Corner) -> Option<Plate> {
    let place = CreditPlace {
        id: "map",
        seen,
        corner,
    };
    letterer().place(&map(rect), &[place])
}

#[test]
fn every_text_face_letters_every_credit() {
    let faces = Faces::load().expect("the faces read");
    let text_faces = [FaceId::Bold, FaceId::Regular, FaceId::Condensed];
    for credit in CREDITS {
        for text in [credit.what, credit.whom, credit.address] {
            assert!(!text.is_empty());
            for face in text_faces {
                let lacks: String = text.chars().filter(|ch| !faces.has(face, *ch)).collect();
                assert_eq!(lacks, "", "{face:?} lacks letters of {text:?}");
            }
        }
    }
    // Why the sign is drawn and not lettered. Once a face has it, it can be.
    assert!(text_faces.iter().all(|face| !faces.has(*face, '\u{a9}')));
}

#[test]
fn a_wide_map_has_it_on_one_line_and_a_small_one_on_two() {
    let wide = Rect::new(152.0, 56.0, 871.0, 682.0);
    let plate = placed(wide, wide, Corner::LowerLeft).expect("there is room");
    assert!(plate.on_one_line);
    let small = Rect::new(0.0, 483.0, 240.0, 228.0);
    let plate = placed(small, small, Corner::LowerLeft).expect("there is room");
    assert!(!plate.on_one_line, "{plate:?}");
}

#[test]
fn it_keeps_to_the_part_that_is_seen() {
    let rect = Rect::new(152.0, 56.0, 871.0, 682.0);
    let seen = Rect::new(160.0, 60.0, 580.0, 500.0);
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    for (corner, right, low) in [
        (Corner::UpperLeft, false, false),
        (Corner::UpperRight, true, false),
        (Corner::LowerLeft, false, true),
        (Corner::LowerRight, true, true),
    ] {
        let Plate { rect, .. } = placed(rect, seen, corner).expect("there is room");
        assert_eq!(near(rect.x, seen.x), !right, "{corner:?}");
        assert_eq!(near(rect.right(), seen.right()), right, "{corner:?}");
        assert_eq!(near(rect.y, seen.y), !low, "{corner:?}");
        assert_eq!(near(rect.bottom(), seen.bottom()), low, "{corner:?}");
    }
}

#[test]
fn there_is_no_place_without_room_or_beside_the_map() {
    let rect = Rect::new(0.0, 0.0, 400.0, 300.0);
    let narrow = Rect::new(0.0, 0.0, 100.0, 300.0);
    assert_eq!(placed(rect, narrow, Corner::LowerLeft), None);
    let low = Rect::new(0.0, 0.0, 400.0, 12.0);
    assert_eq!(placed(rect, low, Corner::LowerLeft), None);
    let beside = Rect::new(500.0, 0.0, 400.0, 300.0);
    assert_eq!(placed(rect, beside, Corner::LowerLeft), None);
    let nobody = letterer().place(&map(rect), &[]);
    assert_eq!(nobody, None, "the deck has named no place");
}
