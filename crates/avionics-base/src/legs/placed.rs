// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! An aircraft that is no longer where its line has been followed to: a simulator has put it
//! elsewhere, or it was not looked at for a while.

use crate::earth::{LatLon, wrap_180};

use super::{Flown, Leg, Moving, Pair, Path, Row, Segment};

/// An aircraft whose track is no farther off a line than this flies along it, degrees.
const ALONG_DEG: f64 = 45.0;

impl Flown {
    /// Whether the aircraft is where no flight along the piece that is flown brings it: farther
    /// off that piece than a turn is wide, or behind the place where it began, both by more than
    /// [`Moving::near_nm`]. The leg is then to be taken up anew: see [`Self::find`].
    ///
    /// Only a turn and the way onto a line are left like that. The line of the leg itself is the
    /// one to follow from wherever the aircraft is.
    #[must_use]
    pub fn is_elsewhere(&self, pair: Pair<'_>, moving: &Moving) -> bool {
        let is_own = self.is_own_line(pair.leg, self.piece);
        let Some(piece) = self.piece().filter(|_| !is_own) else {
            return false;
        };
        let off_nm = off_nm(piece, moving.at);
        if off_nm <= moving.near_nm || self.come_to(pair, moving).is_some() {
            return false;
        }
        let begun = moving.at.about(piece.start(), piece.course_at(0.0));
        let wide_nm = 2.0 * moving.pace.radius_nm();
        begun.along_nm < -moving.near_nm || off_nm > wide_nm + moving.near_nm
    }

    /// Goes to the piece of `leg` the aircraft is beside, once the leg has been taken up from its
    /// beginning, wherever the aircraft is. Beside none it is the line of the leg itself.
    pub fn find(&mut self, leg: &Leg, moving: &Moving) {
        // The turn at the end begins only where the line has been flown up to it.
        let ahead = self.row().segments.len();
        let ahead = ahead.saturating_sub(usize::from(self.row().next.turning.is_some()));
        let pieces = self.row().segments.iter().take(ahead).enumerate();
        let beside = pieces
            .map(|(at, piece)| (at, off_nm(piece, moving.at)))
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .filter(|(_, off_nm)| *off_nm <= moving.near_nm);
        let own = || (0..ahead).find(|at| self.is_own_line(leg, *at));
        self.piece = beside.map(|(at, _)| at).or_else(own).unwrap_or(0);
    }

    /// Goes on from the leg `before`, which is over, where `leg` has just been taken up. Between
    /// two steps the aircraft can have flown past the beginning of this one as well.
    pub fn follow(&mut self, before: &Self, leg: &Leg, moving: &Moving) {
        self.seen = before.seen;
        let is_off = |piece| off_nm(piece, moving.at) > moving.near_nm;
        if self.has_gap(moving) && self.piece().is_some_and(is_off) {
            self.find(leg, moving);
        }
    }

    /// The piece behind the one that is flown that the aircraft has come to since the last step,
    /// after a long way on which it was not looked at. As many as there are where that is the
    /// next leg. None where it has not flown on, as far as can be told.
    pub(super) fn come_to(&self, pair: Pair<'_>, moving: &Moving) -> Option<usize> {
        let piece = self.piece()?;
        let was_before = |at| piece.locate(at).along_nm < piece.length_nm();
        if !self.has_gap(moving) || !self.seen.is_some_and(was_before) {
            return None;
        }
        let pieces = self.row().segments.iter().enumerate();
        let behind = pieces.skip(self.piece.wrapping_add(1));
        let behind = behind.filter_map(|(at, piece)| Some((at, along(piece, moving)?)));
        let next = self.onto_next_nm(pair.next, moving);
        let next = next.map(|off_nm| (self.row().segments.len(), off_nm));
        let nearest = behind
            .chain(next)
            .min_by(|(_, one), (_, other)| one.total_cmp(other))?;
        (nearest.1 < off_nm(piece, moving.at)).then_some(nearest.0)
    }

    /// How far the aircraft is off the way along the next leg, if it flies along that, nautical
    /// miles. Behind the last leg it goes straight on.
    fn onto_next_nm(&self, next: Option<&Leg>, moving: &Moving) -> Option<f64> {
        let begin = &self.row().next;
        if self.row().open || self.row().round.is_some() {
            return None;
        }
        let Some(next) = next else {
            let on = Segment::Line {
                from: begin.at,
                course_deg: begin.course_deg,
                length_nm: f64::INFINITY,
            };
            return along(&on, moving);
        };
        let row = Row::of(next, None, begin, &moving.pace).ok()??;
        let pieces = row.segments.iter();
        pieces
            .filter_map(|piece| along(piece, moving))
            .min_by(f64::total_cmp)
    }

    /// Whether the aircraft has come so far since the last step that it can have passed the end
    /// of a piece unseen, and a whole turn with it.
    fn has_gap(&self, moving: &Moving) -> bool {
        let far_nm = moving.near_nm / 2.0;
        self.seen
            .is_some_and(|seen| seen.distance_nm(moving.at) > far_nm)
    }

    /// Whether the piece `at` lies on the line of `leg` itself: it is neither a turn nor on the
    /// way onto that line.
    fn is_own_line(&self, leg: &Leg, at: usize) -> bool {
        let joining = self.row().joining;
        if joining.is_some_and(|joining| at < joining.pieces) {
            return false;
        }
        match (leg.path(), self.row().segments.get(at)) {
            (Path::Hold { .. } | Path::Reversal { .. }, _) | (_, None) => false,
            (Path::Arc { centre, .. }, Some(Segment::Arc { centre: about, .. })) => centre == about,
            (_, Some(piece)) => matches!(piece, Segment::Line { .. }),
        }
    }
}

fn is_along(course_deg: f64, moving: &Moving) -> bool {
    wrap_180(moving.track_deg - course_deg).abs() < ALONG_DEG
}

/// How far the aircraft is off `piece`, if it flies along it, nautical miles.
fn along(piece: &Segment, moving: &Moving) -> Option<f64> {
    let off_nm = off_nm(piece, moving.at);
    let course_deg = piece.locate(moving.at).course_deg;
    (off_nm <= moving.near_nm && is_along(course_deg, moving)).then_some(off_nm)
}

/// How far `at` is from `piece`, nautical miles.
fn off_nm(piece: &Segment, at: LatLon) -> f64 {
    let located = piece.locate(at);
    if (0.0..=piece.length_nm()).contains(&located.along_nm) {
        return located.across_nm.abs();
    }
    let ends = [piece.start(), piece.end()].map(|end| end.distance_nm(at));
    ends.into_iter().fold(f64::INFINITY, f64::min)
}
