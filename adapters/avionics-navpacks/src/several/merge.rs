// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How the answers of several databases become one.

use alloc::vec::{self, Vec};
use core::cmp::Ordering;
use core::ops::ControlFlow;

use avionics_base::earth::LatLon;
use avionics_base::memory::Ident;
use avionics_base::navdata::{Count, Ended, Found, NavDb, NavDbError, NavPoint, PointKind};

use super::Shared;

type Parts = [Result<Shared, NavDbError>];

/// How far apart two databases may put the same point, nautical miles. Basis: assumed; the
/// reference points of a large airport can differ by a mile.
const SAME_NM: f64 = 2.0;

/// Those that are there.
pub(super) fn present(parts: &Parts) -> impl Iterator<Item = &dyn NavDb> {
    let parts = parts.iter().filter_map(|part| part.as_ref().ok());
    parts.map(|part| &**part as &dyn NavDb)
}

/// How much an error says of the whole. That one database has nothing of the kind, or did not
/// give the number of an airspace, says the least.
const fn weight(error: NavDbError) -> u8 {
    match error {
        NavDbError::Missing => 0,
        NavDbError::OtherEdition => 1,
        NavDbError::NotCovered => 2,
        NavDbError::TooLong => 3,
        NavDbError::Unreadable => 4,
    }
}

/// The errors of several databases.
#[derive(Default)]
struct Errors {
    worst: Option<NavDbError>,
    /// One may know what was asked, and did not say it.
    is_open: bool,
}

impl Errors {
    /// Those of the databases that are not there.
    fn of(parts: &Parts) -> Self {
        let mut errors = Self::default();
        for error in parts.iter().filter_map(|part| part.as_ref().err()) {
            errors.hear(*error);
            errors.is_open = true;
        }
        errors
    }

    fn hear(&mut self, error: NavDbError) {
        let is_other = matches!(error, NavDbError::Missing | NavDbError::OtherEdition);
        self.is_open |= !is_other;
        if self.worst.is_none_or(|worst| weight(worst) < weight(error)) {
            self.worst = Some(error);
        }
    }

    fn worst(&self) -> NavDbError {
        self.worst.unwrap_or(NavDbError::Missing)
    }
}

/// How the searches of several databases went.
struct Searches {
    errors: Errors,
    has_answer: bool,
    /// What those that answered have left out or do not cover.
    count: Count,
}

impl Searches {
    fn of(parts: &Parts) -> Self {
        Self {
            errors: Errors::of(parts),
            has_answer: false,
            count: Count::of(0),
        }
    }

    fn hear(&mut self, answer: Result<Found, NavDbError>) {
        match answer {
            Ok(found) => {
                self.has_answer = true;
                self.count.after(found);
            }
            Err(error) => self.errors.hear(error),
        }
    }

    /// The whole search, which `ended` so.
    fn found(mut self, ended: Ended) -> Result<Found, NavDbError> {
        if !self.has_answer {
            return Err(self.errors.worst());
        }
        if self.errors.is_open {
            self.count.uncovered();
        }
        if self.errors.worst == Some(NavDbError::Unreadable) {
            self.count.leave_out();
        }
        Ok(Found {
            ended,
            ..self.count.found()
        })
    }
}

/// The points that databases have given so far, by identifier and kind.
#[derive(Default)]
struct Known(Vec<(Ident, PointKind, LatLon)>);

impl Known {
    fn has(&self, point: &NavPoint) -> bool {
        let key = (&point.ident, point.kind);
        let before = self
            .0
            .partition_point(|(ident, kind, _)| (ident, *kind) < key);
        let mut alike = self.0.iter().skip(before);
        alike
            .by_ref()
            .take_while(|(ident, kind, _)| (ident, *kind) == key)
            .any(|(.., at)| at.distance_nm(point.at) < SAME_NM)
    }

    fn learn<'a>(&mut self, points: impl Iterator<Item = &'a NavPoint>) {
        let points = points.map(|point| (point.ident, point.kind, point.at));
        self.0.extend(points);
        self.0
            .sort_by(|one, other| (&one.0, one.1).cmp(&(&other.0, other.1)));
    }
}

/// Gives up to `most` of what `ask` finds in all, in `order`, which each of them keeps already.
/// What an earlier one has is not given again.
pub(super) fn in_order<T: Clone>(
    parts: &Parts,
    most: usize,
    ask: impl Fn(&dyn NavDb, usize, &mut dyn FnMut(&T) -> ControlFlow<()>) -> Result<Found, NavDbError>,
    point: impl Fn(&T) -> &NavPoint,
    order: impl Fn(&NavPoint, &NavPoint) -> Ordering,
    each: &mut dyn FnMut(&T) -> ControlFlow<()>,
) -> Result<Found, NavDbError> {
    let mut searches = Searches::of(parts);
    let mut known = Known::default();
    let mut lists: Vec<vec::IntoIter<T>> = Vec::new();
    for part in present(parts) {
        let mut list = Vec::new();
        // One more than is given, to know whether there is more.
        searches.hear(ask(part, most.saturating_add(1), &mut |found| {
            if !known.has(point(found)) {
                list.push(found.clone());
            }
            ControlFlow::Continue(())
        }));
        known.learn(list.iter().map(&point));
        lists.push(list.into_iter());
    }
    let mut count = Count::of(most);
    let first = |one: &vec::IntoIter<T>, other: &vec::IntoIter<T>| match (
        one.as_slice().first(),
        other.as_slice().first(),
    ) {
        (Some(one), Some(other)) => order(point(one), point(other)),
        // One that is empty comes last.
        (one, other) => one.is_none().cmp(&other.is_none()),
    };
    // Of equals `min_by` takes the first.
    while let Some(next) = lists
        .iter_mut()
        .min_by(|one, other| first(one, other))
        .and_then(Iterator::next)
    {
        if count.give(|| each(&next)).is_break() {
            break;
        }
    }
    searches.found(count.found().ended)
}

/// Asks one after the other, and lets `ask` give what each has by the count that all share.
pub(super) fn in_turn(
    parts: &Parts,
    most: usize,
    mut ask: impl FnMut(&dyn NavDb, &mut Count) -> Result<Found, NavDbError>,
) -> Result<Found, NavDbError> {
    let mut searches = Searches::of(parts);
    let mut count = Count::of(most);
    for part in present(parts) {
        searches.hear(ask(part, &mut count));
        if count.found().ended != Ended::All {
            break;
        }
    }
    searches.found(count.found().ended)
}

/// What databases have given so far, by a key, one after the other.
pub(super) struct Given<K> {
    before: Vec<K>,
    now: Vec<K>,
}

impl<K> Default for Given<K> {
    fn default() -> Self {
        Self {
            before: Vec::new(),
            now: Vec::new(),
        }
    }
}

impl<K: PartialEq> Given<K> {
    /// The next database is asked.
    pub(super) fn go_on(&mut self) {
        self.before.append(&mut self.now);
    }

    /// Whether none of those before this one has given it. What one has twice is two things.
    pub(super) fn is_new(&mut self, key: K) -> bool {
        let is_new = !self.before.contains(&key);
        if is_new {
            self.now.push(key);
        }
        is_new
    }
}

/// Asks one after the other until one gives anything. `ask` says so.
pub(super) fn first_with_any(
    parts: &Parts,
    mut ask: impl FnMut(&dyn NavDb, &mut bool) -> Result<Found, NavDbError>,
) -> Result<Found, NavDbError> {
    let mut searches = Searches::of(parts);
    let mut ended = Ended::All;
    for part in present(parts) {
        let mut is_given = false;
        let answer = ask(part, &mut is_given);
        searches.hear(answer);
        ended = answer.map_or(Ended::All, |found| found.ended);
        if is_given || ended != Ended::All {
            break;
        }
    }
    searches.found(ended)
}

/// What the first that knows it answers. None only where none has failed.
pub(super) fn first<T>(
    parts: &Parts,
    mut ask: impl FnMut(&dyn NavDb) -> Result<Option<T>, NavDbError>,
) -> Result<Option<T>, NavDbError> {
    let mut errors = Errors::of(parts);
    let mut has_answer = false;
    for part in present(parts) {
        match ask(part) {
            Ok(Some(answer)) => return Ok(Some(answer)),
            Ok(None) => has_answer = true,
            Err(error) => errors.hear(error),
        }
    }
    if has_answer && !errors.is_open {
        Ok(None)
    } else {
        Err(errors.worst())
    }
}

/// Asks one after the other until one has it. `ask` says whether anything was given: after that
/// no other is asked, or a sequence would go on with the pieces of another.
pub(super) fn first_whole(
    parts: &Parts,
    mut ask: impl FnMut(&dyn NavDb, &mut bool) -> Result<bool, NavDbError>,
) -> Result<bool, NavDbError> {
    let found = first(parts, |part| {
        let mut is_given = false;
        let answer = ask(part, &mut is_given);
        if is_given {
            return Ok(Some(answer));
        }
        answer.map(|has_it| has_it.then_some(Ok(true)))
    })?;
    found.unwrap_or(Ok(false))
}

/// The nearer to `near` first.
pub(super) fn nearer(near: LatLon) -> impl Fn(&NavPoint, &NavPoint) -> Ordering {
    move |one, other| {
        let (one, other) = (one.at.distance_nm(near), other.at.distance_nm(near));
        one.total_cmp(&other)
    }
}

/// The more important on a map first: airports, then ranges, beacons and fixes, and of airports
/// those with a tower and a long runway.
pub(super) fn more_important(one: &NavPoint, other: &NavPoint) -> Ordering {
    let runway = |point: &NavPoint| point.longest_runway_ft.unwrap_or(0.0);
    let kind = one.kind.cmp(&other.kind);
    kind.then(other.towered.cmp(&one.towered))
        .then(runway(other).total_cmp(&runway(one)))
}
