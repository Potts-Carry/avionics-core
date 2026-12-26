// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use cockpit_link::{Control, Direction, Hand, Key, Movement, Part, Place, Ring, TwoRings, Way};
use sim_avionics_bay::{PanelControlKind, PanelUse, Signal};

use super::*;

const COM: Control = Control::Knob(TwoRings::Com, Ring::Small);
const STICK: Control = Control::Key(Key::Stick);
const MENU: Control = Control::Key(Key::Menu);

/// A menu key on each display, a knob that is turned and pressed, and a side of a stick.
fn fitted() -> Vec<Fitted> {
    let fitted = |place, unit, control, way| {
        Fitted::new(place, unit, Part { control, way }, "What a person reads")
    };
    let up = Way::Tilt(Direction::Up);
    vec![
        fitted(Place::LEFT, "left_display", MENU, Way::Press),
        fitted(Place::RIGHT, "right_display", MENU, Way::Press),
        fitted(Place::LEFT, "left_display", COM, Way::Turn),
        fitted(Place::LEFT, "left_display", COM, Way::Press),
        fitted(Place::RIGHT, "right_display", STICK, up),
    ]
}

/// What the aircraft tells: a voltage of its own, and then the controls in their order.
fn told() -> Vec<Signal> {
    let own = Signal::quantity("elec.bus.main.voltage", "V");
    let controls = fitted();
    let controls = controls.iter().map(|it| it.control().signal());
    [own].into_iter().chain(controls).collect()
}

/// The values at a step where the controls stand so.
fn values(controls: [f64; 5]) -> Vec<Option<f64>> {
    [28.0].into_iter().chain(controls).map(Some).collect()
}

fn hand(place: Place, control: Control, movement: Movement) -> Hand {
    Hand {
        place,
        control,
        movement,
    }
}

#[test]
fn the_simulator_gets_a_key_or_a_knob_for_each_part() {
    let fitted = fitted();
    let named = fitted
        .iter()
        .map(|it| (it.control().id(), it.control().kind));
    let expected = [
        ("left_display.menu", PanelControlKind::Key),
        ("right_display.menu", PanelControlKind::Key),
        ("left_display.com_small", PanelControlKind::Knob),
        ("left_display.com_push", PanelControlKind::Key),
        ("right_display.stick_up", PanelControlKind::Key),
    ];
    let expected = expected.map(|(id, kind)| (id.to_owned(), kind));
    assert_eq!(named.collect::<Vec<_>>(), expected);
    let first = fitted.into_iter().next().expect("the key");
    assert_eq!(first.control().label, "What a person reads");
    assert_eq!(first.control().used_as, None);
    let used = first.used_as(PanelUse::Softkey(3));
    assert_eq!(used.control().used_as, Some(PanelUse::Softkey(3)));
}

#[test]
fn a_hand_is_told_once_and_with_its_place() {
    let mut hands = Hands::new(&fitted(), &told());
    assert_eq!(hands.untold(), []);
    assert_eq!(hands.since_last(&values([0.0; 5])), []);
    let held = values([0.0, 1.0, -3.0, 1.0, 1.0]);
    let expected = [
        hand(Place::RIGHT, MENU, Movement::Press),
        hand(Place::LEFT, COM, Movement::Turn(-3)),
        hand(Place::LEFT, COM, Movement::Press),
        hand(Place::RIGHT, STICK, Movement::Tilt(Direction::Up)),
    ];
    assert_eq!(hands.since_last(&held), expected);
    assert_eq!(hands.since_last(&held), []);
    let expected = [
        hand(Place::RIGHT, MENU, Movement::Release),
        hand(Place::LEFT, COM, Movement::Turn(5)),
        hand(Place::LEFT, COM, Movement::Release),
        hand(Place::RIGHT, STICK, Movement::Release),
    ];
    let let_go = values([0.0, 0.0, 2.0, 0.0, 0.0]);
    assert_eq!(hands.since_last(&let_go), expected);
}

/// All controls are at rest when the deck is switched on, so what stands otherwise at its first step was
/// moved meanwhile.
#[test]
fn a_hand_before_the_first_step_is_not_lost() {
    let mut hands = Hands::new(&fitted(), &told());
    let expected = [
        hand(Place::LEFT, MENU, Movement::Press),
        hand(Place::LEFT, COM, Movement::Turn(2)),
    ];
    let first = values([1.0, 0.0, 2.0, 0.0, 0.0]);
    assert_eq!(hands.since_last(&first), expected);
}

/// A flight that is taken back goes on with the copy, which knows how the controls stood then.
#[test]
fn a_copy_goes_on_from_where_it_was_made() {
    let mut hands = Hands::new(&fitted(), &told());
    hands.since_last(&values([1.0, 0.0, 4.0, 0.0, 0.0]));
    let mut copy = hands.clone();
    hands.since_last(&values([0.0, 0.0, 9.0, 0.0, 0.0]));
    let expected = [
        hand(Place::LEFT, MENU, Movement::Release),
        hand(Place::LEFT, COM, Movement::Turn(1)),
    ];
    let next = values([0.0, 0.0, 5.0, 0.0, 0.0]);
    assert_eq!(copy.since_last(&next), expected);
}

#[test]
fn a_control_that_is_not_told_of_moves_nothing() {
    let mut without = Hands::new(&fitted(), &[]);
    assert_eq!(without.untold().len(), 5);
    assert_eq!(without.since_last(&[]), []);

    let mut hands = Hands::new(&fitted(), &told());
    hands.since_last(&values([1.0, 0.0, 4.0, 0.0, 0.0]));
    assert_eq!(hands.since_last(&[None; 6]), []);
    assert_eq!(hands.since_last(&values([1.0, 0.0, 9.0, 0.0, 0.0])), []);
}

#[test]
fn more_clicks_than_a_movement_holds_are_as_many_as_it_holds() {
    for (at, clicks) in [(40_000.0, i16::MAX), (-40_000.0, i16::MIN)] {
        let mut hands = Hands::new(&fitted(), &told());
        let expected = [hand(Place::LEFT, COM, Movement::Turn(clicks))];
        let turned = values([0.0, 0.0, at, 0.0, 0.0]);
        assert_eq!(hands.since_last(&turned), expected);
    }
}
