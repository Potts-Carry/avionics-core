// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use sim_glass::{FaceId, Theme};

use super::*;
use crate::seen::{At, Scale, Seen, arcs, areas, lines, scales, seen, texts};

const CENTRE: Point = pt(500.0, 400.0);
const GROUND: Rgba8 = Rgba8::rgb(27, 27, 27);
const LONG: Tick = Tick {
    from: 194.0,
    to: 215.0,
    width: 2.4,
    colour: Theme::WHITE,
};
const SHORT: Tick = Tick {
    from: 204.0,
    width: 2.9,
    ..LONG
};
const CARD: Card<Scale> = Card {
    scale: Scale::Card,
    centre: CENTRE,
    major: LONG,
    minor: SHORT,
    letters: Letters {
        radius: 178.0,
        style: Text::new(FaceId::FlightBold, 22.0, Theme::WHITE),
        cardinal: Text::new(FaceId::FlightBold, 24.0, Theme::CYAN),
        edge: Theme::BLACK,
    },
};

/// The scales of card and turn are the same in 02177-03b and in 02537-03a: #s2-1-horizontal-situation-
/// indicator-hsi and #s2-1-turn-rate-indicator of each.
fn both() -> Scales<Scale> {
    scales("card label 30 - -\ncard major 10 - -\ncard minor 5 - -\nturn major 9 -18 18")
}

/// Degrees from the top to the right, from 0 to 360, and the distance from the middle.
fn place([x, y]: At) -> (f32, f32) {
    let (right, up) = (x - CENTRE.x, CENTRE.y - y);
    let angle = right.atan2(up).to_degrees().rem_euclid(360.0);
    (angle, right.hypot(up))
}

fn same(angle: f32, other: f32) -> bool {
    let apart = (angle - other).rem_euclid(360.0);
    apart.min(360.0 - apart) < 0.05
}

/// Whether the ticks that look like `tick` stand at these angles and at no other.
fn stand(seen: &[Seen], tick: Tick, wanted: &[f32]) -> bool {
    let ends = lines(seen, tick.colour, tick.width).into_iter();
    let angles: Vec<f32> = ends
        .map(|ends| ends.map(place))
        .filter(|[a, b]| (a.1 - tick.from).abs() < 0.1 && (b.1 - tick.to).abs() < 0.1)
        .map(|[a, _]| a.0)
        .collect();
    let has = |one: &f32| angles.iter().any(|angle| same(*angle, *one));
    angles.len() == wanted.len() && wanted.iter().all(has)
}

#[test]
fn the_ticks_of_the_card_turn_with_the_heading() {
    for heading in [0.0, 78.0, 290.4] {
        let seen = seen(|canvas| CARD.draw_ticks(canvas, &both(), heading).unwrap());
        let round = |first: f32| -> Vec<f32> {
            let tens = (0..36_u8).map(|ten| f32::from(ten) * 10.0);
            tens.map(|angle| angle + first - heading).collect()
        };
        assert!(stand(&seen, LONG, &round(0.0)), "{heading}");
        assert!(stand(&seen, SHORT, &round(5.0)), "{heading}");
    }
}

#[test]
fn the_letters_of_the_card_turn_with_the_heading() {
    let names = [
        "N", "3", "6", "E", "12", "15", "S", "21", "24", "W", "30", "33",
    ];
    for heading in [0.0, 78.0, 290.4] {
        let seen = seen(|canvas| CARD.draw_letters(canvas, &both(), heading).unwrap());
        let cardinal = texts(&seen, Theme::CYAN);
        assert!(
            cardinal
                .iter()
                .map(|(name, _)| name.as_str())
                .eq(["N", "E", "S", "W"])
        );
        let shown = [cardinal, texts(&seen, Theme::WHITE)].concat();
        assert_eq!(shown.len(), names.len());
        for (name, value) in names
            .iter()
            .zip((0..12_u8).map(|one| f32::from(one) * 30.0))
        {
            let (_, [x, y]) = shown.iter().find(|(text, _)| text == name).unwrap();
            let middle = polar(CENTRE, 178.0, (value - heading).to_radians());
            // The place of letters is their left end, up to a letter's width from their middle.
            let apart = (x - middle.x).hypot(y - middle.y);
            assert!(apart < 20.0, "{heading} {name}: {apart}");
        }
    }
}

#[test]
fn a_heading_is_read_out_from_1_to_360() {
    for (heading, wanted) in [
        (0.0, 360),
        (0.4, 360),
        (359.6, 360),
        (360.0, 360),
        (1.0, 1),
        (77.6, 78),
        (-1.0, 359),
    ] {
        assert_eq!(whole_degrees(heading), Some(wanted), "{heading}");
    }
}

const NO_NUMBERS: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

#[test]
fn what_is_no_number_is_not_read_out_as_a_heading() {
    for heading in NO_NUMBERS {
        assert_eq!(whole_degrees(heading), None, "{heading}");
        assert_eq!(letters_of(heading), None, "{heading}");
    }
    assert_eq!([letters_of(-1.0), letters_of(360.0)], [None, None]);
    assert_eq!(letters_of(0.0).as_deref(), Some("N"));
}

#[test]
fn a_card_without_a_heading_is_not_drawn() {
    for heading in NO_NUMBERS {
        let drawn = seen(|canvas| {
            CARD.draw_ticks(canvas, &both(), heading).unwrap();
            CARD.draw_letters(canvas, &both(), heading).unwrap();
        });
        assert!(drawn.is_empty(), "{heading}: {drawn:?}");
    }
}

#[test]
fn above_the_card_are_marks_for_half_the_standard_rate_and_for_all_of_it() {
    let half = Tick {
        from: 219.0,
        to: 236.0,
        width: 3.4,
        colour: Theme::WHITE,
    };
    let standard = Tick { to: 243.0, ..half };
    let scale = TurnScale {
        scale: Scale::Turn,
        centre: CENTRE,
        ring: [215.0, 246.0],
        end: 25.0,
        ground: GROUND,
        half,
        standard,
        half_to: 9.0,
    };
    let seen = seen(|canvas| scale.draw(canvas, &both()).unwrap());
    // Three degrees a second for six seconds.
    assert!(stand(&seen, standard, &[-18.0, 18.0]));
    assert!(stand(&seen, half, &[-9.0, 9.0]));
    // An arc has round ends, and those of the ground are straight: 02537-03a#fig-2-30.
    assert!(arcs(&seen, GROUND).is_empty());
    let grounds = areas(&seen, GROUND);
    let [ground] = &grounds[..] else {
        panic!("{seen:?}")
    };
    let corners: Vec<(f32, f32)> = ground.iter().copied().map(place).collect();
    for radius in [215.0, 246.0] {
        let on = corners.iter().filter(|(_, out)| (out - radius).abs() < 0.1);
        // To the right above zero.
        let angles: Vec<f32> = on
            .map(|(angle, _)| (angle + 180.0) % 360.0 - 180.0)
            .collect();
        let first = angles.iter().copied().fold(f32::MAX, f32::min);
        let last = angles.iter().copied().fold(f32::MIN, f32::max);
        assert!((first + 25.0).abs() < 0.05 && (last - 25.0).abs() < 0.05);
        assert_eq!(2 * angles.len(), corners.len());
    }
}

const TREND: Trend = Trend {
    centre: CENTRE,
    radius: 222.0,
    width: 7.5,
    colour: Theme::MAGENTA,
    seconds: 6.0,
    fastest: 4.0,
    head: Arrowhead {
        ahead: 5.5,
        half: 10.0,
    },
};

/// The start and the end of the arc in degrees from the top, and where the tip of its head stands.
fn trend(rate: f32) -> (Option<[f32; 2]>, Option<f32>) {
    let seen = seen(|canvas| TREND.draw(canvas, rate));
    // A drawn arc would have round ends and seem to go on by half its width.
    assert!(arcs(&seen, Theme::MAGENTA).is_empty());
    let mut drawn = areas(&seen, Theme::MAGENTA).into_iter();
    let ends = drawn.next().map(|corners| {
        let corners: Vec<(f32, f32)> = corners.into_iter().map(place).collect();
        for (_, radius) in &corners {
            assert!(
                [218.25, 225.75]
                    .iter()
                    .any(|edge| (radius - edge).abs() < 0.1)
            );
        }
        let angles = corners
            .iter()
            .map(|(angle, _)| (angle + 180.0) % 360.0 - 180.0);
        [
            angles.clone().fold(f32::MAX, f32::min),
            angles.fold(f32::MIN, f32::max),
        ]
    });
    let tip = drawn.next().map(|corners| place(corners[0]).0);
    assert!(drawn.next().is_none());
    (ends, tip)
}

/// Six seconds ahead, and a head above four degrees a second: #s2-1-turn-rate-indicator of 02177-03b and
/// of 02537-03a.
#[test]
fn the_arc_goes_to_the_heading_in_six_seconds_and_stays_above_four_degrees_a_second() {
    for (rate, wanted) in [
        (1.5, [0.0, 9.0]),
        (-3.0, [-18.0, 0.0]),
        (4.0, [0.0, 24.0]),
        (4.1, [0.0, 24.0]),
        (-9.0, [-24.0, 0.0]),
    ] {
        let (ends, tip) = trend(rate);
        let ends = ends.unwrap();
        for (end, wanted) in ends.iter().zip(wanted) {
            assert!((end - wanted).abs() < 0.05, "{rate}: {ends:?}");
        }
        assert_eq!(tip.is_some(), rate.abs() > 4.0, "{rate}");
        assert!(tip.is_none_or(|tip| same(tip, 29.5_f32.copysign(rate))));
    }
    assert_eq!(trend(0.0), (None, None));
}

#[test]
fn the_head_stands_with_its_foot_across_the_end_of_the_arc() {
    for rate in [9.0_f32, -9.0] {
        let heads = areas(&seen(|canvas| TREND.draw(canvas, rate)), Theme::MAGENTA);
        // The arc comes first.
        let mut corners: Vec<(f32, f32)> = heads[1].iter().copied().map(place).collect();
        corners.sort_by(|a, b| a.1.total_cmp(&b.1));
        let [inner, tip, outer] = corners[..] else {
            panic!("{corners:?}")
        };
        for (corner, angle, radius) in [
            (inner, 24.0, 212.0),
            (tip, 29.5, 222.0),
            (outer, 24.0, 232.0),
        ] {
            assert!(same(corner.0, angle * rate.signum()) && (corner.1 - radius).abs() < 0.1);
        }
    }
}

#[test]
fn a_rate_that_is_no_number_has_no_arc() {
    for rate in NO_NUMBERS {
        assert_eq!(trend(rate), (None, None), "{rate}");
    }
}

#[test]
fn a_limit_below_zero_does_not_stop_the_program() {
    let odd = Trend {
        fastest: -1.0,
        ..TREND
    };
    assert_eq!(
        areas(&seen(|canvas| odd.draw(canvas, 2.0)), Theme::MAGENTA).len(),
        2
    );
}
