// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The marks of two decks that differ in all their distances, read from their tables.
use std::vec::Vec;

use super::super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scale {
    Airspeed,
    Feet,
    Meters,
    FeetAMinute,
    MetersASecond,
    Pitch,
    Roll,
    Compass,
    Turn,
}

fn scale(name: &str, unit: &str) -> Option<Scale> {
    match (name, unit) {
        ("airspeed", "kt") => Some(Scale::Airspeed),
        ("altitude", "ft") => Some(Scale::Feet),
        ("altitude", "m") => Some(Scale::Meters),
        ("vertical speed", "ft/min") => Some(Scale::FeetAMinute),
        ("vertical speed", "m/s") => Some(Scale::MetersASecond),
        ("pitch", "deg") => Some(Scale::Pitch),
        ("roll", "deg") => Some(Scale::Roll),
        ("compass", "deg") => Some(Scale::Compass),
        ("turn", "deg") => Some(Scale::Turn),
        _ => None,
    }
}

/// 02177-03b#s2-1-airspeed-indicator, #s2-1-altimeter, #s2-1-vertical-speed-indicator-vsi,
/// #s2-1-attitude-indicator, #s2-1-horizontal-situation-indicator-hsi and #s2-1-turn-rate-indicator.
const SMALL: &str = "\
rows\tscale\tunit\tmark\tevery\tfrom\tto
-\tairspeed\tkt\tlabel\t10\t20\t-
-\tairspeed\tkt\tmajor\t10\t20\t-
-\tairspeed\tkt\tminor\t5\t20\t-
-\tairspeed\tkt\tview\t60\t20\t-
-\taltitude\tft\tlabel\t100\t-\t-
-\taltitude\tft\tmajor\t100\t-\t-
-\taltitude\tft\tminor\t20\t-\t-
-\taltitude\tft\tview\t600\t-\t-
-\taltitude\tm\tlabel\t50\t-\t-
-\taltitude\tm\tmajor\t50\t-\t-
-\taltitude\tm\tminor\t10\t-\t-
-\taltitude\tm\tview\t180\t-\t-
-\tvertical speed\tft/min\tlabel\t1000\t-2000\t2000
-\tvertical speed\tft/min\tmajor\t1000\t-2000\t2000
-\tvertical speed\tft/min\tminor\t500\t-2000\t2000
-\tvertical speed\tm/s\tlabel\t5\t-10\t10
-\tvertical speed\tm/s\tmajor\t5\t-10\t10
-\tvertical speed\tm/s\tminor\t2.5\t-10\t10
-\tpitch\tdeg\tlabel\t10\t-90\t90
-\tpitch\tdeg\tmajor\t10\t-90\t90
-\tpitch\tdeg\tminor\t5\t-25\t45
-\tpitch\tdeg\tminor\t2.5\t-20\t20
-\troll\tdeg\tmajor\t30\t-60\t60
-\troll\tdeg\tminor\t45\t-45\t45
-\troll\tdeg\tminor\t10\t-20\t20
-\tcompass\tdeg\tlabel\t30\t-\t-
-\tcompass\tdeg\tmajor\t10\t-\t-
-\tcompass\tdeg\tminor\t5\t-\t-
-\tturn\tdeg\tmajor\t9\t-18\t18
";

/// The same sections of 02537-03a.
const LARGE: &str = "\
rows\tscale\tunit\tmark\tevery\tfrom\tto
-\tairspeed\tkt\tlabel\t10\t40\t-
-\tairspeed\tkt\tmajor\t10\t40\t-
-\tairspeed\tkt\tview\t80\t40\t-
-\taltitude\tft\tlabel\t500\t-\t-
-\taltitude\tft\tmajor\t500\t-\t-
-\taltitude\tft\tminor\t100\t-\t-
-\taltitude\tft\tview\t1100\t-\t-
-\tvertical speed\tft/min\tlabel\t2000\t-6000\t6000
-\tvertical speed\tft/min\tmajor\t2000\t-6000\t6000
-\tvertical speed\tft/min\tminor\t1000\t-6000\t6000
-\tpitch\tdeg\tlabel\t5\t-\t-
-\tpitch\tdeg\tmajor\t5\t-\t-
-\tpitch\tdeg\tminor\t2.5\t-20\t20
-\troll\tdeg\tmajor\t30\t-60\t60
-\troll\tdeg\tminor\t45\t-45\t45
-\troll\tdeg\tminor\t10\t-20\t20
-\tcompass\tdeg\tlabel\t30\t-\t-
-\tcompass\tdeg\tmajor\t10\t-\t-
-\tcompass\tdeg\tminor\t5\t-\t-
-\tturn\tdeg\tmajor\t9\t-18\t18
";

/// The marks of one kind from `low` to `high`, those of each distance from the lowest.
fn marks(table: &'static str, of: Scale, mark: Mark, low: f32, high: f32) -> Vec<f32> {
    let all: Vec<_> = read(table, scale)
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let wanted = all
        .iter()
        .filter(|marks| (marks.scale, marks.mark) == (of, mark));
    wanted
        .flat_map(|marks| marks.between(low, high).unwrap())
        .collect()
}

#[test]
fn the_tapes_of_both_have_their_marks_from_the_value_at_which_they_begin() {
    let [label, minor] = [Mark::Label, Mark::Minor];
    let speed = |table, mark, low, high| marks(table, Scale::Airspeed, mark, low, high);
    // Sixty knots round 45, and eighty round 60.
    assert_eq!(
        speed(SMALL, label, 15.0, 75.0),
        [20.0, 30.0, 40.0, 50.0, 60.0, 70.0]
    );
    assert_eq!(speed(SMALL, minor, 15.0, 31.0), [20.0, 25.0, 30.0]);
    assert_eq!(
        speed(LARGE, label, 20.0, 100.0),
        [40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0]
    );
    assert_eq!(speed(LARGE, minor, 20.0, 100.0), []);
    let feet = |table, mark, low, high| marks(table, Scale::Feet, mark, low, high);
    // What 02177-03b#fig-2-8 shows at 1,110 feet, and 1,100 feet round 9,730.
    assert_eq!(
        feet(SMALL, label, 810.0, 1_410.0),
        [900.0, 1_000.0, 1_100.0, 1_200.0, 1_300.0, 1_400.0]
    );
    assert_eq!(
        feet(SMALL, minor, 1_100.0, 1_200.0),
        [1_100.0, 1_120.0, 1_140.0, 1_160.0, 1_180.0, 1_200.0]
    );
    assert_eq!(feet(LARGE, label, 9_180.0, 10_280.0), [9_500.0, 10_000.0]);
    assert_eq!(
        feet(LARGE, minor, 9_480.0, 9_730.0),
        [9_500.0, 9_600.0, 9_700.0]
    );
    // The other half of the same figure, at 1,620 meters.
    let meters = |mark, low, high| marks(SMALL, Scale::Meters, mark, low, high);
    assert_eq!(
        meters(label, 1_530.0, 1_710.0),
        [1_550.0, 1_600.0, 1_650.0, 1_700.0]
    );
    assert_eq!(meters(minor, 1_600.0, 1_625.0), [1_600.0, 1_610.0, 1_620.0]);
}

#[test]
fn the_scale_of_the_vertical_speed_ends_at_another_value_in_each() {
    let all = |table, of, mark| marks(table, of, mark, -1e6, 1e6);
    let feet = Scale::FeetAMinute;
    let small = [-2_000.0, -1_000.0, 0.0, 1_000.0, 2_000.0];
    assert_eq!(all(SMALL, feet, Mark::Major), small);
    assert_eq!(all(SMALL, feet, Mark::Minor).len(), 9);
    let large = [-6_000.0, -4_000.0, -2_000.0, 0.0, 2_000.0, 4_000.0, 6_000.0];
    assert_eq!(all(LARGE, feet, Mark::Major), large);
    assert_eq!(all(LARGE, feet, Mark::Minor).len(), 13);
    let meters = [-10.0, -5.0, 0.0, 5.0, 10.0];
    assert_eq!(all(SMALL, Scale::MetersASecond, Mark::Label), meters);
    assert_eq!(all(SMALL, Scale::MetersASecond, Mark::Minor).len(), 9);
}

#[test]
fn the_pitch_scale_has_its_closest_marks_near_the_horizon_in_both() {
    let pitch = |table, mark| marks(table, Scale::Pitch, mark, 15.0, 30.0);
    assert_eq!(pitch(SMALL, Mark::Label), [20.0, 30.0]);
    // Those each five degrees, and then those each two and a half, which end at twenty.
    assert_eq!(
        pitch(SMALL, Mark::Minor),
        [15.0, 20.0, 25.0, 30.0, 15.0, 17.5, 20.0]
    );
    assert_eq!(pitch(LARGE, Mark::Label), [15.0, 20.0, 25.0, 30.0]);
    assert_eq!(pitch(LARGE, Mark::Minor), [15.0, 17.5, 20.0]);
}

#[test]
fn roll_compass_and_turn_are_the_same_in_both() {
    for table in [SMALL, LARGE] {
        let all = |of, mark| marks(table, of, mark, -180.0, 180.0);
        assert_eq!(
            all(Scale::Roll, Mark::Major),
            [-60.0, -30.0, 0.0, 30.0, 60.0]
        );
        assert_eq!(
            all(Scale::Roll, Mark::Minor),
            [-45.0, 0.0, 45.0, -20.0, -10.0, 0.0, 10.0, 20.0]
        );
        let round = |mark| marks(table, Scale::Compass, mark, 0.0, 359.0).len();
        assert_eq!(
            [Mark::Label, Mark::Major, Mark::Minor].map(round),
            [12, 36, 72]
        );
        assert_eq!(all(Scale::Turn, Mark::Major), [-18.0, -9.0, 0.0, 9.0, 18.0]);
    }
}
