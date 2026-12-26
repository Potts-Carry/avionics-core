// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! No press is lost, and no hold stays longer than the hand. The time is given, so no clock is waited
//! for.

use super::*;

const ANY: YokeSide = YokeSide::Unknown;
const FREE: YokeState = YokeState {
    disconnect: Some(false),
    trim_up: Some(false),
    trim_down: Some(false),
    go_around: Some(false),
};
const HELD: YokeState = YokeState {
    disconnect: Some(true),
    ..FREE
};

/// Yokes, and the time it is.
struct Told {
    yokes: Yokes,
    now: Instant,
}

impl Told {
    /// The link of the yoke has just begun.
    fn new() -> Self {
        let now = Instant::now();
        let mut told = Self {
            yokes: Yokes::default(),
            now,
        };
        told.listens(Place::YOKE, true);
        told
    }

    fn listens(&mut self, place: Place, ends: bool) {
        for input in YokeInput::ALL {
            assert_eq!(self.says(place, input, YokeChange::Listens { ends }), []);
        }
    }

    fn after(&mut self, ms: u64) -> &mut Self {
        self.now += Duration::from_millis(ms);
        self
    }

    /// What comes of `change`: each press or end, with the state after it.
    fn says(
        &mut self,
        place: Place,
        input: YokeInput,
        change: YokeChange,
    ) -> Vec<(YokeInput, bool, YokeState)> {
        let yoke = Yoke {
            side: ANY,
            input,
            change,
        };
        short(self.yokes.take(place, yoke, self.now))
    }

    fn disconnect(&mut self, change: YokeChange) -> Vec<(YokeInput, bool, YokeState)> {
        self.says(Place::YOKE, YokeInput::Disconnect, change)
    }

    fn state(&self) -> YokeState {
        self.yokes.state(ANY)
    }
}

fn short(heard: Vec<YokeHeard>) -> Vec<(YokeInput, bool, YokeState)> {
    let heard = heard.into_iter();
    heard
        .map(|heard| {
            assert_eq!(heard.side, ANY);
            (heard.input, heard.pressed, heard.state)
        })
        .collect()
}

const fn pressed() -> [(YokeInput, bool, YokeState); 1] {
    [(YokeInput::Disconnect, true, HELD)]
}

const fn let_go() -> [(YokeInput, bool, YokeState); 1] {
    [(YokeInput::Disconnect, false, FREE)]
}

#[test]
fn without_a_cockpit_there_is_no_data_and_with_one_nothing_is_held() {
    assert_eq!(Yokes::default().state(ANY), YokeState::default());
    let told = Told::new();
    assert_eq!(told.state(), FREE);
    assert_eq!(told.yokes.state(YokeSide::Left), YokeState::default());
}

#[test]
fn a_press_and_its_end_are_told_once_each_however_short_it_is() {
    let mut told = Told::new();
    assert_eq!(told.disconnect(YokeChange::Pressed), pressed());
    assert_eq!(told.disconnect(YokeChange::Pressed), []);
    assert_eq!(told.disconnect(YokeChange::Released), let_go());
    assert_eq!(told.disconnect(YokeChange::Released), []);
}

#[test]
fn each_input_has_its_own_place_in_the_state() {
    let mut told = Told::new();
    let mut held = FREE;
    for input in YokeInput::ALL {
        *held.input(input) = Some(true);
        let heard = told.says(Place::YOKE, input, YokeChange::Pressed);
        assert_eq!(heard, [(input, true, held)]);
    }
    let all = Some(true);
    assert_eq!([held.disconnect, held.trim_up], [all; 2]);
    assert_eq!([held.trim_down, held.go_around], [all; 2]);
}

#[test]
fn a_hold_lasts_as_long_as_the_simulator_says_so() {
    let mut told = Told::new();
    told.disconnect(YokeChange::Pressed);
    for _ in 0..40 {
        assert_eq!(told.after(250).disconnect(YokeChange::StillHeld), []);
        assert_eq!(told.state(), HELD);
    }
    let at = told.now + LAPSE;
    assert_eq!(told.yokes.lapse(at), []);
    let later = at + Duration::from_millis(1);
    assert_eq!(short(told.yokes.lapse(later)), let_go());
    assert_eq!(told.yokes.lapse(later), []);
}

#[test]
fn a_hold_that_is_over_comes_back_only_with_one_new_press() {
    let mut told = Told::new();
    told.disconnect(YokeChange::Pressed);
    assert_eq!(
        told.after(1_001).disconnect(YokeChange::StillHeld),
        let_go()
    );
    assert_eq!(told.disconnect(YokeChange::StillHeld), []);
    assert_eq!(told.state(), FREE);
    assert_eq!(told.disconnect(YokeChange::Released), []);
    assert_eq!(told.disconnect(YokeChange::Pressed), pressed());
    // When the end of the first was never told, both are told now.
    let both = [let_go(), pressed()].concat();
    assert_eq!(told.after(1_001).disconnect(YokeChange::Pressed), both);
}

#[test]
fn the_deck_can_end_every_hold() {
    let mut told = Told::new();
    told.disconnect(YokeChange::Pressed);
    assert_eq!(short(told.yokes.let_go()), let_go());
    assert_eq!(told.disconnect(YokeChange::StillHeld), []);
    assert_eq!(told.yokes.let_go(), []);
    assert_eq!(told.state(), FREE);
}

#[test]
fn an_input_is_held_while_anybody_holds_it() {
    let mut told = Told::new();
    told.listens(Place::LEFT, true);
    let left = |told: &mut Told, change| told.says(Place::LEFT, YokeInput::Disconnect, change);
    assert_eq!(told.disconnect(YokeChange::Pressed), pressed());
    assert_eq!(left(&mut told, YokeChange::Pressed), []);
    assert_eq!(told.disconnect(YokeChange::Released), []);
    assert_eq!(told.state(), HELD);
    assert_eq!(left(&mut told, YokeChange::Released), let_go());
    // One link ends while the other still holds, and then that one as well.
    told.disconnect(YokeChange::Pressed);
    left(&mut told, YokeChange::Pressed);
    assert_eq!(told.yokes.leave(Place::LEFT), []);
    assert_eq!(told.state(), HELD);
    let gone = (YokeInput::Disconnect, false, YokeState::default());
    assert_eq!(short(told.yokes.leave(Place::YOKE)), [gone]);
    assert_eq!(told.state(), YokeState::default());
}

#[test]
fn a_press_whose_end_nobody_tells_is_told_as_both_and_leaves_no_data() {
    let mut told = Told::new();
    told.listens(Place::YOKE, false);
    assert_eq!(told.state(), YokeState::default());
    let after = |held| YokeState {
        disconnect: Some(held),
        ..YokeState::default()
    };
    let both = [true, false].map(|held| (YokeInput::Disconnect, held, after(held)));
    for _ in 0..2 {
        assert_eq!(told.disconnect(YokeChange::Pressed), both);
        assert_eq!(told.state(), YokeState::default());
        assert_eq!(told.disconnect(YokeChange::StillHeld), []);
        assert_eq!(told.disconnect(YokeChange::Released), []);
    }
}

#[test]
fn a_press_without_its_end_changes_nothing_while_another_holds_the_input() {
    let mut told = Told::new();
    told.listens(Place::LEFT, false);
    told.disconnect(YokeChange::Pressed);
    let left = told.says(Place::LEFT, YokeInput::Disconnect, YokeChange::Pressed);
    assert_eq!(left, []);
    assert_eq!(told.state(), HELD);
}
