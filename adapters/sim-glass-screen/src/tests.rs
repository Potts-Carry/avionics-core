// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A camera that does as it is told stands in for the graphics card.

mod turns;
mod waiting;

use std::time::Duration;

use sim_glass::{Sheet, UnitFrame};

use crate::{Camera, Numbers, RETRY, Screen, ScreenError, Shown, Went};

const SIZE: [u32; 2] = [2, 1];
const START: Duration = Duration::from_secs(100);

#[derive(Debug, PartialEq, thiserror::Error)]
#[error("{0}")]
struct Broken(&'static str);

/// Gives pictures of one colour, a new one each time, or fails.
#[derive(Default)]
struct Stand {
    asked: u8,
    bytes: Option<usize>,
    broken: Option<&'static str>,
    again_after: Option<Duration>,
}

impl Camera for Stand {
    type Error = Broken;

    fn picture(&mut self, _: &UnitFrame, [across, down]: [u32; 2]) -> Result<Vec<u8>, Broken> {
        self.asked = self.asked.wrapping_add(1);
        if let Some(why) = self.broken {
            return Err(Broken(why));
        }
        let bytes = self.bytes.unwrap_or_else(|| (across * down * 4) as usize);
        Ok(vec![self.asked; bytes])
    }

    fn again_after(&self) -> Option<Duration> {
        self.again_after
    }
}

/// Two frames are told apart by their brightness.
fn frame(brightness: f32) -> UnitFrame {
    UnitFrame {
        size: [20, 10],
        brightness,
        sheets: [Sheet::default(), Sheet::default()],
    }
}

/// A screen with all it needs, and a clock.
struct Bench {
    screen: Screen<Broken>,
    camera: Stand,
    numbers: Numbers,
    now: Duration,
}

impl Bench {
    fn new() -> Self {
        Self {
            screen: Screen::new(),
            camera: Stand::default(),
            numbers: Numbers::new(),
            now: START,
        }
    }

    fn show(&mut self, brightness: f32, steps: u64) -> Went {
        self.show_at(brightness, steps, SIZE)
    }

    fn show_at(&mut self, brightness: f32, steps: u64, size: [u32; 2]) -> Went {
        let tools = (&mut self.camera, &mut self.numbers);
        self.screen
            .show(&frame(brightness), steps, size, self.now, tools)
    }

    /// The first byte, the number and the count of steps of the picture.
    fn seen(&self) -> Option<(u8, u64, u64)> {
        match self.screen.shown() {
            Shown::Dark => None,
            Shown::Picture {
                rgba,
                number,
                steps,
                ..
            } => Some((rgba[0], number, steps)),
        }
    }
}

#[test]
fn a_screen_is_dark_until_there_is_a_picture() {
    let mut bench = Bench::new();
    assert_eq!(bench.screen.shown(), Shown::Dark);
    assert_eq!(bench.show(1.0, 7), Went::Drawn);
    let picture = Shown::Picture {
        size: SIZE,
        rgba: &[1; 8],
        number: 1,
        steps: 7,
    };
    assert_eq!(bench.screen.shown(), picture);
}

#[test]
fn a_picture_that_stands_is_not_drawn_again_and_goes_on_with_the_steps() {
    let mut bench = Bench::new();
    bench.show(1.0, 7);
    assert_eq!(bench.show(1.0, 8), Went::Stands);
    assert_eq!((bench.seen(), bench.camera.asked), (Some((1, 1, 8)), 1));
    // A flight that is taken back.
    assert_eq!(bench.show(1.0, 3), Went::Stands);
    assert_eq!(bench.seen(), Some((1, 1, 3)));
}

#[test]
fn another_frame_and_another_size_are_drawn() {
    let mut bench = Bench::new();
    bench.show(1.0, 7);
    assert_eq!(bench.show(0.5, 8), Went::Drawn);
    assert_eq!(bench.seen(), Some((2, 2, 8)));
    assert_eq!(bench.show_at(0.5, 8, [4, 1]), Went::Drawn);
    assert_eq!(bench.seen(), Some((3, 3, 8)));
}

#[test]
fn a_picture_that_waits_for_its_turn_keeps_its_old_count() {
    let mut bench = Bench::new();
    bench.show(1.0, 7);
    assert!(bench.screen.wants(&frame(0.5), 60, SIZE, bench.now));
    assert_eq!(bench.seen(), Some((1, 1, 7)));
    assert!(!bench.screen.wants(&frame(1.0), 61, SIZE, bench.now));
    assert_eq!(bench.seen(), Some((1, 1, 61)));
}

/// A parked aircraft has the same frame all the time, and the tiles of its map come one by one.
#[test]
fn the_same_frame_is_drawn_again_until_its_picture_is_whole() {
    let second = Duration::from_secs(1);
    let mut bench = Bench::new();
    bench.camera.again_after = Some(second);
    bench.show(1.0, 7);
    bench.now = START + second - Duration::from_millis(1);
    assert_eq!(bench.show(1.0, 8), Went::Stands);
    bench.now = START + second;
    assert_eq!(bench.show(1.0, 9), Went::Drawn);
    assert_eq!(bench.seen(), Some((2, 2, 9)));
    // It waits as long again after the second picture, which is the last that is unfinished.
    assert_eq!(bench.show(1.0, 10), Went::Stands);
    bench.camera.again_after = None;
    bench.now = START + second * 2;
    assert_eq!(bench.show(1.0, 11), Went::Drawn);
    bench.now = START + second * 1_000;
    assert_eq!(bench.show(1.0, 12), Went::Stands);
    assert_eq!((bench.seen(), bench.camera.asked), (Some((3, 3, 12)), 3));
}

#[test]
fn an_unfinished_picture_is_shown_and_counts_on_while_it_waits_for_its_turn() {
    let mut bench = Bench::new();
    bench.camera.again_after = Some(Duration::ZERO);
    bench.show(1.0, 7);
    assert!(bench.screen.wants(&frame(1.0), 8, SIZE, bench.now));
    assert_eq!(bench.seen(), Some((1, 1, 8)));
}

#[test]
fn an_unfinished_picture_does_not_stay_when_the_clock_is_set_back() {
    let mut bench = Bench::new();
    bench.camera.again_after = Some(Duration::from_secs(1));
    bench.show(1.0, 7);
    bench.now = Duration::ZERO;
    assert_eq!(bench.show(1.0, 8), Went::Drawn);
}

#[test]
fn an_unfinished_picture_that_cannot_be_drawn_again_is_gone() {
    let mut bench = Bench::new();
    bench.camera.again_after = Some(Duration::ZERO);
    bench.show(1.0, 7);
    bench.camera.broken = Some("lost");
    assert_eq!(bench.show(1.0, 8), Went::Failed { news: true });
    assert_eq!(bench.seen(), None);
    assert_eq!(bench.show(1.0, 9), Went::Waits);
}

#[test]
fn whatever_fails_leaves_no_old_picture() {
    let mut bench = Bench::new();
    bench.show(1.0, 7);
    bench.camera.broken = Some("lost");
    assert_eq!(bench.show(0.5, 8), Went::Failed { news: true });
    assert_eq!(bench.seen(), None);
    let why = bench.screen.failure();
    assert!(matches!(why, Some(ScreenError::Camera(Broken("lost")))));

    // The frame of the old picture is drawn anew too.
    bench.camera.broken = None;
    assert_eq!(bench.show(1.0, 9), Went::Drawn);
    assert_eq!(bench.seen(), Some((3, 2, 9)));
    assert!(bench.screen.failure().is_none());
}

#[test]
fn a_picture_that_does_not_fit_is_none() {
    for (size, bytes) in [
        (SIZE, 7),
        (SIZE, 9),
        (SIZE, 0),
        ([0, 1], 0),
        ([u32::MAX; 2], 0),
    ] {
        let mut bench = Bench::new();
        bench.camera.bytes = Some(bytes);
        assert_eq!(bench.show_at(1.0, 7, size), Went::Failed { news: true });
        assert_eq!(bench.seen(), None, "{size:?} {bytes}");
    }
}

#[test]
fn what_failed_is_tried_again_after_a_second_or_when_it_changes() {
    let mut bench = Bench::new();
    bench.camera.broken = Some("lost");
    bench.show(1.0, 7);
    bench.now = START + RETRY - Duration::from_millis(1);
    assert_eq!(bench.show(1.0, 8), Went::Waits);
    assert_eq!(bench.camera.asked, 1);
    bench.now = START + RETRY;
    assert_eq!(bench.show(1.0, 9), Went::Failed { news: false });
    assert_eq!(bench.show(0.5, 10), Went::Failed { news: false });
    assert_eq!(bench.show_at(0.5, 10, [4, 1]), Went::Failed { news: false });
    assert_eq!(bench.camera.asked, 4);
    // A clock that is set back must not keep the screen dark for long.
    bench.now = Duration::ZERO;
    assert_eq!(bench.show_at(0.5, 10, [4, 1]), Went::Failed { news: false });
}

#[test]
fn a_failure_is_news_once_until_its_cause_changes_or_there_was_a_picture() {
    let mut bench = Bench::new();
    bench.camera.broken = Some("lost");
    assert_eq!(bench.show(0.1, 1), Went::Failed { news: true });
    assert_eq!(bench.show(0.2, 2), Went::Failed { news: false });
    bench.camera.broken = Some("full");
    assert_eq!(bench.show(0.3, 3), Went::Failed { news: true });
    bench.camera.broken = None;
    assert_eq!(bench.show(0.4, 4), Went::Drawn);
    bench.camera.broken = Some("full");
    assert_eq!(bench.show(0.5, 5), Went::Failed { news: true });
}

#[test]
fn a_unit_without_power_is_dark_and_comes_back_with_a_new_picture() {
    let mut bench = Bench::new();
    bench.show(1.0, 7);
    bench.screen.go_dark();
    assert_eq!(bench.seen(), None);
    assert_eq!(bench.show(1.0, 7), Went::Drawn);
    assert_eq!(bench.seen(), Some((2, 2, 7)));
}

#[test]
fn a_new_screen_gives_no_picture_the_number_of_another() {
    let mut bench = Bench::new();
    bench.show(1.0, 7);
    bench.screen = Screen::new();
    bench.show(0.5, 7);
    assert_eq!(bench.seen(), Some((2, 2, 7)));
}
