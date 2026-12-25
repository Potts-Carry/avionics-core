// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A number that is not finite refuses the scene, wherever a drawing takes one.

use super::*;

type Draw = fn(&mut Canvas<'_>, f32);

/// Each of `drawings` makes a scene with an ordinary number, and none with one that is not
/// finite.
fn refused(drawings: &[Draw]) {
    let mut buffers = buffers();
    for (which, draw) in drawings.iter().enumerate() {
        let scene = buffers.scene(|c| draw(c, 5.0));
        assert!(scene.is_ok_and(|scene| scene.len() > 1), "{which}");
        for number in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let scene = buffers.scene(|c| draw(c, number));
            let from = match scene {
                Err(GlassError::NotFinite { from, .. }) => from,
                other => panic!("{which}: {number}: {other:?}"),
            };
            assert_eq!(from.file(), file!(), "{which}: {number}");
        }
    }
}

/// Whoever draws has to find the one among a thousand shapes.
#[test]
fn the_first_number_that_is_not_finite_is_named_with_its_command_and_its_line() {
    let mut asked = 0;
    let scene = buffers().scene(|c| {
        asked = line!() + 1;
        c.edged_line(pt(f32::NAN, 0.0), pt(9.0, 9.0), 1.0, Theme::RED);
        c.fill(Rect::new(f32::NAN, 0.0, 9.0, 9.0), Theme::RED);
    });
    let refused = scene.unwrap_err();
    let (file, said) = (file!(), refused.to_string());
    let expected = format!("`line` was given a number that is not finite, at {file}:{asked}:");
    assert!(said.starts_with(&expected), "{said}");
}

#[test]
fn a_field_at_no_place_refuses_the_scene() {
    refused(&[
        |c, n| c.fill(Rect::new(n, 0.0, 9.0, 9.0), Theme::RED),
        |c, n| c.fill(Rect::new(0.0, n, 9.0, 9.0), Theme::RED),
        |c, n| c.fill(Rect::new(0.0, 0.0, n, 9.0), Theme::RED),
        |c, n| c.fill(Rect::new(0.0, 0.0, 9.0, n), Theme::RED),
        |c, n| c.frame(Rect::new(n, 0.0, 9.0, 9.0), 1.0, Theme::RED),
        |c, n| c.frame(Rect::new(0.0, 0.0, 9.0, 9.0), n, Theme::RED),
        |c, n| c.shade(Rect::new(0.0, 0.0, 9.0, n), Theme::RED, Theme::BLACK),
        |c, n| c.gloss(Rect::new(0.0, 0.0, 9.0, n), Theme::RED, Theme::BLACK),
    ]);
}

#[test]
fn a_text_at_no_place_refuses_the_scene() {
    const STYLE: Text = Text::new(FaceId::Bold, 12.0, Theme::WHITE);
    refused(&[
        |c, n| c.text(pt(n, 0.0), STYLE, "KT"),
        |c, n| c.text(pt(0.0, n), STYLE.left(), "KT"),
        |c, n| c.text(pt(0.0, 0.0), STYLE.sized(n), "KT"),
        |c, n| c.text(pt(0.0, 0.0), STYLE.in_cells(n), "KT"),
        |c, n| c.text(pt(n, 0.0), STYLE.in_cells(9.0), "KT"),
        |c, n| c.rimmed_text(pt(n, 0.0), STYLE, (1.5, Theme::BLACK), "KT"),
        |c, n| c.edged_text(pt(n, 0.0), STYLE, Theme::BLACK, "KT"),
    ]);
}

#[test]
fn a_line_at_no_place_refuses_the_scene() {
    refused(&[
        |c, n| c.line(pt(n, 0.0), pt(9.0, 9.0), 1.0, Theme::RED),
        |c, n| c.line(pt(0.0, 0.0), pt(9.0, n), 1.0, Theme::RED),
        |c, n| c.line(pt(0.0, 0.0), pt(9.0, 9.0), n, Theme::RED),
        |c, n| c.edged_line(pt(0.0, n), pt(9.0, 9.0), 1.0, Theme::RED),
    ]);
}
