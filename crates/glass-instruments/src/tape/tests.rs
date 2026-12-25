// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use avionics_scales::rolling::Counter;
use sim_glass::{FaceId, Theme};

use super::*;
use crate::seen::{seen, texts};

const TAPE: Rect = Rect::new(100.0, 50.0, 60.0, 300.0);

#[test]
fn only_the_outer_corners_that_are_named_are_round() {
    for (outer, inner_x, outer_x) in [(Outer::Left, 160.0, 100.0), (Outer::Right, 100.0, 160.0)] {
        for round in [[true, true], [true, false], [false, true], [false, false]] {
            let corners = plate(TAPE, outer, 18.0, round);
            let has = |x: f32, y: f32| {
                let near = |at: &Point| (at.x - x).hypot(at.y - y) < 0.01;
                corners.iter().any(near)
            };
            assert!(has(inner_x, 50.0) && has(inner_x, 350.0));
            let sharp = [has(outer_x, 50.0), has(outer_x, 350.0)];
            assert_eq!(sharp, round.map(|one| !one));
            // A round one leaves the edge at its radius.
            assert_eq!([has(outer_x, 68.0), has(outer_x, 332.0)], round);
            let inside =
                |at: &Point| (99.99..=160.01).contains(&at.x) && (49.99..=350.01).contains(&at.y);
            assert!(corners.iter().all(inside));
        }
    }
}

fn window(part: Rect) -> Window {
    Window {
        part,
        rest: pt(25.0, 90.0),
        pitch: 40.0,
        style: Text::new(FaceId::Flight, 27.0, Theme::WHITE),
    }
}

/// The figures of a lowest wheel and their heights, from the top.
fn rolled([value, step]: [f64; 2], figures: u8, written: fn(u8) -> String) -> Vec<(String, f32)> {
    let counter = Counter::<3>::of(value, step, figures).unwrap();
    let wheel = counter
        .lowest
        .map(|(figure, above)| (written(figure), above));
    let window = window(Rect::new(0.0, 40.0, 50.0, 100.0));
    let all = seen(|canvas| window.roll(canvas, wheel));
    let mut out: Vec<_> = texts(&all, Theme::WHITE)
        .into_iter()
        .map(|(text, [_, y])| (text, y))
        .collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

/// The first three are 70 knots, 1,110 feet and 1,620 meters in 02177-03b#fig-2-5 and #fig-2-8.
#[test]
fn the_figures_of_a_wheel_stand_one_above_the_other_with_the_greater_on_top() {
    let text = |all: [(&str, f32); 4]| all.map(|(text, y)| (text.to_owned(), y));
    let one = |figure: u8| figure.to_string();
    let ten = |figure: u8| format!("{:02}", u32::from(figure) * 10);
    let twenty = |figure: u8| format!("{:02}", u32::from(figure) * 20);
    assert_eq!(
        rolled([70.0, 1.0], 10, one),
        text([("2", 10.0), ("1", 50.0), ("0", 90.0), ("9", 130.0)])
    );
    assert_eq!(
        rolled([1_110.0, 20.0], 5, twenty),
        text([("40", 30.0), ("20", 70.0), ("00", 110.0), ("80", 150.0)])
    );
    assert_eq!(
        rolled([1_620.0, 10.0], 10, ten),
        text([("40", 10.0), ("30", 50.0), ("20", 90.0), ("10", 130.0)])
    );
    assert_eq!(
        rolled([247.5, 1.0], 10, one),
        text([("9", 30.0), ("8", 70.0), ("7", 110.0), ("6", 150.0)])
    );
}

#[test]
fn a_figure_that_is_a_whole_step_out_of_the_window_is_not_drawn() {
    let figures = [("a", 1.3), ("b", 1.2), ("c", 0.0), ("d", -1.2), ("e", -1.3)];
    let figures = figures.map(|(text, above)| (text.to_owned(), above));
    let window = window(Rect::new(0.0, 80.0, 50.0, 20.0));
    let all = seen(|canvas| window.roll(canvas, figures));
    let drawn = texts(&all, Theme::WHITE).into_iter().map(|(text, _)| text);
    assert_eq!(drawn.collect::<Vec<_>>(), ["b", "c", "d"]);
}

#[test]
fn a_figure_without_a_place_is_not_drawn() {
    let places = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let figures = places.map(|above| ("8".to_owned(), above));
    let window = window(Rect::new(0.0, 80.0, 50.0, 20.0));
    let all = seen(|canvas| window.roll(canvas, figures));
    assert!(texts(&all, Theme::WHITE).is_empty());
}
