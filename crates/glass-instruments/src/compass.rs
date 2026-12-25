// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The card of a compass, which turns, and the scale and the arc of the turn above it.

use avionics_scales::scales::{Mark, TooManyMarks};
use sim_glass::{Canvas, Point, Rgba8, Text, polar, pt};

use crate::Scales;

/// One turn, without its end, which is its beginning.
const ROUND: [f32; 2] = [0.0, 359.0];

/// The line of a tick that points away from the middle of a circle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    /// The radius at which it begins.
    pub from: f32,
    /// The radius at which it ends.
    pub to: f32,
    /// Its width.
    pub width: f32,
    /// Its colour.
    pub colour: Rgba8,
}

impl Tick {
    /// Draws it `angle` degrees from the top of the circle round `centre`.
    pub fn draw(&self, canvas: &mut Canvas<'_>, centre: Point, angle: f32) {
        let at = |radius: f32| polar(centre, radius, angle.to_radians());
        canvas.line(at(self.from), at(self.to), self.width, self.colour);
    }
}

/// The letters and figures of a card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letters {
    /// The radius on which their middles stand.
    pub radius: f32,
    /// How the figures look.
    pub style: Text,
    /// How the letters of the four cardinal points look.
    pub cardinal: Text,
    /// The colour of their edge.
    pub edge: Rgba8,
}

/// What turns with the heading. Its ticks and its letters are drawn apart, because a deck can have
/// something between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card<S> {
    /// Which of the scales it has.
    pub scale: S,
    /// Its middle.
    pub centre: Point,
    /// Its long ticks.
    pub major: Tick,
    /// Its short ticks.
    pub minor: Tick,
    /// Its letters.
    pub letters: Letters,
}

impl<S: Copy + Ord> Card<S> {
    /// Draws the ticks with `heading` at the top, or nothing when that is no number.
    pub fn draw_ticks(
        &self,
        canvas: &mut Canvas<'_>,
        scales: &Scales<S>,
        heading: f32,
    ) -> Result<(), TooManyMarks> {
        if !heading.is_finite() {
            return Ok(());
        }
        scales.ticks(self.scale, ROUND, |value, mark| {
            let tick = if mark == Mark::Major {
                self.major
            } else {
                self.minor
            };
            tick.draw(canvas, self.centre, value - heading);
        })
    }

    /// Draws the letters with `heading` at the top, or nothing when that is no number. Each turns with
    /// the card.
    pub fn draw_letters(
        &self,
        canvas: &mut Canvas<'_>,
        scales: &Scales<S>,
        heading: f32,
    ) -> Result<(), TooManyMarks> {
        if !heading.is_finite() {
            return Ok(());
        }
        let Letters {
            radius,
            style,
            cardinal,
            edge,
        } = self.letters;
        for marks in scales.of(self.scale, Mark::Label) {
            for value in marks.between(ROUND[0], ROUND[1])? {
                let Some(letters) = letters_of(value) else {
                    continue;
                };
                let style = if value % 90.0 == 0.0 { cardinal } else { style };
                let angle = (value - heading).to_radians();
                canvas.placed(polar(self.centre, radius, angle), angle, |canvas| {
                    canvas.edged_text(pt(0.0, 0.0), style, edge, &letters);
                });
            }
        }
        Ok(())
    }
}

/// How a card names a heading from 0 up to 360: by its letter, or in tens of degrees. Nothing else has a
/// name.
#[must_use]
pub fn letters_of(heading: f32) -> Option<String> {
    // What is no number is in no range.
    if !(0.0..360.0).contains(&heading) {
        return None;
    }
    Some(match heading as u16 {
        0 => "N".to_owned(),
        90 => "E".to_owned(),
        180 => "S".to_owned(),
        270 => "W".to_owned(),
        degrees => (degrees / 10).to_string(),
    })
}

/// A heading as it is read out: from 1 to 360, since north is 360. What is no number is no heading.
#[must_use]
pub fn whole_degrees(heading: f32) -> Option<u16> {
    if !heading.is_finite() {
        return None;
    }
    Some(match heading.round().rem_euclid(360.0) as u16 {
        0 => 360,
        degrees => degrees,
    })
}

/// The corners of the part of a ring between two angles. Its ends are straight and point at the middle:
/// those of a drawn arc are round and stand out by half its width.
fn band(centre: Point, [from, to]: [f32; 2], [inner, outer]: [f32; 2]) -> Vec<Point> {
    const STEPS: u8 = 24;
    let at = |radius: f32, step: u8| {
        let angle = from + (to - from) * f32::from(step) / f32::from(STEPS);
        polar(centre, radius, angle.to_radians())
    };
    let above = (0..=STEPS).map(|step| at(outer, step));
    let below = (0..=STEPS).rev().map(|step| at(inner, step));
    above.chain(below).collect()
}

/// The marks above a card for half the standard rate of turn and for all of it, on their ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurnScale<S> {
    /// Which of the scales it has. Its values are the change of heading while the arc looks ahead.
    pub scale: S,
    /// The middle of the compass.
    pub centre: Point,
    /// The inner and the outer radius of the ground.
    pub ring: [f32; 2],
    /// Degrees that the ground goes to each side.
    pub end: f32,
    /// The colour of the ground.
    pub ground: Rgba8,
    /// The mark for half the standard rate.
    pub half: Tick,
    /// The mark for the standard rate.
    pub standard: Tick,
    /// Degrees up to which a mark is one for half the standard rate.
    pub half_to: f32,
}

impl<S: Copy + Ord> TurnScale<S> {
    /// Draws the ground and the marks on it. At zero there is none: the lubber line stands there.
    pub fn draw(&self, canvas: &mut Canvas<'_>, scales: &Scales<S>) -> Result<(), TooManyMarks> {
        let ground = band(self.centre, [-self.end, self.end], self.ring);
        canvas.polygon(&ground, self.ground);
        scales.ticks(self.scale, [-self.end, self.end], |angle, _| {
            if angle != 0.0 {
                let tick = if angle.abs() > self.half_to {
                    self.standard
                } else {
                    self.half
                };
                tick.draw(canvas, self.centre, angle);
            }
        })
    }
}

/// What the arc of the turn ends in when the turn is faster than it can show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrowhead {
    /// Degrees that its tip is beyond the end of the arc.
    pub ahead: f32,
    /// How far its foot goes to each side of the arc.
    pub half: f32,
}

/// The arc from the lubber line to the heading some seconds ahead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trend {
    /// The middle of the compass.
    pub centre: Point,
    /// The radius of the arc.
    pub radius: f32,
    /// Its width.
    pub width: f32,
    /// Its colour.
    pub colour: Rgba8,
    /// Seconds that it looks ahead.
    pub seconds: f32,
    /// The rate in degrees a second from which on it grows no more. Above it, it has a head.
    pub fastest: f32,
    /// That head.
    pub head: Arrowhead,
}

impl Trend {
    /// Draws the arc for a turn of `rate` degrees a second, to the right above zero. Without a turn
    /// there is none, and none when the rate is no number.
    pub fn draw(&self, canvas: &mut Canvas<'_>, rate: f32) {
        // Asked first: `max` and `min` below would make the fastest turn of it.
        if !rate.is_finite() {
            return;
        }
        // Not `clamp`, which stops the program when a deck gives a limit below zero.
        let end = rate.max(-self.fastest).min(self.fastest) * self.seconds;
        if end == 0.0 {
            return;
        }
        let half = self.width / 2.0;
        let arc = band(
            self.centre,
            [0.0, end],
            [self.radius - half, self.radius + half],
        );
        canvas.polygon(&arc, self.colour);
        if rate.abs() > self.fastest {
            let at =
                |out: f32, angle: f32| polar(self.centre, self.radius + out, angle.to_radians());
            let tip = at(0.0, end + self.head.ahead.copysign(end));
            let half = self.head.half;
            canvas.polygon(&[tip, at(half, end), at(-half, end)], self.colour);
        }
    }
}

#[cfg(test)]
mod tests;
