// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Where a knob goes.

use super::Channels;

const COM: Channels = Channels::COM_25;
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
    for (channels, first, last, step) in [(COM, 118_000, 136_975, 25), (NAV, 108_000, 117_950, 50)]
    {
        for start in (first..=last).step_by(step) {
            for clicks in [i8::MIN, -41, -3, 7, 40, i8::MAX] {
                for turn in [Channels::coarse, Channels::fine] {
                    let single = (0..clicks.unsigned_abs())
                        .fold(start, |khz, _| turn(channels, khz, clicks.signum()));
                    let whole = turn(channels, start, clicks);
                    assert_eq!(whole, single, "{clicks} from {start}");
                    assert!((first..=last).contains(&whole));
                    assert_eq!((whole - first) as usize % step, 0);
                }
            }
        }
    }
}

/// What a radio never tells does no harm either.
#[test]
fn a_frequency_of_no_radio_comes_to_a_channel() {
    for khz in [0, 1, 5_000, u32::MAX] {
        for clicks in [i8::MIN, 0, i8::MAX] {
            assert!((118_000..=136_975).contains(&COM.fine(khz, clicks)));
            assert!((118_000..=136_975).contains(&COM.coarse(khz, clicks)));
        }
    }
}
