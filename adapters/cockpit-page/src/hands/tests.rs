// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use cockpit_link::Key;

use super::*;

const LEFT: Place = Place::LEFT;
const SIZE: [u16; 2] = [100, 50];

fn hand(movement: Movement) -> Hand {
    Hand {
        place: LEFT,
        control: Control::Key(Key::Menu),
        movement,
    }
}

/// What was heard since the last call, of the left display.
fn heard(hands: &mut Hands) -> Vec<FromCockpit> {
    let said = hands.take().into_iter().map(|heard| match heard {
        Heard::Said(LEFT, said) => said,
        other => panic!("{other:?}"),
    });
    said.collect()
}

fn touch(hands: &mut Hands, seat: u8, finger: u8, phase: Phase, at: [f32; 2]) {
    hands.touch(seat, (LEFT, SIZE), (finger, phase, at));
}

#[test]
fn a_press_and_its_end_are_told_once() {
    let mut hands = Hands::default();
    for movement in [Movement::Press, Movement::Press, Movement::Held] {
        hands.hand(0, LEFT, hand(movement));
    }
    hands.hand(0, LEFT, hand(Movement::Release));
    hands.hand(0, LEFT, hand(Movement::Release));
    let told = [Movement::Press, Movement::Held, Movement::Release];
    assert_eq!(
        heard(&mut hands),
        told.map(|movement| FromCockpit::Hand(hand(movement)))
    );
}

#[test]
fn a_key_that_two_pages_hold_stays_down_until_both_are_gone() {
    let mut hands = Hands::default();
    hands.hand(0, LEFT, hand(Movement::Press));
    hands.hand(1, LEFT, hand(Movement::Press));
    assert_eq!(
        heard(&mut hands),
        [FromCockpit::Hand(hand(Movement::Press))]
    );
    hands.hand(0, LEFT, hand(Movement::Release));
    assert_eq!(heard(&mut hands), []);
    assert!(hands.let_go(1));
    assert_eq!(
        heard(&mut hands),
        [FromCockpit::Hand(hand(Movement::Release))]
    );
}

#[test]
fn a_page_that_is_gone_has_let_go_of_everything_and_of_nothing_else() {
    let mut hands = Hands::default();
    hands.hand(0, LEFT, hand(Movement::Press));
    touch(&mut hands, 0, 1, Phase::Down, [3.0, 4.0]);
    touch(&mut hands, 0, 1, Phase::Moved, [5.0, 6.0]);
    touch(&mut hands, 1, 0, Phase::Down, [7.0, 8.0]);
    heard(&mut hands);
    assert!(hands.let_go(0));
    let mut ends = heard(&mut hands);
    ends.sort_by_key(|end| matches!(end, FromCockpit::Touch { .. }));
    let cancelled = FromCockpit::Touch {
        finger: 101,
        phase: Phase::Cancelled,
        at: [5.0, 6.0],
    };
    assert_eq!(
        ends,
        [FromCockpit::Hand(hand(Movement::Release)), cancelled]
    );
    assert!(!hands.let_go(0));
    assert_eq!(heard(&mut hands), []);
}

#[test]
fn no_two_pages_have_a_finger_of_the_same_number() {
    let mut hands = Hands::default();
    let mut numbers = std::collections::BTreeSet::new();
    for seat in 0..crate::board::SEATS {
        for finger in 0..FINGERS {
            touch(&mut hands, seat, finger, Phase::Down, [1.0, 1.0]);
        }
    }
    for said in heard(&mut hands) {
        let FromCockpit::Touch { finger, .. } = said else {
            panic!("{said:?}")
        };
        assert!(finger >= FIRST_FINGER && numbers.insert(finger), "{finger}");
    }
    assert_eq!(numbers.len(), 80);
}

#[test]
fn a_finger_that_does_not_touch_moves_nothing() {
    let mut hands = Hands::default();
    touch(&mut hands, 0, 0, Phase::Moved, [1.0, 1.0]);
    touch(&mut hands, 0, 0, Phase::Up, [1.0, 1.0]);
    touch(&mut hands, 0, FINGERS, Phase::Down, [1.0, 1.0]);
    assert_eq!(heard(&mut hands), []);
}

#[test]
fn a_finger_beside_the_picture_is_at_its_edge() {
    let mut hands = Hands::default();
    touch(&mut hands, 0, 0, Phase::Down, [-5.0, 900.0]);
    let at_the_edge = FromCockpit::Touch {
        finger: 100,
        phase: Phase::Down,
        at: [0.0, 50.0],
    };
    assert_eq!(heard(&mut hands), [at_the_edge]);
}

#[test]
fn nothing_turns_without_end() {
    let mut hands = Hands::default();
    hands.hand(0, LEFT, hand(Movement::Turn(i16::MIN)));
    hands.hand(0, LEFT, hand(Movement::Turn(0)));
    hands.hand(0, LEFT, hand(Movement::Turn(-2)));
    hands.wheel((LEFT, SIZE), [1.0, 2.0], 1e9);
    let wheel = FromCockpit::Wheel {
        at: [1.0, 2.0],
        rows: 100.0,
    };
    let turned = |by| FromCockpit::Hand(hand(Movement::Turn(by)));
    assert_eq!(heard(&mut hands), [turned(-100), turned(-2), wheel]);
}

#[test]
fn a_deck_that_does_not_ask_hears_every_end_and_no_queue_without_end() {
    let mut hands = Hands::default();
    hands.hand(0, LEFT, hand(Movement::Press));
    touch(&mut hands, 0, 0, Phase::Down, [1.0, 1.0]);
    for _ in 0..3 * MOST_WAITING {
        hands.hand(0, LEFT, hand(Movement::Turn(1)));
        touch(&mut hands, 0, 0, Phase::Moved, [2.0, 2.0]);
        hands.wheel((LEFT, SIZE), [1.0, 2.0], 1.0);
    }
    // There is no room for the begin of another one, so there is no end of it either.
    hands.hand(1, LEFT, hand(Movement::Press));
    touch(&mut hands, 1, 0, Phase::Down, [1.0, 1.0]);
    hands.let_go(1);
    hands.let_go(0);
    let heard = heard(&mut hands);
    assert_eq!(heard.len(), MOST_WAITING + 2);
    let is_end = |said: &&FromCockpit| {
        matches!(
            said,
            FromCockpit::Hand(Hand {
                movement: Movement::Release,
                ..
            }) | FromCockpit::Touch {
                phase: Phase::Cancelled,
                ..
            }
        )
    };
    assert_eq!(heard[MOST_WAITING..].iter().filter(is_end).count(), 2);
}
