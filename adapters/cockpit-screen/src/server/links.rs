// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which cockpit has the link of which place.

use std::collections::BTreeMap;
use std::sync::Arc;

use cockpit_link::{CockpitGreeting, Place, Reason};

use super::viewer::Viewer;

#[derive(Debug)]
struct Link {
    number: u32,
    /// Which call it was of all that came.
    call: u64,
    greeting: CockpitGreeting,
    viewer: Arc<Viewer>,
}

/// The links there are, one for a place.
#[derive(Debug, Default)]
pub(super) struct Links {
    last: u32,
    places: BTreeMap<Place, Link>,
    /// Who was refused last and why, since the last link came or went.
    refused: Option<(CockpitGreeting, Reason)>,
}

impl Links {
    /// Gives the place of `greeting` to `viewer`: the number of the new link, and the viewer that
    /// had the place before.
    ///
    /// Of two calls the later one has the place, whichever is attended to first. A screen that is not
    /// answered gives up its call before it makes another, so a screen that is alone can never lose
    /// its place to a call that nobody holds any more.
    ///
    /// A run that is not known is let in, since nothing says that it is another. A link that has
    /// ended is not here any more, so whoever is here still speaks.
    pub(super) fn add(
        &mut self,
        greeting: &CockpitGreeting,
        call: u64,
        viewer: &Arc<Viewer>,
    ) -> Result<(u32, Option<Arc<Viewer>>), Reason> {
        let mut runs = self.places.values().filter_map(|link| link.greeting.run);
        if greeting
            .run
            .is_some_and(|run| runs.any(|other| other != run))
        {
            return Err(Reason::OtherRun);
        }
        let there = self.places.get(&greeting.place);
        if there.is_some_and(|there| there.call > call) {
            return Err(Reason::Replaced);
        }
        self.last = self.last.wrapping_add(1);
        self.refused = None;
        let link = Link {
            number: self.last,
            call,
            greeting: greeting.clone(),
            viewer: Arc::clone(viewer),
        };
        let before = self.places.insert(greeting.place, link);
        Ok((self.last, before.map(|link| link.viewer)))
    }

    /// Ends the link `number` of `place`; `false` if a newer one has the place.
    pub(super) fn remove(&mut self, place: Place, number: u32) -> bool {
        let is_here = self.has(place, number);
        if is_here {
            self.places.remove(&place);
            self.refused = None;
        }
        is_here
    }

    /// Whether `place` still has the link `number`.
    pub(super) fn has(&self, place: Place, number: u32) -> bool {
        self.at(place).is_some_and(|(there, _)| there == number)
    }

    /// The number and the viewer of the link of `place`.
    pub(super) fn at(&self, place: Place) -> Option<(u32, &Arc<Viewer>)> {
        self.places
            .get(&place)
            .map(|link| (link.number, &link.viewer))
    }

    /// Everybody.
    pub(super) fn all(&self) -> Vec<Arc<Viewer>> {
        let viewers = self.places.values().map(|link| &link.viewer);
        viewers.cloned().collect()
    }

    /// Notes that somebody was refused; `false` if that is no news, since a cockpit calls again
    /// and again.
    pub(super) fn refuse(&mut self, greeting: &CockpitGreeting, reason: Reason) -> bool {
        let refused = Some((greeting.clone(), reason));
        let is_news = self.refused != refused;
        self.refused = refused;
        is_news
    }
}
