// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a drawing shows, in the units it was drawn in, and scales to draw, for the tests.

use avionics_scales::scales::read;
use indicate_instrument_scene::{Cmd, SceneCmds};
use sim_glass::{Canvas, CanvasBuffers, Faces, Rgba8};

use crate::Scales;

/// Scales as a deck might have them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Scale {
    Tape,
    Card,
    Turn,
}

/// The scales in these lines, each with name, mark, distance and ends.
pub(crate) fn scales(lines: &str) -> Scales<Scale> {
    let mut table = "rows\tscale\tunit\tmark\tevery\tfrom\tto\n".to_owned();
    for line in lines.lines() {
        let (name, rest) = line.split_once(' ').unwrap();
        table.push_str(&format!("-\t{name}\t-\t{}\n", rest.replace(' ', "\t")));
    }
    let scale = |name: &str, _: &str| match name {
        "tape" => Some(Scale::Tape),
        "card" => Some(Scale::Card),
        "turn" => Some(Scale::Turn),
        _ => None,
    };
    let marks = read(table.leak(), scale).unwrap();
    marks.collect::<Result<_, _>>().unwrap()
}

/// A place.
pub(crate) type At = [f32; 2];

/// What was drawn.
#[derive(Debug, Clone, PartialEq)]
enum Shape {
    /// A line with its width.
    Line([At; 2], f32),
    /// The corners of a filled polygon or rectangle.
    Area(Vec<At>),
    /// The middle of an arc, its radius, its start from straight up and its sweep, in degrees.
    Arc(At, f32, [f32; 2]),
    /// A text and its place.
    Text(String, At),
}

/// One thing that was drawn, and its colour.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seen(Shape, Rgba8);

#[derive(Clone, Copy)]
struct State {
    origin: At,
    turned: f32,
    fill: Rgba8,
    stroke: (Rgba8, f32),
}

impl State {
    fn at(&self, [x, y]: At) -> At {
        let (sin, cos) = self.turned.sin_cos();
        let [left, top] = self.origin;
        [left + x * cos - y * sin, top + x * sin + y * cos]
    }
}

/// Everything that `draw` draws, the lowest first. Clips are not looked at.
pub(crate) fn seen(draw: impl FnOnce(&mut Canvas<'_>)) -> Vec<Seen> {
    let mut buffers = CanvasBuffers::new(Faces::load().unwrap());
    let scene = buffers.scene(draw).unwrap();
    let none = Rgba8::rgba(0, 0, 0, 0);
    let mut now = State {
        origin: [0.0, 0.0],
        turned: 0.0,
        fill: none,
        stroke: (none, 0.0),
    };
    let (mut saved, mut out) = (Vec::new(), Vec::new());
    for command in SceneCmds::new(&scene).unwrap() {
        match command.unwrap() {
            Cmd::Save => saved.push(now),
            Cmd::Restore => now = saved.pop().unwrap(),
            Cmd::Translate { x, y } => now.origin = now.at([x, y]),
            Cmd::Rotate { radians } => now.turned += radians,
            Cmd::FillColor { color } => now.fill = color,
            Cmd::Stroke { color, width } => now.stroke = (color, width),
            shape => out.extend(show(&shape, &now)),
        }
    }
    out
}

fn show(command: &Cmd<'_>, now: &State) -> Option<Seen> {
    let (stroke, width) = now.stroke;
    Some(match command {
        Cmd::Line { x1, y1, x2, y2 } => {
            let ends = [[*x1, *y1], [*x2, *y2]].map(|end| now.at(end));
            Seen(Shape::Line(ends, width), stroke)
        }
        Cmd::Polygon { points, .. } => {
            let corners = points.iter().map(|corner| now.at(corner)).collect();
            Seen(Shape::Area(corners), now.fill)
        }
        Cmd::Rect { x, y, w, h, .. } => {
            let corners = [[0.0, 0.0], [*w, 0.0], [*w, *h], [0.0, *h]];
            let corners = corners.map(|[right, down]| now.at([x + right, y + down]));
            Seen(Shape::Area(corners.to_vec()), now.fill)
        }
        Cmd::Arc {
            cx,
            cy,
            r,
            start,
            sweep,
        } => {
            // The scene counts from the right.
            let start = (start + now.turned).to_degrees() + 90.0;
            let arc = Shape::Arc(now.at([*cx, *cy]), *r, [start, sweep.to_degrees()]);
            Seen(arc, stroke)
        }
        Cmd::Text { x, y, text, .. } => {
            let at = now.at([*x, *y]);
            Seen(Shape::Text((*text).to_owned(), at), now.fill)
        }
        _ => return None,
    })
}

/// What `pick` takes of the things of this colour.
fn of<T>(seen: &[Seen], colour: Rgba8, pick: impl Fn(&Shape) -> Option<T>) -> Vec<T> {
    let same = seen.iter().filter(|one| one.1 == colour);
    same.filter_map(|one| pick(&one.0)).collect()
}

/// The ends of every line of this colour and width.
pub(crate) fn lines(seen: &[Seen], colour: Rgba8, wide: f32) -> Vec<[At; 2]> {
    of(seen, colour, |shape| match shape {
        Shape::Line(ends, width) if (width - wide).abs() < 1e-3 => Some(*ends),
        _ => None,
    })
}

/// The corners of every area of this colour.
pub(crate) fn areas(seen: &[Seen], colour: Rgba8) -> Vec<Vec<At>> {
    of(seen, colour, |shape| match shape {
        Shape::Area(corners) => Some(corners.clone()),
        _ => None,
    })
}

/// The middle, the radius, and the start and the sweep of every arc of this colour.
pub(crate) fn arcs(seen: &[Seen], colour: Rgba8) -> Vec<(At, f32, [f32; 2])> {
    of(seen, colour, |shape| match shape {
        Shape::Arc(centre, radius, angles) => Some((*centre, *radius, *angles)),
        _ => None,
    })
}

/// Every text of this colour and its place.
pub(crate) fn texts(seen: &[Seen], colour: Rgba8) -> Vec<(String, At)> {
    of(seen, colour, |shape| match shape {
        Shape::Text(text, at) => Some((text.clone(), *at)),
        _ => None,
    })
}
