// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Where a knob goes.

use super::Channels;

const COM: Channels = Channels::COM_25;
const NARROW: Channels = Channels::COM_833;
const NAV: Channels = Channels::NAV;

#[test]
fn each_ring_goes_round_for_itself() {
    assert_eq!(COM.fine(121_500, 1), 121_525);
    assert_eq!(COM.fine(121_500, -1), 121_475);
    assert_eq!(COM.fine(121_975, 1), 121_000);
    assert_eq!(COM.fine(121_000, -1), 121_975);
    assert_eq!(COM.coarse(121_525, -2), 119_525);
    assert_eq!(COM.coarse(136_975, 1), 118_975);
    assert_eq!(COM.coarse(118_025, -1), 136_025);
    assert_eq!(NAV.fine(117_950, 1), 117_000);
    assert_eq!(NAV.coarse(117_950, 1), 108_950);
    assert_eq!(NAV.coarse(108_100, -1), 117_100);
}

#[test]
fn from_between_two_channels_it_goes_to_the_next_on_its_way() {
    assert_eq!(COM.fine(118_005, 1), 118_025);
    assert_eq!(COM.fine(118_005, -1), 118_000);
    assert_eq!(COM.fine(118_005, 2), 118_050);
    assert_eq!(COM.fine(118_990, 1), 118_000);
    assert_eq!(COM.fine(118_990, -1), 118_975);
    assert_eq!(COM.coarse(136_990, 1), 118_975);
}

/// One turn of so many clicks is as many turns of one, and all of them end on a channel.
#[test]
fn clicks_add_up() {
    for (channels, first, last, step) in [
        (COM, 118_000, 136_975, 25),
        (NARROW, 118_000, 136_990, 25),
        (NAV, 108_000, 117_950, 50),
    ] {
        for start in (first..=last).step_by(step) {
            for clicks in [i8::MIN, -41, -3, 7, 40, i8::MAX] {
                for turn in [Channels::coarse, Channels::fine] {
                    let single = (0..clicks.unsigned_abs())
                        .fold(start, |khz, _| turn(channels, khz, clicks.signum()));
                    let whole = turn(channels, start, clicks);
                    assert_eq!(whole, single, "{clicks} from {start}");
                    assert!((first..=last).contains(&whole));
                    let beyond = (whole - first) as usize % step;
                    let is_a_name =
                        beyond == 0 || channels == NARROW && [5, 10, 15].contains(&beyond);
                    assert!(is_a_name, "{whole}");
                }
            }
        }
    }
}

/// Of five names in 25 kHz the last does not exist: 118.020 is no channel, and 118.025 has the wide one.
#[test]
fn the_narrow_channels_have_four_names_in_25_khz() {
    let mut names = [118_000; 160];
    for at in 1..names.len() {
        let before = names[at - 1];
        names[at] = NARROW.fine(before, 1);
        assert!(names[at] > before, "{} comes after {before}", names[at]);
        assert_eq!(NARROW.fine(names[at], -1), before);
    }
    assert_eq!(NARROW.fine(names[159], 1), 118_000);
    let first = [
        118_000, 118_005, 118_010, 118_015, 118_025, 118_030, 118_035, 118_040, 118_050,
    ];
    assert!(names.starts_with(&first));
    assert!(names.ends_with(&[118_975, 118_980, 118_985, 118_990]));
    // Over 19 megahertz these are the 3040 channels, and the 760 wide ones are among them.
    assert_eq!(names.len() * 19, 3_040);
    assert!(
        (118_000..119_000)
            .step_by(25)
            .all(|wide| names.contains(&wide))
    );
}

#[test]
fn the_narrow_channels_go_round_as_the_wide_ones_do() {
    assert_eq!(NARROW.fine(136_990, 1), 136_000);
    assert_eq!(NARROW.fine(118_000, -1), 118_990);
    assert_eq!(NARROW.coarse(136_990, 1), 118_990);
    assert_eq!(NARROW.coarse(121_505, -1), 120_505);
    // What is no name goes to the next on its way.
    assert_eq!(NARROW.fine(118_020, 1), 118_025);
    assert_eq!(NARROW.fine(118_020, -1), 118_015);
    assert_eq!(NARROW.fine(118_008, 1), 118_010);
    assert_eq!(NARROW.fine(118_008, -1), 118_005);
    assert_eq!(NARROW.coarse(118_020, 1), 119_015);
}

/// What a radio never tells does no harm either.
#[test]
fn a_frequency_of_no_radio_comes_to_a_channel() {
    for khz in [0, 1, 5_000, u32::MAX] {
        for clicks in [i8::MIN, 0, i8::MAX] {
            assert!((118_000..=136_975).contains(&COM.fine(khz, clicks)));
            assert!((118_000..=136_975).contains(&COM.coarse(khz, clicks)));
            assert!((118_000..=136_990).contains(&NARROW.fine(khz, clicks)));
            assert!((118_000..=136_990).contains(&NARROW.coarse(khz, clicks)));
        }
    }
}

/// By the names of all channels, written out anew.
#[test]
fn it_knows_its_channels_by_their_names() {
    for (channels, whole, ends) in [
        (COM, 118_000..137_000, &[0, 25][..]),
        (
            NARROW,
            118_000..137_000,
            &[0, 5, 10, 15, 25, 30, 35, 40][..],
        ),
        (NAV, 108_000..118_000, &[0][..]),
    ] {
        for khz in 0..200_000 {
            let expected = whole.contains(&khz) && ends.contains(&(khz % 50));
            assert_eq!(channels.has(khz), expected, "{khz}");
        }
        assert!(!channels.has(u32::MAX));
    }
}
