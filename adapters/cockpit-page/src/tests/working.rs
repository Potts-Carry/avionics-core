// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use cockpit_link::{FromCockpit, Hand, Movement, Phase, Power, Reason};
use cockpit_screen::Heard;

use super::browser::{Browser, Said};
use super::*;

const MENU: Control = Control::Key(Key::Menu);
const ALTITUDE: Control = Control::Knob(TwoRings::Altitude, Ring::Large);

const fn hand(control: Control, movement: Movement) -> FromCockpit {
    FromCockpit::Hand(Hand {
        place: LEFT,
        control,
        movement,
    })
}

const fn touch(finger: u8, phase: Phase) -> FromCockpit {
    let at = [10.0, 20.0];
    FromCockpit::Touch { finger, phase, at }
}

/// Waits until so much was heard.
fn heard(pages: &Pages, count: usize) -> Vec<FromCockpit> {
    let mut said = Vec::new();
    let end = Instant::now() + Duration::from_secs(10);
    while said.len() < count {
        assert!(Instant::now() < end, "only {said:?}");
        said.extend(pages.heard().into_iter().map(|heard| match heard {
            Heard::Said(LEFT, said) => said,
            other => panic!("{other:?}"),
        }));
        std::thread::sleep(Duration::from_millis(2));
    }
    said
}

#[test]
fn the_deck_hears_a_page_as_it_hears_a_cockpit() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    let wheel = FromCockpit::Wheel {
        at: [1.0, 2.0],
        rows: -1.0,
    };
    let words = [
        hand(MENU, Movement::Press),
        hand(MENU, Movement::Release),
        hand(ALTITUDE, Movement::Turn(-3)),
        touch(0, Phase::Down),
        touch(0, Phase::Moved),
        touch(0, Phase::Up),
        wheel,
    ];
    for word in words {
        browser.say(FromCockpit::Here);
        browser.say(word);
    }
    let expected = words.map(|word| match word {
        FromCockpit::Touch { phase, .. } => touch(100, phase),
        other => other,
    });
    assert_eq!(heard(&pages, words.len()), expected);
}

#[test]
fn a_page_moves_only_what_is_on_it() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    let elsewhere = FromCockpit::Hand(Hand {
        place: RIGHT,
        control: MENU,
        movement: Movement::Press,
    });
    for word in [
        hand(Control::Key(Key::Autopilot), Movement::Press),
        hand(MENU, Movement::Turn(1)),
        hand(ALTITUDE, Movement::Press),
        hand(MENU, Movement::Tilt(cockpit_link::Direction::Up)),
        hand(Control::Other(9_999), Movement::Press),
        elsewhere,
    ] {
        // It is another word of the link that ends it.
        let mut other = Browser::looking(&pages, LEFT);
        other.say(word);
        assert_eq!(end_of(&mut other), Some(Reason::Fault), "{word:?}");
    }
    browser.say(hand(MENU, Movement::Press));
    assert_eq!(heard(&pages, 1), [hand(MENU, Movement::Press)]);
}

/// What the deck says at the end.
fn end_of(browser: &mut Browser) -> Option<Reason> {
    match browser.word() {
        Some((cockpit_link::FromDeck::Closing(reason), _)) => Some(reason),
        _ => None,
    }
}

#[test]
fn what_is_held_is_let_go_when_the_connection_is_cut() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    browser.say(hand(MENU, Movement::Press));
    browser.say(touch(3, Phase::Down));
    heard(&pages, 2);
    drop(browser);
    let ends = heard(&pages, 2);
    assert!(ends.contains(&hand(MENU, Movement::Release)), "{ends:?}");
    assert!(ends.contains(&touch(103, Phase::Cancelled)), "{ends:?}");
    until("the end", || pages.lookers(LEFT) == 0);
}

#[test]
fn what_is_held_is_let_go_when_the_page_closes() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    browser.say(hand(MENU, Movement::Press));
    browser.say(FromCockpit::Closing(Reason::Ends));
    let all = heard(&pages, 2);
    assert_eq!(
        all,
        [Movement::Press, Movement::Release].map(|movement| hand(MENU, movement))
    );
}

#[test]
fn what_is_held_is_let_go_when_the_browser_says_nothing_any_more() {
    let pages = pages();
    let mut browser = Browser::looking(&pages, LEFT);
    browser.say(hand(MENU, Movement::Press));
    heard(&pages, 1);
    let begun = Instant::now();
    // The connection stays, as when a tablet has lost its network.
    assert_eq!(heard(&pages, 1), [hand(MENU, Movement::Release)]);
    assert!(
        begun.elapsed() > Duration::from_secs(4),
        "{:?}",
        begun.elapsed()
    );
}

#[test]
fn a_page_has_no_word_in_what_a_cockpit_alone_knows() {
    let pages = pages();
    for word in [
        FromCockpit::Paused(true),
        FromCockpit::Power(Power::Switched(false)),
        FromCockpit::Brightness(0.0),
        FromCockpit::Device([0; 16]),
        FromCockpit::Opened(true),
        FromCockpit::Free(0),
    ] {
        let mut browser = Browser::looking(&pages, LEFT);
        browser.say(word);
        assert_eq!(end_of(&mut browser), Some(Reason::Fault), "{word:?}");
        until("the end", || pages.lookers(LEFT) == 0);
    }
    assert_eq!(pages.heard(), []);
}

#[test]
fn a_message_that_is_broken_ends_the_call_and_nothing_else() {
    let pages = pages();
    let mut other = Browser::looking(&pages, RIGHT);
    let whole = hand(MENU, Movement::Press).packet();
    let whole = whole.as_bytes();
    let longer = [whole, &[0]].concat();
    let not_finite = {
        let mut bytes = touch(0, Phase::Down).packet().as_bytes().to_vec();
        let end = bytes.len();
        bytes[end - 4..].copy_from_slice(&f32::NAN.to_le_bytes());
        bytes
    };
    for broken in [
        &whole[..whole.len() - 1],
        &whole[..3],
        &[],
        &longer,
        &not_finite,
    ] {
        let mut browser = Browser::looking(&pages, LEFT);
        browser.send(2, broken);
        assert_eq!(end_of(&mut browser), Some(Reason::Fault), "{broken:?}");
    }
    let mut browser = Browser::looking(&pages, LEFT);
    browser.send(2, &[0; 600]);
    assert_eq!(end_of(&mut browser), Some(Reason::Fault));
    assert_eq!(browser.hear(), Said::End);
    assert_eq!(pages.heard(), []);
    pages.show(RIGHT, shows(&[1; BYTES], 1));
    assert!(other.word().is_some());
}
