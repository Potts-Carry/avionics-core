// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use core::time::Duration;
use std::borrow::ToOwned;
use std::string::String;
use std::vec::Vec;
use std::{format, vec};

use avionics_base::step::{Clock, Tick};
use avionics_base::time::{STEP, Time};

use super::*;

const AFTER: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Top,
    Map,
    Layout,
    Code,
}

const LEVELS: [Level; 4] = [Level::Top, Level::Map, Level::Layout, Level::Code];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Detail,
    Radar,
    Rain,
    Snow,
    Ident,
    Tilt,
}

/// Which weather is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    Rain,
    Snow,
}

type TestKey = Key<Level, Act, Need>;
type TestSoftkeys = Softkeys<Level, Act>;

const fn key(place: u8, name: &'static str, does: Does<Level, Act>) -> TestKey {
    Key {
        place,
        name,
        does,
        needs: None,
    }
}

const fn needing(need: Need, key: TestKey) -> TestKey {
    Key {
        needs: Some(need),
        ..key
    }
}

#[derive(Clone)]
struct Display {
    top: Vec<TestKey>,
    map: Vec<TestKey>,
    layout: Vec<TestKey>,
    code: Vec<TestKey>,
    top_returns_to: Option<Level>,
    has: Vec<Need>,
    dead: Option<Does<Level, Act>>,
    detail: u8,
}

fn display() -> Display {
    Display {
        top: vec![
            key(2, "Map", Does::Opens(Level::Map)),
            key(3, "Code", Does::Opens(Level::Code)),
        ],
        map: vec![
            key(1, "Layout", Does::Opens(Level::Layout)),
            key(2, "Detail", Does::Acts(Act::Detail)),
            needing(Need::Rain, key(6, "Rain", Does::Acts(Act::Rain))),
            needing(Need::Snow, key(6, "Snow", Does::Acts(Act::Snow))),
            key(6, "Radar", Does::Acts(Act::Radar)),
            key(7, "Map", Does::Opens(Level::Map)),
            key(8, "Tilt", Does::Acts(Act::Tilt)),
            key(11, "Back", Does::Opens(Level::Top)),
        ],
        layout: vec![key(11, "Back", Does::Opens(Level::Map))],
        code: vec![key(9, "Ident", Does::ActsAndOpens(Act::Ident, Level::Top))],
        top_returns_to: None,
        has: Vec::new(),
        dead: None,
        detail: 3,
    }
}

impl Strip for Display {
    type Level = Level;
    type Act = Act;
    type Need = Need;
    type Face = String;

    fn keys(&self, level: Level) -> &[TestKey] {
        match level {
            Level::Top => &self.top,
            Level::Map => &self.map,
            Level::Layout => &self.layout,
            Level::Code => &self.code,
        }
    }

    fn returns(&self, level: Level) -> Option<Return<Level>> {
        let (after, to) = match level {
            Level::Top => (AFTER, self.top_returns_to?),
            Level::Map => (AFTER, Level::Top),
            Level::Layout => (AFTER, Level::Map),
            Level::Code => (AFTER / 3, Level::Top),
        };
        Some(Return { after, to })
    }

    fn has(&self, need: Need) -> bool {
        self.has.contains(&need)
    }

    fn is_live(&self, does: &Does<Level, Act>) -> bool {
        self.dead != Some(*does)
    }

    fn face(&self, key: &TestKey) -> String {
        match key.does {
            Does::Acts(Act::Detail) => format!("{} {}", key.name, self.detail),
            _ => key.name.to_owned(),
        }
    }
}

/// Gives the steps, one after the other.
struct Steps {
    clock: Clock,
    now: Time,
}

impl Steps {
    fn begun() -> Self {
        let mut clock = Clock::new();
        clock.tick(Time::START).expect("the first step");
        let now = Time::START;
        Self { clock, now }
    }

    fn after(&mut self, passed: Duration) -> Tick {
        self.now = self.now.after(passed);
        self.clock.tick(self.now).expect("a later step")
    }

    /// What the last step finds of `whole`, a step at a time.
    fn over(
        &mut self,
        whole: Duration,
        keys: &mut TestSoftkeys,
        strip: &Display,
    ) -> Stepped<Level, Act> {
        let mut last = Stepped {
            held: None,
            moved: None,
        };
        for _ in 0..whole.as_millis() / STEP.as_millis() {
            assert_eq!(last.moved, None, "earlier than expected");
            last = keys.step(&self.after(STEP), strip);
        }
        last
    }
}

const fn moved(from: Level, to: Level) -> Option<Moved<Level>> {
    Some(Moved { from, to })
}

const fn acts(act: Act) -> Option<Pressed<Level, Act>> {
    let act = Some(act);
    Some(Pressed { act, moved: None })
}

#[test]
fn a_press_opens_a_level_acts_or_does_both() {
    let (strip, mut keys) = (display(), Softkeys::new(Level::Top));
    let opened = Pressed {
        act: None,
        moved: moved(Level::Top, Level::Map),
    };
    assert_eq!(keys.press(2, &strip), Some(opened));
    assert_eq!(keys.level(), Level::Map);
    assert_eq!(keys.press(2, &strip), acts(Act::Detail));
    assert_eq!(keys.level(), Level::Map);
    let mut keys = Softkeys::new(Level::Code);
    let both = Pressed {
        act: Some(Act::Ident),
        moved: moved(Level::Code, Level::Top),
    };
    assert_eq!(keys.press(9, &strip), Some(both));
    assert_eq!(keys.level(), Level::Top);
}

#[test]
fn a_key_that_looks_dead_and_a_blank_place_do_nothing() {
    let strip = display();
    for place in [1, 2] {
        let mut keys = TestSoftkeys::new(Level::Map);
        let here = strip.map.iter().find(|key| key.place == place);
        let dead = Display {
            dead: here.map(|key| key.does),
            ..strip.clone()
        };
        let is_live = |strip| keys.shown(place, strip).expect("a key").is_live;
        assert!(is_live(&strip));
        assert!(!is_live(&dead));
        assert_eq!(keys.press(place, &dead), None);
        assert_eq!(keys.level(), Level::Map);
    }
    let mut keys = TestSoftkeys::new(Level::Map);
    assert_eq!(keys.shown(3, &strip), None);
    assert_eq!(keys.press(3, &strip), None);
}

#[test]
fn a_key_has_the_face_of_now_and_says_whether_its_level_is_open() {
    let keys = TestSoftkeys::new(Level::Map);
    let shown = |place, detail| {
        let strip = Display {
            detail,
            ..display()
        };
        let shown = keys.shown(place, &strip).expect("a key");
        (shown.face, shown.is_open)
    };
    assert_eq!(shown(2, 3), ("Detail 3".to_owned(), false));
    assert_eq!(shown(2, 1), ("Detail 1".to_owned(), false));
    assert_eq!(shown(1, 3), ("Layout".to_owned(), false));
    assert_eq!(shown(7, 3), ("Map".to_owned(), true));
}

/// Both the look and the press follow the weather that is chosen.
#[test]
fn of_several_keys_at_one_place_the_first_that_has_what_it_needs_is_there() {
    for (has, face, act) in [
        (vec![], "Radar", Act::Radar),
        (vec![Need::Rain], "Rain", Act::Rain),
        (vec![Need::Snow], "Snow", Act::Snow),
        (vec![Need::Snow, Need::Rain], "Rain", Act::Rain),
    ] {
        let strip = Display { has, ..display() };
        let mut keys = Softkeys::new(Level::Map);
        let shown = keys.shown(6, &strip).expect("a key");
        assert_eq!(shown.face, face);
        assert_eq!(keys.press(6, &strip), acts(act));
    }
}

#[test]
fn a_level_that_nobody_uses_closes_after_its_own_time_to_its_own_level() {
    let (strip, mut steps) = (display(), Steps::begun());
    let mut keys = Softkeys::new(Level::Layout);
    for (from, to) in [(Level::Layout, Level::Map), (Level::Map, Level::Top)] {
        assert_eq!(steps.over(AFTER, &mut keys, &strip).moved, None);
        assert_eq!(steps.over(STEP, &mut keys, &strip).moved, moved(from, to));
    }
    assert_eq!(steps.over(AFTER * 2, &mut keys, &strip).moved, None);
    let mut keys = Softkeys::new(Level::Code);
    assert_eq!(steps.over(AFTER / 3, &mut keys, &strip).moved, None);
    let closed = steps.over(STEP, &mut keys, &strip).moved;
    assert_eq!(closed, moved(Level::Code, Level::Top));
}

#[test]
fn any_use_and_any_gap_let_the_time_begin_anew() {
    type Use = fn(&mut TestSoftkeys, &mut Steps, &Display);
    let uses: [Use; 4] = [
        |keys, _, strip| assert_eq!(keys.press(3, strip), None),
        |keys, _, _| keys.used(),
        |keys, _, _| assert_eq!(keys.go_to(Level::Layout), None),
        |keys, steps, strip| {
            let stepped = keys.step(&steps.after(AFTER * 2), strip);
            assert_eq!(stepped.moved, None);
        },
    ];
    for (nth, uses) in uses.into_iter().enumerate() {
        let (strip, mut steps) = (display(), Steps::begun());
        let mut keys = Softkeys::new(Level::Layout);
        assert_eq!(steps.over(AFTER, &mut keys, &strip).moved, None);
        uses(&mut keys, &mut steps, &strip);
        // The gap is itself the first step of the new time.
        let later = steps.over(AFTER - STEP, &mut keys, &strip);
        assert_eq!(later.moved, None, "{nth}");
    }
}

#[test]
fn a_key_that_is_held_gives_its_act_with_the_time_until_it_is_let_go() {
    let (strip, mut steps) = (display(), Steps::begun());
    let mut keys = Softkeys::new(Level::Map);
    assert_eq!(keys.press(8, &strip), acts(Act::Tilt));
    let held = |time| {
        let act = Act::Tilt;
        Some(HeldFor { act, time })
    };
    let first = steps.over(STEP, &mut keys, &strip);
    assert_eq!(first.held, held(Duration::ZERO));
    // It is longer than the level stays open without use.
    let later = steps.over(AFTER * 2, &mut keys, &strip);
    assert_eq!((later.held, later.moved), (held(AFTER * 2), None));
    assert_eq!(keys.release(2), None, "another key");
    assert!(steps.over(STEP, &mut keys, &strip).held.is_some());
    assert_eq!(keys.release(8), Some(Act::Tilt));
    assert_eq!(steps.over(STEP, &mut keys, &strip).held, None);
    assert_eq!(keys.release(8), None, "once only");
}

#[test]
fn a_key_is_held_no_longer_when_it_dies_or_another_is_pressed_or_the_level_closes() {
    type End = fn(&mut TestSoftkeys, &mut Display);
    let ends: [End; 4] = [
        |_, strip| strip.dead = Some(Does::Acts(Act::Tilt)),
        |keys, strip| assert_eq!(keys.press(3, strip), None),
        |keys, strip| assert!(keys.press(1, strip).is_some()),
        |keys, _| assert!(keys.go_to(Level::Top).is_some()),
    ];
    for (nth, end) in ends.into_iter().enumerate() {
        let (mut strip, mut steps) = (display(), Steps::begun());
        let mut keys = Softkeys::new(Level::Map);
        assert_eq!(keys.press(8, &strip), acts(Act::Tilt));
        assert!(steps.over(STEP, &mut keys, &strip).held.is_some());
        end(&mut keys, &mut strip);
        assert_eq!(steps.over(STEP, &mut keys, &strip).held, None, "{nth}");
        assert_eq!(keys.release(8), None, "{nth}");
    }
}

#[test]
fn a_key_that_opens_a_level_is_not_held() {
    let (strip, mut keys) = (display(), TestSoftkeys::new(Level::Code));
    assert!(keys.press(9, &strip).is_some());
    assert_eq!(keys.release(9), None);
}

#[test]
fn the_deck_can_open_a_level_and_hears_what_has_closed() {
    let mut keys = TestSoftkeys::new(Level::Layout);
    assert_eq!(keys.go_to(Level::Top), moved(Level::Layout, Level::Top));
    assert_eq!(keys.go_to(Level::Top), None, "open already");
    assert_eq!(keys.level(), Level::Top);
}

#[test]
fn a_key_that_does_not_fit_its_strip_is_told() {
    let level = Level::Map;
    assert_eq!(check(&display(), &LEVELS, 12), Ok(()));
    let place = Fault::NoPlace { level, place: 11 };
    assert_eq!(check(&display(), &LEVELS, 10), Err(place));

    let rain = needing(Need::Rain, key(6, "Other", Does::Acts(Act::Rain)));
    let snow = needing(Need::Snow, key(2, "Snow", Does::Acts(Act::Snow)));
    for (other, place) in [(rain, 6), (snow, 2)] {
        let mut strip = display();
        strip.map.push(other);
        let hidden = Fault::Hidden { level, place };
        assert_eq!(check(&strip, &LEVELS, 12), Err(hidden));
    }
}

#[test]
fn a_level_that_is_missing_or_cannot_be_left_or_never_rests_is_told() {
    let level = Level::Map;
    let missing = Level::Layout;
    let gone = Fault::NoLevel { level, missing };
    let some = [Level::Map, Level::Top, Level::Code];
    assert_eq!(check(&display(), &some, 12), Err(gone));

    let closed = Display {
        layout: vec![key(1, "Layout", Does::Opens(Level::Layout))],
        ..display()
    };
    let level = Level::Layout;
    assert_eq!(check(&closed, &LEVELS, 12), Err(Fault::NoWayOut { level }));

    let round = Display {
        top_returns_to: Some(Level::Layout),
        ..display()
    };
    let level = Level::Top;
    assert_eq!(check(&round, &LEVELS, 12), Err(Fault::NoRest { level }));
    let alone = Display {
        top: Vec::new(),
        ..round
    };
    let gone = Fault::NoLevel { level, missing };
    assert_eq!(check(&alone, &[level], 12), Err(gone));
}
