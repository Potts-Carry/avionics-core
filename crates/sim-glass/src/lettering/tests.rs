// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use indicate_instrument_scene::{Cmd, SceneCmds};

use super::*;
use crate::{CanvasBuffers, Faces, Theme, pt};

/// What `draw` makes of a canvas, and the words it letters.
fn canvas<T>(draw: impl FnOnce(&mut Canvas<'_>) -> T) -> (T, Vec<String>) {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let mut made = None;
    let scene = buffers.scene(|c| made = Some(draw(c))).unwrap();
    let words = SceneCmds::new(&scene).unwrap();
    let words = words.filter_map(|command| match command.unwrap() {
        Cmd::Text { text, .. } => Some(text.to_owned()),
        _ => None,
    });
    (made.unwrap(), words.collect())
}

const NAME: &str = "Santa Barbara Municipal";

fn row() -> Text {
    Text::new(FaceId::Bold, PageCaps::ROW, Theme::WHITE)
}

#[test]
fn a_word_with_room_keeps_its_letters() {
    let (fitting, _) = canvas(|c| c.fitting(row(), 1_000.0, NAME));
    assert_eq!(fitting, row());
}

/// In every width a word fits as wide as one of the heights allows, never between two.
#[test]
fn a_word_too_long_takes_the_widest_letters_that_fit() {
    canvas(|c| {
        let whole = c.width(row(), NAME) as u16;
        let faces = [FaceId::Bold, FaceId::Condensed];
        let choices: Vec<Text> = faces
            .into_iter()
            .flat_map(|face| {
                let caps = face.caps().iter().copied();
                let caps = caps.filter(|cap| (PageCaps::SMALL..=PageCaps::ROW).contains(cap));
                caps.map(move |cap| Text::new(face, cap, Theme::WHITE))
            })
            .collect();
        let narrowest = choices.iter().map(|style| c.width(*style, NAME));
        let narrowest = narrowest.fold(f32::INFINITY, f32::min);
        for room in 0..whole + 4 {
            let room = f32::from(room);
            let fitting = c.fitting(row(), room, NAME);
            let wide = c.width(fitting, NAME);
            if room < narrowest {
                assert_eq!(wide, narrowest);
                continue;
            }
            let mut better = choices.iter().map(|style| c.width(*style, NAME));
            assert!(wide <= room && !better.any(|other| other > wide && other <= room));
            assert!(fitting.face.caps().contains(&fitting.size));
        }
    });
}

#[test]
fn a_name_too_long_for_the_narrowest_letters_loses_its_end() {
    let at = pt(0.0, 0.0);
    let (_, words) = canvas(|c| c.text_fitted(at, row(), 90.0, NAME));
    let [shown] = words.as_slice() else {
        panic!("{words:?}");
    };
    assert!(NAME.starts_with(shown.as_str()) && shown.len() < NAME.len() && shown.len() > 5);
    let (wide, _) = canvas(|c| {
        let fitting = c.fitting(row(), 90.0, NAME);
        let next = NAME.get(..=shown.len()).unwrap();
        [shown.as_str(), next].map(|text| c.width(fitting, text))
    });
    assert!(wide[0] <= 90.0 && wide[1] > 90.0, "{wide:?}");
}

/// Whatever the room, the cut is where taking away one letter after another would end.
#[test]
fn a_name_is_cut_behind_the_last_letter_with_room() {
    let name = "Saint Mary  of the Lakes, Île-aux-Grues";
    canvas(|c| {
        let style = row();
        let whole = c.width(style, name) as i16;
        for room in -2..whole + 4 {
            let room = f32::from(room);
            let mut left = Some(name);
            while let Some(shown) = left.filter(|shown| c.width(style, shown) > room) {
                let last = shown.char_indices().next_back();
                left = last.and_then(|(last, _)| Some(shown.get(..last)?.trim_end()));
            }
            let cut = beginning(name, |shown| c.width(style, shown) <= room);
            assert_eq!(cut, left, "{room}");
        }
    });
}

/// Each question measures a whole text. Once for each letter that is taken away, that would hold
/// a display for hours.
#[test]
fn a_text_without_an_end_is_measured_a_few_times() {
    let endless = "X".repeat(400_000);
    for room in [0, 1, 12, 399_999] {
        let mut asked = 0;
        let cut = beginning(&endless, |shown| {
            asked += 1;
            shown.len() <= room
        });
        assert_eq!(cut.map(str::len), Some(room));
        assert!(asked <= 21, "asked {asked} times for {room}");
    }
}

/// The cut is found by halving, which needs that.
#[test]
fn no_letter_makes_a_text_of_any_face_narrower() {
    let faces = Faces::load().unwrap();
    for face in [
        FaceId::Bold,
        FaceId::Regular,
        FaceId::Condensed,
        FaceId::Flight,
        FaceId::FlightBold,
        FaceId::FlightEdge,
    ] {
        let known = ('\u{20}'..='\u{ffff}').filter(|ch| faces.has(face, *ch));
        let known: Vec<char> = known.collect();
        assert!(known.len() > 40, "{face:?}: {}", known.len());
        for left in &known {
            let mut text = left.to_string();
            let alone = faces.width(face, 100.0, &text).unwrap();
            assert!(alone >= 0.0, "{face:?} {left:?}");
            for right in &known {
                text.push(*right);
                let both = faces.width(face, 100.0, &text).unwrap();
                assert!(both >= alone, "{face:?} {text:?}: {both} and {alone}");
                text.pop();
            }
        }
    }
}

/// Letters lower than any name of the table can still be narrowed before a name is cut.
#[test]
fn a_name_in_small_letters_is_narrowed_before_it_is_cut() {
    let small = row().sized(PageCaps::SMALL - 0.2);
    let ((whole, narrow), _) = canvas(|c| {
        let condensed = Text {
            face: FaceId::Condensed,
            ..small
        };
        (
            c.width(small, "Turbulence"),
            c.width(condensed, "Turbulence"),
        )
    });
    let room = f32::midpoint(whole, narrow);
    let (_, words) = canvas(|c| c.text_fitted(pt(0.0, 0.0), small, room, "Turbulence"));
    assert_eq!(words, ["Turbulence"]);
}

/// An instrument's figure is never narrowed nor cut below the size of a name.
#[test]
fn a_flight_figure_keeps_its_face() {
    let style = Text::new(FaceId::Flight, FlightCaps::TAPE, Theme::WHITE);
    let (fitting, _) = canvas(|c| c.fitting(style, 10.0, "12345"));
    assert_eq!(
        (fitting.face, fitting.size),
        (FaceId::Flight, FlightCaps::LABEL)
    );
}
