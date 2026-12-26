// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One hand is one press, and it is held as long as the last command of it lasts.

use super::*;
use crate::Commands;

/// The places of the commands of `input`.
fn all(input: YokeInput) -> Vec<usize> {
    let all = YOKE_COMMANDS.iter().enumerate();
    let ours = all.filter(|(_, (_, which))| *which == input);
    ours.map(|(index, _)| index).collect()
}

const PRESSED: Option<Yoke> = Some(yoke(YokeInput::Disconnect, YokeChange::Pressed));
const RELEASED: [Yoke; 1] = [yoke(YokeInput::Disconnect, YokeChange::Released)];

#[test]
fn a_command_is_either_listened_to_or_a_key_of_the_deck() {
    let keys = Commands::chosen(None, &[]).unwrap();
    for (index, (name, _)) in YOKE_COMMANDS.iter().enumerate() {
        assert!(keys.all().iter().all(|key| key.name != *name), "{name}");
        let mut names = YOKE_COMMANDS.iter().map(|(name, _)| name);
        assert_eq!(names.position(|other| other == name), Some(index));
    }
}

#[test]
fn a_command_works_the_input_that_its_name_says() {
    for (name, input) in YOKE_COMMANDS {
        let (_, name) = name.rsplit_once('/').unwrap();
        let begins = [
            ("servos_", YokeInput::Disconnect),
            ("ap_disc_", YokeInput::Disconnect),
            ("pitch_trim_up", YokeInput::TrimUp),
            ("pitch_trim_down", YokeInput::TrimDown),
            ("take_off_go_around", YokeInput::GoAround),
        ];
        let mut says = begins.iter().filter(|(begins, _)| name.starts_with(begins));
        assert_eq!(says.next().map(|(_, says)| *says), Some(input), "{name}");
        // The wheel of the trim is no switch.
        assert!(!name.contains("mech"), "{name}");
    }
}

#[test]
fn the_deck_hears_of_the_inputs_that_x_plane_has() {
    let ends = YokeChange::Listens { ends: true };
    let every = (0..YOKE_COMMANDS.len()).collect::<Vec<_>>();
    let expected = YokeInput::ALL.map(|input| yoke(input, ends));
    assert_eq!(listened(&every).collect::<Vec<_>>(), expected);
    let one = all(YokeInput::TrimDown)[1];
    let known = listened(&[one]).collect::<Vec<_>>();
    assert_eq!(known, [yoke(YokeInput::TrimDown, ends)]);
    assert_eq!(listened(&[]).count(), 0);
}

#[test]
fn every_command_presses_its_input() {
    for (index, (_, input)) in YOKE_COMMANDS.into_iter().enumerate() {
        let (mut hands, now) = (OnYoke::default(), Instant::now());
        let pressed = yoke(input, YokeChange::Pressed);
        assert_eq!(hands.begin(index, now), Some(pressed));
        assert_eq!(hands.frame(now), []);
        hands.end(index);
        let released = yoke(input, YokeChange::Released);
        assert_eq!(hands.frame(now), [released]);
        assert_eq!(hands, OnYoke::default());
    }
    assert_eq!(OnYoke::default().begin(99, Instant::now()), None);
}

#[test]
fn of_two_commands_that_one_hand_holds_the_last_one_counts() {
    let (mut hands, now) = (OnYoke::default(), Instant::now());
    let [one, other, ..] = all(YokeInput::Disconnect)[..] else {
        panic!("there are several");
    };
    assert_eq!(hands.begin(one, now), PRESSED);
    assert_eq!(hands.begin(other, now), None);
    // The first has begun twice.
    assert_eq!(hands.begin(one, now), None);
    for ends in [one, other] {
        hands.end(ends);
        assert_eq!(hands.frame(now), []);
    }
    hands.end(one);
    assert_eq!(hands.frame(now), RELEASED);
    assert_eq!(hands.frame(now), []);
}

#[test]
fn a_command_that_follows_another_in_the_same_frame_is_the_same_press() {
    let (mut hands, now) = (OnYoke::default(), Instant::now());
    let disconnect = all(YokeInput::Disconnect);
    assert_eq!(hands.begin(disconnect[0], now), PRESSED);
    hands.end(disconnect[0]);
    assert_eq!(hands.begin(disconnect[1], now), None);
    hands.end(disconnect[1]);
    assert_eq!(hands.frame(now), RELEASED);
    assert_eq!(hands.begin(disconnect[1], now), PRESSED);
}

#[test]
fn what_is_held_is_said_again_four_times_a_second() {
    let (mut hands, began) = (OnYoke::default(), Instant::now());
    hands.begin(all(YokeInput::Disconnect)[0], began);
    let trim = all(YokeInput::TrimUp)[0];
    hands.begin(trim, began + AGAIN / 2);
    let said = (1..=1_000).map(|ms| hands.frame(began + Duration::from_millis(ms)));
    let said = said.flatten().collect::<Vec<_>>();
    let count = |input| {
        let still = yoke(input, YokeChange::StillHeld);
        said.iter().filter(|said| **said == still).count()
    };
    let counts = [YokeInput::Disconnect, YokeInput::TrimUp].map(count);
    assert_eq!((counts, said.len()), ([4, 3], 7));
}

#[test]
fn a_new_flight_lets_go_and_the_late_end_means_nothing() {
    let (mut hands, now) = (OnYoke::default(), Instant::now());
    let index = all(YokeInput::Disconnect)[0];
    hands.begin(index, now);
    hands.let_go();
    assert_eq!(hands.frame(now), RELEASED);
    assert_eq!(hands.frame(now + AGAIN), []);
    hands.end(index);
    assert_eq!(hands.frame(now), []);
    assert_eq!(hands.begin(index, now), PRESSED);
    hands.end(index);
    assert_eq!(hands.frame(now), RELEASED);
}
