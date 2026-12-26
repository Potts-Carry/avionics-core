// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether the ground ahead is all there in its picture.

use std::time::Duration;

use sim_glass::ConformalView;
use sim_maplibre::maplibre::coords::{WorldTileCoords, ZoomLevel};

/// Pictures with nothing awaited it takes, one after the other, until the ground counts as
/// whole.
const WHOLE_PICTURES: u32 = 10;
/// The time they must span at least. The engine puts part of its work off to later pictures,
/// and waits a second before it first asks again for a tile it was refused, without a word of
/// either: a few such pictures in a row prove nothing.
const WHOLE_FOR: Duration = Duration::from_secs(2);
/// After how long with the heights ahead the ground counts as whole though something is still
/// awaited. In flight something always is, and the engine can go on waiting for tiles nobody
/// needs any more. With the time the heights take to come it stays within half a minute.
const PATIENCE: Duration = Duration::from_secs(20);
/// How long the ground stays whole without heights ahead.
const LACKS_FOR: Duration = Duration::from_secs(2);
/// For how many tiles heights are looked for after one picture: looking takes time, and must
/// not hold a picture up.
const LOOKS_AT_ONCE: usize = 2;
/// Where pictures come no faster than this, all of them are looked at after each.
const SLOW: Duration = Duration::from_millis(250);
/// An aircraft that is farther than this from where it was a picture ago, metres, was put
/// there: a mile, as for the display.
const JUMP_M: f64 = 1_852.0;
/// How far ahead the heights of the ground must be there, metres: twice as far as the alerts
/// look at 180 knots. A hill beyond has little height in the picture.
const LOOKS_M: [f64; 4] = [1_500.0, 3_500.0, 5_500.0, 11_000.0];
/// The directions they are looked at in, as parts of the way from the nose to either edge of
/// the picture.
const LOOKS_ASIDE: [f64; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
/// Metres of a degree of latitude.
const DEGREE_M: f64 = 111_195.0;
/// Zoom of the tiles from which on heights show the ground: two of them are three hundred
/// metres apart at most. A hill can hide between those of coarser ones.
const FINE_ENOUGH: u8 = 9;
/// Zoom of the tiles the heights are asked for by. Those of coarser tiles answer for them,
/// but not those of finer ones, and no source of heights has any.
const FINEST: u8 = 15;

/// A latitude and longitude, degrees.
pub(crate) type Place = [f64; 2];

/// How the ground ahead is known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    /// Heights ahead are missing.
    #[default]
    Unknown,
    /// The heights are there; the picture may still lack something.
    Coming {
        since: Duration,
        /// Pictures so far.
        pictures: u32,
        /// Those with nothing awaited, up to the last, and when they began.
        quiet: Option<(Duration, u32)>,
    },
    Whole {
        /// When heights ahead began to be missing.
        lacks_since: Option<Duration>,
    },
}

/// What the pictures of one map have shown of the ground.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ground {
    state: State,
    /// Where the last picture was drawn from, and when.
    from: Option<(Place, Duration)>,
    /// For how many tiles in a row the heights were there.
    found: usize,
}

impl Ground {
    /// Whether the ground was whole in the last picture.
    pub(crate) const fn is_whole(&self) -> bool {
        matches!(self.state, State::Whole { .. })
    }

    /// Whether what is seen of the ground from `place` is whole.
    pub(crate) fn is_whole_from(&self, place: Place) -> bool {
        self.is_whole() && self.is_near(place)
    }

    fn is_near(&self, place: Place) -> bool {
        self.from
            .is_some_and(|(from, _)| apart_m(from, place) < JUMP_M)
    }

    /// Takes in a picture drawn from `place` at `now`, for which something was still awaited
    /// or not. The heights must be there for all of `tiles`, and `is_there` looks for one.
    #[must_use]
    pub(crate) fn seen(
        self,
        (place, now): (Place, Duration),
        awaits: bool,
        tiles: &[WorldTileCoords],
        is_there: impl Fn(WorldTileCoords) -> bool,
    ) -> Self {
        let known = if self.is_near(place) {
            self
        } else {
            Self::default()
        };
        let quick = known
            .from
            .is_some_and(|(_, last)| now.abs_diff(last) < SLOW);
        let at_once = if quick { LOOKS_AT_ONCE } else { tiles.len() };
        let next = tiles.iter().cycle().skip(known.found % tiles.len().max(1));
        let lacks = next.take(at_once).any(|tile| !is_there(*tile));
        let found = if lacks {
            0
        } else {
            known.found.wrapping_add(at_once)
        };
        Self {
            state: known.state.after(now, awaits, found >= tiles.len()),
            from: Some((place, now)),
            found,
        }
    }
}

impl State {
    /// After a picture at `now`, for which something was still `awaited` or not, and whose
    /// `heights` ahead were there or not.
    fn after(self, now: Duration, awaited: bool, heights: bool) -> Self {
        match self {
            Self::Whole { .. } if heights => Self::Whole { lacks_since: None },
            Self::Whole { lacks_since } => {
                let since = lacks_since.unwrap_or(now);
                if now.saturating_sub(since) < LACKS_FOR {
                    Self::Whole {
                        lacks_since: Some(since),
                    }
                } else {
                    Self::Unknown
                }
            }
            Self::Unknown | Self::Coming { .. } if !heights => Self::Unknown,
            Self::Unknown => Self::coming(now, now, 0, None, awaited),
            Self::Coming {
                since,
                pictures,
                quiet,
            } => Self::coming(now, since, pictures, quiet, awaited),
        }
    }

    /// With one picture more, whose heights were there.
    fn coming(
        now: Duration,
        since: Duration,
        pictures: u32,
        quiet: Option<(Duration, u32)>,
        awaited: bool,
    ) -> Self {
        let pictures = pictures.wrapping_add(1);
        let quiet = (!awaited).then(|| {
            let (since, pictures) = quiet.unwrap_or((now, 0));
            (since, pictures.wrapping_add(1))
        });
        let lasted = |(since, pictures): (Duration, u32), for_: Duration| {
            pictures >= WHOLE_PICTURES && now.saturating_sub(since) >= for_
        };
        if quiet.is_some_and(|quiet| lasted(quiet, WHOLE_FOR))
            || lasted((since, pictures), PATIENCE)
        {
            return Self::Whole { lacks_since: None };
        }
        Self::Coming {
            since,
            pictures,
            quiet,
        }
    }
}

/// The tiles whose heights must be there for a picture of `view` that is `width` pixels wide:
/// under the aircraft and ahead of it, from edge to edge.
pub(crate) fn looked_at(view: &ConformalView, width: f64) -> Vec<WorldTileCoords> {
    let here = [view.lat_deg, view.lon_deg];
    let focal = view.pixels_per_degree * 1.0_f64.to_degrees();
    let [nose, _] = view.boresight;
    let ahead = LOOKS_M.into_iter().flat_map(|metres| {
        LOOKS_ASIDE.map(|part| {
            let room = if part < 0.0 { nose } else { width - nose };
            let right = part * (room / focal).atan().to_degrees();
            moved(here, view.heading_true_deg + right, metres)
        })
    });
    std::iter::once(here).chain(ahead).map(tile_at).collect()
}

/// Whether heights that came from the tile `of` show the ground, where the finest tiles of
/// the source have the zoom `finest`. Those of coarser tiles stand in for what has not come or
/// is not to be had, and in the end that of the whole world, which is there before any other
/// and has all of it at the sea.
pub(crate) fn is_ground(of: WorldTileCoords, finest: u8) -> bool {
    u8::from(of.z) >= FINE_ENOUGH.min(finest)
}

/// The tile a place is on.
fn tile_at([lat, lon]: Place) -> WorldTileCoords {
    let tiles = f64::from(FINEST).exp2();
    let south = 0.5 - lat.to_radians().tan().asinh() / std::f64::consts::TAU;
    let east = (lon + 180.0).rem_euclid(360.0) / 360.0;
    let [x, y] = [east, south].map(|part| (part * tiles).floor().clamp(0.0, tiles - 1.0) as i32);
    WorldTileCoords {
        x,
        y,
        z: ZoomLevel::from(FINEST),
    }
}

/// Metres of a degree of longitude at latitude `lat_deg`, never none at all.
fn degree_east_m(lat_deg: f64) -> f64 {
    DEGREE_M * lat_deg.to_radians().cos().max(0.01)
}

/// The place `metres` from another in the true direction `deg`.
fn moved([lat, lon]: Place, deg: f64, metres: f64) -> Place {
    let (east, north) = deg.to_radians().sin_cos();
    [
        lat + metres * north / DEGREE_M,
        lon + metres * east / degree_east_m(lat),
    ]
}

/// Metres between two places not far from each other.
fn apart_m([lat, lon]: Place, [other_lat, other_lon]: Place) -> f64 {
    let east = (other_lon - lon + 180.0).rem_euclid(360.0) - 180.0;
    (east * degree_east_m(lat)).hypot((other_lat - lat) * DEGREE_M)
}

#[cfg(test)]
mod tests;
