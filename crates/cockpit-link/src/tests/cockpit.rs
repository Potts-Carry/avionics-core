// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the cockpit sends.

use super::*;
use crate::{Control, Direction, Hand, Key, Movement, Phase, Place, Power, Ring, TwoRings};
use crate::{Yoke, YokeChange, YokeInput, YokeSide};

/// One half, and minus two, as they are written.
const HALF: [u8; 4] = [0, 0, 0, 63];
const MINUS_TWO: [u8; 4] = [0, 0, 0, 192];

/// `sent` has these bytes with this mark, which is 0 for what a deck may leave out, and is understood
/// from them and not from fewer.
fn keeps(sent: FromCockpit, mark: u8, kind: u8, body: &[u8]) {
    let mut bytes = message(kind, body);
    bytes[1] = mark;
    assert_eq!(sent.packet().as_bytes(), bytes, "{sent:?}");
    assert_eq!(from_cockpit(&bytes), Ok(Some(sent)));
    for end in 0..body.len() {
        let short = from_cockpit(&message(kind, &body[..end]));
        assert!(matches!(short, Err(Fault::Wrong(_))), "{sent:?}, {end}");
    }
}

#[test]
fn each_message_keeps_its_bytes() {
    keeps(FromCockpit::Here, 0, 65, &[]);
    keeps(FromCockpit::Paused(true), 1, 66, &[1]);
    keeps(FromCockpit::Brightness(0.5), 0, 68, &HALF);
    keeps(FromCockpit::Shown(n(5)), 0, 69, &[5, 0, 0, 0, 0, 0, 0, 0]);
    keeps(FromCockpit::WantsWhole, 1, 70, &[]);
    let wheel = FromCockpit::Wheel {
        at: [0.5, 0.5],
        rows: -2.0,
    };
    keeps(wheel, 0, 73, &[HALF, HALF, MINUS_TWO].concat());
    keeps(FromCockpit::Device([7; 16]), 1, 74, &[7; 16]);
    keeps(FromCockpit::Opened(false), 1, 75, &[0]);
    keeps(FromCockpit::Free(3), 1, 76, &[3]);
}

#[test]
fn a_supply_is_told_as_far_as_it_is_known() {
    let power = |power, body: &[u8]| keeps(FromCockpit::Power(power), 1, 67, body);
    power(Power::Unknown, &[0; 5]);
    power(Power::Switched(false), &[1, 0, 0, 0, 0]);
    power(Power::Switched(true), &[1, 0, 0, 128, 63]);
    power(Power::Volts(0.5), &[&[2][..], &HALF].concat());
    power(Power::Share(-2.0), &[&[3][..], &MINUS_TWO].concat());
}

#[test]
fn a_hand_says_where_and_what_and_how() {
    let hand = |control, movement, body: &[u8]| {
        let hand = Hand {
            place: Place::RIGHT,
            control,
            movement,
        };
        keeps(FromCockpit::Hand(hand), 1, 71, body);
    };
    let pages = Control::Knob(TwoRings::Pages, Ring::Small);
    let stick = Control::Key(Key::Stick);
    let softkey = Control::Softkey(12);
    hand(softkey, Movement::Press, &[1, 12, 0, 0, 0, 0]);
    hand(softkey, Movement::Release, &[1, 12, 0, 1, 0, 0]);
    hand(pages, Movement::Turn(-2), &[1, 73, 0, 2, 254, 255]);
    let tilt = Movement::Tilt(Direction::UpLeft);
    hand(stick, tilt, &[1, 37, 0, 3, 7, 0]);
    hand(Control::Other(999), Movement::Held, &[1, 231, 3, 4, 0, 0]);
}

#[test]
fn a_button_of_the_yoke_says_whose_and_which_and_what() {
    let yoke = |side, input, change, body: &[u8]| {
        let yoke = Yoke {
            side,
            input,
            change,
        };
        keeps(FromCockpit::Yoke(yoke), 0, 79, body);
    };
    let sides = [YokeSide::Unknown, YokeSide::Left, YokeSide::Right];
    for (number, side) in (0..).zip(sides) {
        let change = YokeChange::Pressed;
        yoke(side, YokeInput::Disconnect, change, &[number, 1, 1]);
    }
    for (number, input) in (1..).zip(YokeInput::ALL) {
        yoke(YokeSide::Left, input, YokeChange::Released, &[1, number, 2]);
    }
    for (number, change) in [
        (0, YokeChange::Listens { ends: true }),
        (1, YokeChange::Pressed),
        (2, YokeChange::Released),
        (3, YokeChange::StillHeld),
        (4, YokeChange::Listens { ends: false }),
    ] {
        yoke(
            YokeSide::Unknown,
            YokeInput::TrimUp,
            change,
            &[0, 2, number],
        );
    }
}

#[test]
fn an_input_of_a_later_cockpit_is_passed_over_and_the_link_goes_on() {
    // An input, and a change, that are not known here.
    for later in [[0, 5, 1], [0, 1, 5]] {
        assert_eq!(from_cockpit(&message(79, &later)), Ok(None));
    }
    // A deck that does not know the message at all goes by its mark.
    let yoke = Yoke {
        side: YokeSide::Unknown,
        input: YokeInput::Disconnect,
        change: YokeChange::Pressed,
    };
    let mut packet = FromCockpit::Yoke(yoke).packet().as_bytes().to_vec();
    packet[0] = 126;
    assert_eq!(from_cockpit(&packet), Ok(None));
}

#[test]
fn a_finger_has_a_number_and_can_be_cancelled() {
    for (number, phase) in [
        (0, Phase::Down),
        (1, Phase::Moved),
        (2, Phase::Up),
        (3, Phase::Cancelled),
    ] {
        let touch = FromCockpit::Touch {
            finger: 9,
            phase,
            at: [0.5, -2.0],
        };
        let body = [&[9, number][..], &HALF, &MINUS_TWO].concat();
        keeps(touch, 1, 72, &body);
    }
}

#[test]
fn what_no_cockpit_says_is_refused() {
    let nan = f32::NAN.to_le_bytes();
    let endless = f32::INFINITY.to_le_bytes();
    for wrong in [
        message(66, &[2]),
        message(67, &[4, 0, 0, 0, 0]),
        message(67, &[&[2][..], &nan].concat()),
        message(68, &MINUS_TWO),
        message(68, &2.0_f32.to_le_bytes()),
        message(69, &[0; 8]),
        message(71, &[0, 1, 0, 5, 0, 0]),
        message(71, &[0, 37, 0, 3, 8, 0]),
        message(71, &[0, 37, 0, 3, 255, 255]),
        message(72, &[&[0, 4][..], &HALF, &HALF].concat()),
        message(72, &[&[0, 0][..], &HALF, &nan].concat()),
        message(73, &[HALF, HALF, endless].concat()),
        message(75, &[2]),
        message(76, &[4]),
    ] {
        let read = from_cockpit(&wrong);
        assert!(matches!(read, Err(Fault::Wrong(_))), "{wrong:?}: {read:?}");
    }
}
