// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! From the texels of X-Plane's screen to the pixels of the picture on it.

use cockpit_link::FromCockpit;

/// The same finger or wheel on the picture of `size` pixels that lies over a screen of so many
/// `texels`. Anything else stays as it is.
#[must_use]
pub fn on_picture(said: FromCockpit, texels: [u16; 2], size: [u16; 2]) -> FromCockpit {
    let [across, down] = texels.map(|side| f32::from(side.max(1)));
    let [width, height] = size.map(f32::from);
    let moved = |[x, y]: [f32; 2]| [x * width / across, y * height / down];
    match said {
        FromCockpit::Touch { finger, phase, at } => FromCockpit::Touch {
            finger,
            phase,
            at: moved(at),
        },
        FromCockpit::Wheel { at, rows } => FromCockpit::Wheel {
            at: moved(at),
            rows,
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use cockpit_link::Phase;

    use super::*;

    #[test]
    fn a_place_on_the_screen_is_the_same_place_on_the_picture() {
        let touch = |at| FromCockpit::Touch {
            finger: 0,
            phase: Phase::Down,
            at,
        };
        let wheel = |at| FromCockpit::Wheel { at, rows: 2.0 };
        let moved = |said| on_picture(said, [1_000, 500], [2_000, 250]);
        assert_eq!(moved(touch([10.5, 40.0])), touch([21.0, 20.0]));
        assert_eq!(moved(wheel([1_000.0, 500.0])), wheel([2_000.0, 250.0]));
        assert_eq!(moved(FromCockpit::Here), FromCockpit::Here);
    }
}
