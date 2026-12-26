// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The yoke has a link of its own.

use cockpit_link::{FromCockpit, Reason, Yoke, YokeChange, YokeInput, YokeSide};

use super::*;
use crate::{CockpitError, YokeHeard, YokeState};

const SIDE: YokeSide = YokeSide::Unknown;

fn says(screen: &Screen, change: YokeChange) {
    screen.tell(FromCockpit::Yoke(Yoke {
        side: SIDE,
        input: YokeInput::GoAround,
        change,
    }));
}

/// A deck with a yoke, and the link of that.
fn yoke() -> (Server, Screen) {
    let deck = deck(&[Place::YOKE]);
    let server = Server::listen("127.0.0.1:0".parse().unwrap(), deck, || {}).unwrap();
    let greeting = CockpitGreeting {
        size: None,
        ..greeting(Place::YOKE, 7)
    };
    let screen = Screen::open(server.address(), greeting).unwrap();
    wait("the link", || screen.is_linked());
    assert_eq!(server.yoke(SIDE), YokeState::default());
    says(&screen, YokeChange::Listens { ends: true });
    wait("the input", || server.yoke(SIDE) == stands(Some(false)));
    assert!(matches!(server.heard()[..], [Heard::Arrived(_)]));
    (server, screen)
}

fn stands(go_around: Option<bool>) -> YokeState {
    YokeState {
        go_around,
        ..YokeState::default()
    }
}

fn heard(pressed: bool, go_around: Option<bool>) -> Heard {
    Heard::Yoke(YokeHeard {
        side: SIDE,
        input: YokeInput::GoAround,
        pressed,
        state: stands(go_around),
    })
}

#[test]
fn a_press_is_heard_with_its_end_and_a_hold_ends_with_the_link() {
    let (server, screen) = yoke();
    let (press, end) = (heard(true, Some(true)), heard(false, Some(false)));
    says(&screen, YokeChange::Pressed);
    says(&screen, YokeChange::Released);
    says(&screen, YokeChange::Pressed);
    drop(screen);
    let left = Heard::Left(Place::YOKE);
    let all = heard_until(&server, |heard| *heard == left);
    assert_eq!(all, [press.clone(), end, press, heard(false, None), left]);
    assert_eq!(server.yoke(SIDE), YokeState::default());
}

#[test]
fn a_hold_ends_when_the_simulator_stops_or_the_deck_wants_it() {
    let (server, screen) = yoke();
    let (press, end) = (heard(true, Some(true)), heard(false, Some(false)));
    says(&screen, YokeChange::Pressed);
    // The link is there and says so by itself, but the simulator's frame says nothing.
    assert_eq!(
        heard_until(&server, |heard| *heard == end),
        [press.clone(), end.clone()]
    );
    assert!(screen.is_linked());
    says(&screen, YokeChange::Pressed);
    wait("the press", || server.yoke(SIDE) == stands(Some(true)));
    server.let_go();
    assert_eq!(server.yoke(SIDE), stands(Some(false)));
    assert_eq!(server.heard(), [press, end]);
}

#[test]
fn a_deck_without_a_yoke_refuses_it_and_goes_on_with_its_displays() {
    let mut server = server();
    let left = screen(&server, Place::LEFT, 7);
    let yoke = screen(&server, Place::YOKE, 7);
    wait("why the link is closed", || {
        let news = yoke.take_news();
        matches!(news, Some(CockpitError::Closed(Reason::NoSuchPlace)))
    });
    let image = next_picture(&left, || server.show(Place::LEFT, shows(1, &[3; BYTES], 1)));
    assert_eq!(image.rgba(), [3; BYTES]);
    assert_eq!(server.yoke(SIDE), YokeState::default());
}

#[test]
fn a_new_link_begins_with_the_inputs_and_none_is_held() {
    let (server, screen) = yoke();
    says(&screen, YokeChange::Pressed);
    wait("the press", || server.yoke(SIDE) == stands(Some(true)));
    let address = server.address();
    drop(server);
    wait("the end of the link", || !screen.is_linked());
    // It is held all the while.
    says(&screen, YokeChange::StillHeld);
    let mut again = None;
    wait("the same address", || {
        again = Server::listen(address, deck(&[Place::YOKE]), || {}).ok();
        again.is_some()
    });
    let server = again.unwrap();
    wait("the input", || server.yoke(SIDE) == stands(Some(false)));
    says(&screen, YokeChange::StillHeld);
    says(&screen, YokeChange::Released);
    says(&screen, YokeChange::Pressed);
    let press = heard(true, Some(true));
    let heard = heard_until(&server, |heard| *heard == press);
    assert!(matches!(heard[..], [Heard::Arrived(_), Heard::Yoke(_)]));
}
