// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! All orders in which two decks can look and write, with small numbers.
//!
//! Time goes in steps of [`LONGEST_GAP`]. In each of them, in any order and as often as they like:
//! either deck looks or stands still, wants the cockpit or not, what was written comes at once or
//! up to a step later and in another order, and a new flight wipes the variable.

use std::collections::{HashMap, HashSet};

use super::*;

/// Fewer beats and less waiting than agreed, so that all states can be gone through. What holds
/// with less waiting holds with more.
const BEATS: u8 = 3;
const FREE: Duration = Duration::from_millis(1_500);
/// So many steps are [`ANEW_AFTER`], and it makes no difference how much longer a gap is.
const LONG: u8 = 3;
/// The most that is on its way at once. It is asserted that there is never more.
const ON_ITS_WAY: usize = 4;

/// All that a state goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Both {
    decks: [Holder; 2],
    /// The bits of the variable.
    says: u64,
    /// What was written and is not there yet, and whether that was in the step before.
    coming: [Option<(u64, bool)>; ON_ITS_WAY],
    /// How many steps ago each has looked.
    ago: [u8; 2],
    /// Who had it when he looked last.
    holds: [bool; 2],
}

impl Both {
    fn start() -> Self {
        let deck = |index| Holder::hurried(port(index), BEATS, FREE);
        Self {
            decks: [deck(0), deck(1)],
            says: 0.0_f64.to_bits(),
            coming: [None; ON_ITS_WAY],
            ago: [0; 2],
            holds: [false; 2],
        }
    }

    /// `index` looks and writes.
    fn look(mut self, index: usize, wants: bool) -> Self {
        let does = self.decks[index].step(Seen {
            passed: LONGEST_GAP * u32::from(self.ago[index]),
            says: Some(f64::from_bits(self.says)),
            wants,
        });
        self.ago[index] = 0;
        self.holds[index] = does.holds;
        if let Some(writes) = does.writes {
            let place = self.coming.iter().position(Option::is_none);
            self.coming[place.expect("more is on its way")] = Some((writes.to_bits(), false));
            self.coming.sort_unstable();
        }
        self
    }

    /// One thing that was written is there.
    fn lands(mut self, index: usize) -> Option<Self> {
        let (writes, _) = self.coming[index].take()?;
        self.says = writes;
        self.coming.sort_unstable();
        Some(self)
    }

    /// Time goes on, once all is there that was written in the step before.
    fn later(mut self) -> Option<Self> {
        for (_, is_late) in self.coming.iter_mut().flatten() {
            if *is_late {
                return None;
            }
            *is_late = true;
        }
        self.coming.sort_unstable();
        self.ago = self.ago.map(|ago| (ago + 1).min(LONG));
        Some(self)
    }

    /// All that can come next.
    fn nexts(self) -> Vec<Self> {
        let mut nexts: Vec<Self> = (0..ON_ITS_WAY).filter_map(|at| self.lands(at)).collect();
        nexts.extend(self.later());
        for index in [0, 1] {
            // To look twice in a moment shows nothing new.
            if self.ago[index] > 0 {
                nexts.extend([true, false].map(|wants| self.look(index, wants)));
            }
        }
        nexts.push(Self {
            says: 0.0_f64.to_bits(),
            ..self
        });
        nexts
    }

    /// A step of calm: both look, and what was written comes in its order.
    fn calm(self, wants: [bool; 2]) -> Self {
        let mut both = self;
        while let Some(at) = both.coming.iter().position(Option::is_some) {
            both = both.lands(at).unwrap();
        }
        let both = both.later().unwrap();
        both.look(0, wants[0]).look(1, wants[1])
    }
}

/// Every state that there is a way to.
fn all() -> HashSet<Both> {
    let mut known = HashSet::from([Both::start()]);
    let mut open = vec![Both::start()];
    while let Some(both) = open.pop() {
        // Who does not look does nothing either. Whoever comes back finds out at his first look.
        let both_act = both.holds == [true; 2] && both.ago == [0; 2];
        assert!(!both_act, "{both:?}");
        for next in both.nexts() {
            if known.insert(next) {
                open.push(next);
            }
        }
    }
    known
}

/// Steps of calm after which it is as it stays, which is five seconds.
const CALM: u32 = 20;

/// How many steps of calm it takes from `both` until exactly the right number has it for good.
fn settles(both: Both, wants: [bool; 2], known: &mut HashMap<Both, u32>) -> u32 {
    let right = usize::from(wants != [false; 2]);
    let mut way = Vec::new();
    let mut now = both;
    // Until it comes to a state that was seen, here or before.
    while !known.contains_key(&now) && !way.contains(&now) {
        way.push(now);
        now = now.calm(wants);
    }
    let is_right = |both: &Both| both.holds.iter().filter(|holds| **holds).count() == right;
    let after = known.get(&now).copied().unwrap_or_else(|| {
        let from = way.iter().position(|seen| *seen == now).unwrap();
        // It goes round here for ever.
        let round = way.split_off(from);
        assert!(round.iter().all(is_right), "never settles: {now:?}");
        known.extend(round.into_iter().map(|both| (both, 0)));
        0
    });
    let mut steps = after;
    for both in way.into_iter().rev() {
        steps = if steps == 0 && is_right(&both) {
            0
        } else {
            steps + 1
        };
        known.insert(both, steps);
    }
    steps
}

#[test]
fn two_never_act_in_one_step_and_calm_leaves_one() {
    let all = all();
    for holds in [[true, false], [false, true]] {
        assert!(all.iter().any(|both| both.holds == holds));
    }
    let mut longest = 0;
    for wants in [[true; 2], [true, false], [false, true], [false; 2]] {
        let mut known = HashMap::new();
        for both in &all {
            longest = longest.max(settles(*both, wants, &mut known));
        }
    }
    // So many there were; far fewer would mean that something cannot happen any more.
    assert!(all.len() > 500_000, "{} states", all.len());
    assert!(longest <= CALM, "{longest}");
}
