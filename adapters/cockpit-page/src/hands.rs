// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the hands on the pages do, and what they hold.

use cockpit_link::{Control, FromCockpit, Hand, Movement, Phase, Place};
use cockpit_screen::Heard;

/// So much is kept for a deck that does not ask for it. A press that finds no room is not taken; an
/// end of one always is.
const MOST_WAITING: usize = 1_024;
/// The most that a page turns at once: detents of a knob, or rows of a wheel.
const MOST_TURNED: i16 = 100;
/// The fingers of one page.
pub(crate) const FINGERS: u8 = 10;
/// The number of the first finger of the first page. A cockpit counts its own from 0.
const FIRST_FINGER: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Control(Place, Control),
    Finger { finger: u8, at: [f32; 2] },
}

/// What was done on all pages, and what is held on each. A page is known by its seat.
#[derive(Debug, Default)]
pub(crate) struct Hands {
    held: Vec<(u8, Place, Held)>,
    heard: Vec<Heard>,
}

impl Hands {
    pub(crate) fn take(&mut self) -> Vec<Heard> {
        std::mem::take(&mut self.heard)
    }

    fn has_room(&self) -> bool {
        self.heard.len() < MOST_WAITING
    }

    fn say(&mut self, display: Place, said: FromCockpit) {
        self.heard.push(Heard::Said(display, said));
    }

    /// A hand on a control, on the page of `display`.
    pub(crate) fn hand(&mut self, seat: u8, display: Place, hand: Hand) {
        let what = Held::Control(hand.place, hand.control);
        let own = self
            .held
            .iter()
            .position(|(by, _, held)| *by == seat && *held == what);
        let by_others = |hands: &Self| hands.held.iter().any(|(_, _, held)| *held == what);
        match (hand.movement, own) {
            (Movement::Press | Movement::Tilt(_), None) if self.has_room() => {
                // Two hands on one key press it once, and it stays down until both are gone.
                let is_down = by_others(self);
                self.held.push((seat, display, what));
                if !is_down {
                    self.say(display, FromCockpit::Hand(hand));
                }
            }
            (Movement::Release, Some(own)) => {
                self.held.swap_remove(own);
                if !by_others(self) {
                    self.say(display, FromCockpit::Hand(hand));
                }
            }
            (Movement::Held, Some(_)) if self.has_room() => {
                self.say(display, FromCockpit::Hand(hand));
            }
            (Movement::Turn(by), _) if by != 0 && self.has_room() => {
                let movement = Movement::Turn(by.clamp(-MOST_TURNED, MOST_TURNED));
                self.say(display, FromCockpit::Hand(Hand { movement, ..hand }));
            }
            _ => {}
        }
    }

    /// A finger on the picture of `display`, which has so many pixels. One that has left the picture
    /// while it touches is at its edge.
    pub(crate) fn touch(
        &mut self,
        seat: u8,
        (display, size): (Place, [u16; 2]),
        (finger, phase, at): (u8, Phase, [f32; 2]),
    ) {
        if finger >= FINGERS {
            return;
        }
        let at = inside(at, size);
        // There are few seats, so the number stays below 256.
        let number = seat
            .saturating_mul(FINGERS)
            .saturating_add(FIRST_FINGER)
            .saturating_add(finger);
        let own = self.held.iter().position(|(by, _, held)| {
            *by == seat && matches!(held, Held::Finger { finger, .. } if *finger == number)
        });
        let what = Held::Finger { finger: number, at };
        match (phase, own) {
            (Phase::Down, None) if self.has_room() => self.held.push((seat, display, what)),
            (Phase::Moved, Some(own)) if self.has_room() => {
                if let Some((_, _, held)) = self.held.get_mut(own) {
                    *held = what;
                }
            }
            (Phase::Up | Phase::Cancelled, Some(own)) => {
                self.held.swap_remove(own);
            }
            _ => return,
        }
        let finger = number;
        self.say(display, FromCockpit::Touch { finger, phase, at });
    }

    /// The wheel of a mouse over the picture of `display`.
    pub(crate) fn wheel(&mut self, (display, size): (Place, [u16; 2]), at: [f32; 2], rows: f32) {
        if self.has_room() {
            let at = inside(at, size);
            let most = f32::from(MOST_TURNED);
            let rows = rows.clamp(-most, most);
            self.say(display, FromCockpit::Wheel { at, rows });
        }
    }

    /// Lets go of all that is held on the page at `seat`: a key is released, and a finger is gone
    /// without having meant anything. Says whether there was anything.
    pub(crate) fn let_go(&mut self, seat: u8) -> bool {
        let before = self.heard.len();
        while let Some(own) = self.held.iter().position(|(by, _, _)| *by == seat) {
            let (_, display, held) = self.held.swap_remove(own);
            match held {
                Held::Finger { finger, at } => {
                    let phase = Phase::Cancelled;
                    self.say(display, FromCockpit::Touch { finger, phase, at });
                }
                Held::Control(place, control) => {
                    if !self.held.iter().any(|(_, _, other)| *other == held) {
                        let movement = Movement::Release;
                        let hand = Hand {
                            place,
                            control,
                            movement,
                        };
                        self.say(display, FromCockpit::Hand(hand));
                    }
                }
            }
        }
        self.heard.len() > before
    }
}

/// The nearest place in a picture of this size.
fn inside(at: [f32; 2], size: [u16; 2]) -> [f32; 2] {
    let [across, down] = at;
    let [width, height] = size.map(f32::from);
    [across.clamp(0.0, width), down.clamp(0.0, height)]
}

#[cfg(test)]
mod tests;
