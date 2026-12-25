// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Widgets that paint themselves and register what pressing them does.

use crate::{Canvas, FaceId, PageCaps, Point, Rect, Rgba8, Text, Theme, pt};

/// Corner radius of a button.
const CORNER: f32 = 4.5;
/// Width of the bar that shows where a list is, pixels.
const BAR: f32 = 4.0;
/// How much of a button the light on its top reaches down.
const GLOSS: f32 = 0.45;
/// How far down it reaches on a tall one, pixels.
const GLOSS_PX: f32 = 34.0;
/// The dark strip between the edge of a button and that light, at its sides and at its top.
const BEVEL: [f32; 2] = [4.0, 5.5];
/// Height of a window's title bar, pixels.
const TITLE: f32 = 30.0;
/// Height of the band with the title of a page, pixels.
pub const PAGE_BAND: f32 = 41.0;
/// Lines of a button's text are this many cap heights apart.
const LEADING: f32 = 1.55;

/// A touch region and what pressing it does.
#[derive(Debug, Clone, PartialEq)]
pub struct HitRegion<A> {
    /// Where, in the coordinates of the scene that registered it.
    pub rect: Rect,
    /// What pressing it does.
    pub action: A,
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonLook {
    /// The lettering.
    pub text: Text,
    /// The button is the selected one of its set.
    pub selected: bool,
    /// The button can be pressed.
    pub enabled: bool,
    /// The knob would act on this button: it wears the cursor's outline.
    pub focused: bool,
}

impl Default for ButtonLook {
    fn default() -> Self {
        Self {
            text: Text::new(FaceId::Bold, PageCaps::ROW, Theme::WHITE),
            selected: false,
            enabled: true,
            focused: false,
        }
    }
}

impl ButtonLook {
    /// This look, lit as the selected one of its set when `selected`.
    #[must_use]
    pub const fn selected(self, selected: bool) -> Self {
        Self { selected, ..self }
    }

    /// This look, greyed and dead unless `enabled`.
    #[must_use]
    pub const fn enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }

    /// This look, wearing the knob's cursor when `focused`.
    #[must_use]
    pub const fn focused(self, focused: bool) -> Self {
        Self { focused, ..self }
    }

    /// This look at the cap height `size`.
    #[must_use]
    pub const fn sized(self, size: f32) -> Self {
        Self {
            text: self.text.sized(size),
            ..self
        }
    }

    /// This look lettered in `colour`.
    #[must_use]
    pub const fn coloured(self, colour: Rgba8) -> Self {
        Self {
            text: self.text.coloured(colour),
            ..self
        }
    }
}

/// How a scrolling list is laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListLook {
    /// Height of a row, pixels.
    pub row: f32,
    /// How far the list is scrolled, pixels.
    pub scroll: f32,
}

impl ListLook {
    /// The furthest a list of `rows` scrolls in `window`.
    #[must_use]
    pub fn limit(self, rows: usize, window: Rect) -> f32 {
        (rows as f32 * self.row - window.h).max(0.0)
    }
}

/// A canvas with the touch regions of what is drawn on it. `A` is what pressing does; it
/// may carry the whole request, so a page needs no table from button to request.
pub struct Ui<'c, 'b, A> {
    /// The canvas.
    pub canvas: &'c mut Canvas<'b>,
    hits: &'c mut Vec<HitRegion<A>>,
    pressed: Option<Point>,
}

impl<'c, 'b, A> Ui<'c, 'b, A> {
    /// Widgets on `canvas`, registering in `hits`. What is under `pressed` is lit.
    pub const fn new(
        canvas: &'c mut Canvas<'b>,
        hits: &'c mut Vec<HitRegion<A>>,
        pressed: Option<Point>,
    ) -> Self {
        Self {
            canvas,
            hits,
            pressed,
        }
    }

    /// Makes `rect` do `action` when pressed. Later regions lie on top of earlier ones.
    pub fn hit(&mut self, rect: Rect, action: A) {
        self.hits.push(HitRegion { rect, action });
    }

    /// Whether a finger is pressing inside `rect`.
    #[must_use]
    pub fn is_pressed(&self, rect: Rect) -> bool {
        self.pressed.is_some_and(|at| rect.contains(at))
    }

    /// A button's body, lit when selected or pressed.
    pub fn button_body(&mut self, rect: Rect, look: ButtonLook) {
        let lit = look.enabled && (look.selected || self.is_pressed(rect));
        let ground = if lit {
            Theme::LIT_BOTTOM
        } else if !look.enabled {
            Theme::DISABLED_BUTTON
        } else {
            Theme::BUTTON_BOTTOM
        };
        self.canvas.rounded(rect, CORNER, Some(ground), None);
        // The shading stops short of the rounded corners.
        let inner = Rect::new(
            rect.x + 1.0,
            rect.y + CORNER / 2.0,
            rect.w - 2.0,
            rect.h - CORNER,
        );
        if lit {
            self.canvas.shade(inner, Theme::LIT_TOP, ground);
        } else if look.enabled {
            let [aside, down] = BEVEL;
            let deep = (rect.h * GLOSS).min(GLOSS_PX);
            let upper = Rect::new(rect.x + aside, rect.y + down, rect.w - 2.0 * aside, deep);
            self.canvas.gloss(upper, Theme::BUTTON_TOP, ground);
        }
        if look.focused {
            let edge = Some((Theme::FOCUS_PX, Theme::FOCUS));
            return self.canvas.rounded(rect, CORNER, None, edge);
        }
        let [aside, down] = [3.0, 1.5];
        for y in [rect.y + 0.75, rect.bottom() - 0.75 - down] {
            let within = Rect::new(rect.x + aside, y, rect.w - 2.0 * aside, down);
            self.canvas.fill(within, Theme::EDGE_WITHIN);
        }
        self.canvas
            .rounded(rect, CORNER, None, Some((1.5, Theme::EDGE)));
    }

    /// A button lettered with the lines of `label`.
    pub fn button(&mut self, rect: Rect, label: &str, look: ButtonLook, action: A) {
        self.button_body(rect, look);
        let style = if look.enabled {
            look.text
        } else {
            look.text.coloured(Theme::DISABLED)
        };
        self.lines(rect.inset(4.0), label, style);
        if look.enabled {
            self.hit(rect, action);
        }
    }

    /// A button that shows a setting: its name above, its value in cyan below.
    pub fn setting(&mut self, rect: Rect, name: &str, value: &str, look: ButtonLook, action: A) {
        self.button_body(rect, look);
        let [upper, lower] = Self::name_and_value(rect);
        let named = if look.enabled {
            Theme::WHITE
        } else {
            Theme::DISABLED
        };
        let valued = if look.enabled {
            Theme::CYAN
        } else {
            Theme::DISABLED
        };
        let text = look.text;
        self.canvas
            .text_fitted(upper.centre(), text.coloured(named), upper.w, name);
        self.canvas
            .text_fitted(lower.centre(), text.coloured(valued), lower.w, value);
        if look.enabled {
            self.hit(rect, action);
        }
    }

    /// Where a button that says what is set has its name and the value.
    #[must_use]
    pub fn name_and_value(rect: Rect) -> [Rect; 2] {
        let middle = rect.centre();
        let wide = rect.w - 8.0;
        let name = pt(middle.x, rect.y + (rect.h * 0.27).min(16.0));
        let value = pt(middle.x, middle.y + 9.3);
        [name, value].map(|at| Rect::centred(at, wide, 18.0))
    }

    /// A button with a lamp bar beneath its name, green when `on`.
    pub fn toggle(&mut self, rect: Rect, name: &str, on: bool, look: ButtonLook, action: A) {
        self.button_body(rect, look);
        self.switch(rect, name, on, look, action);
    }

    /// What such a button has on its body, for one that shares its body with others.
    pub fn switch(&mut self, rect: Rect, name: &str, on: bool, look: ButtonLook, action: A) {
        let (upper, lower) = rect.inset(4.0).split_bottom(10.0);
        let style = if look.enabled {
            look.text
        } else {
            look.text.coloured(Theme::DISABLED)
        };
        self.lines(upper, name, style);
        let lamp = Rect::centred(lower.centre(), (rect.w * 0.68).min(64.0), 7.0);
        self.lamp(lamp, on);
        if look.enabled {
            self.hit(rect, action);
        }
    }

    /// The lamp of a button in `place`, lighter along its middle.
    pub fn lamp(&mut self, place: Rect, on: bool) {
        let [top, middle, foot] = if on { Theme::LAMP } else { Theme::DARK_LAMP };
        let (upper, lower) = place.split_top(place.h / 2.0);
        self.canvas.shade(upper, top, middle);
        self.canvas.shade(lower, middle, foot);
    }

    /// The lines of `label`, centred in `rect` and fitted to it.
    pub fn lines(&mut self, rect: Rect, label: &str, style: Text) {
        let count = label.lines().count().max(1) as f32;
        // The longest line decides for all of them.
        let style = label.lines().fold(style, |style, line| {
            self.canvas.fitting(style, rect.w, line)
        });
        let step = style.size * LEADING;
        let middle = rect.centre();
        let first = middle.y - step * (count - 1.0) / 2.0;
        for (index, line) in label.lines().enumerate() {
            let at = pt(middle.x, first + index as f32 * step);
            self.canvas.text_fitted(at, style, rect.w, line);
        }
    }

    /// A window: its body, its edge and its title bar. Returns what is inside. Touches
    /// that miss everything in it do `outside`.
    pub fn window(&mut self, rect: Rect, title: &str, outside: Option<A>) -> Rect {
        if let Some(action) = outside {
            self.hit(rect, action);
        }
        self.canvas
            .rounded(rect, CORNER, Some(Theme::WINDOW), Some((2.0, Theme::EDGE)));
        self.title(rect, title)
    }

    /// A page of its own over the whole of `rect`: the band with its title, and its body.
    /// Returns the room beneath the band. Touches that miss everything on it do `outside`.
    pub fn page(&mut self, rect: Rect, title: &str, outside: A) -> Rect {
        self.hit(rect, outside);
        self.canvas.fill(rect, Theme::WINDOW);
        let (band, body) = rect.split_top(PAGE_BAND);
        let style = Text::new(FaceId::Bold, PageCaps::TITLE, Theme::WHITE);
        self.canvas
            .text_fitted(band.centre(), style, band.w - 16.0, title);
        let under = [pt(band.x, body.y), pt(band.right(), body.y)];
        self.canvas.path(&under, 1.5, Theme::EDGE);
        body
    }

    /// The line round a part of a page: a map, or a panel on its `ground`.
    pub fn panel(&mut self, rect: Rect, ground: Option<Rgba8>) {
        self.canvas
            .rounded(rect, 5.0, ground, Some((3.0, Theme::FRAME)));
    }

    /// The same with the opening that `opening` leaves of what is inside: what lies beneath
    /// the scene shows through it, as the picture of the ground beneath a map does. Returns
    /// what is inside, and the opening.
    pub fn window_round(
        &mut self,
        rect: Rect,
        title: &str,
        outside: Option<A>,
        opening: impl FnOnce(Rect) -> Rect,
    ) -> [Rect; 2] {
        if let Some(action) = outside {
            self.hit(rect, action);
        }
        let opening = opening(Self::inside(rect, title));
        for part in rect.around(opening) {
            self.canvas.fill(part, Theme::WINDOW);
        }
        self.canvas
            .rounded(rect, CORNER, None, Some((2.0, Theme::EDGE)));
        [self.title(rect, title), opening]
    }

    /// How high a window with a title is that has room for `tall` inside.
    #[must_use]
    pub const fn window_tall(tall: f32) -> f32 {
        tall + TITLE + 16.0
    }

    /// What lies inside a window.
    fn inside(rect: Rect, title: &str) -> Rect {
        if title.is_empty() {
            return rect.inset(8.0);
        }
        rect.inset(2.0).split_top(TITLE).1.inset(6.0)
    }

    /// Letters the title bar of a window that has a title. Returns what is inside.
    fn title(&mut self, rect: Rect, title: &str) -> Rect {
        if !title.is_empty() {
            let bar = rect.inset(2.0).split_top(TITLE).0;
            self.canvas.gloss(bar, Theme::BUTTON_TOP, Theme::WINDOW);
            self.canvas.text_fitted(
                bar.centre(),
                Text::new(FaceId::Bold, PageCaps::TITLE, Theme::WHITE),
                bar.w - 16.0,
                title,
            );
        }
        Self::inside(rect, title)
    }

    /// A scrolling list: draws the rows of `count` that show in `window` with `draw`,
    /// which is given each row's index and place, and a bar that shows where the list is.
    pub fn list(
        &mut self,
        window: Rect,
        look: ListLook,
        count: usize,
        mut draw: impl FnMut(&mut Ui<'_, '_, A>, usize, Rect),
    ) {
        let limit = look.limit(count, window);
        let scroll = look.scroll.clamp(0.0, limit);
        let bar = if limit > 0.0 { 8.0 } else { 0.0 };
        let first = (scroll / look.row).floor().max(0.0) as usize;
        let shown = (window.h / look.row).ceil() as usize + 1;
        let hits_before = self.hits.len();
        self.clip(window, |ui| {
            for index in (first..count).take(shown) {
                let y = window.y + index as f32 * look.row - scroll;
                // Nothing can be pressed of a row that is wholly out of sight.
                if y >= window.bottom() {
                    break;
                }
                draw(ui, index, Rect::new(window.x, y, window.w - bar, look.row));
            }
        });
        // Of a row that is cut a button may be out of sight: neither a finger nor a knob
        // may get to it.
        let regions = self.hits.split_off(hits_before);
        self.hits.extend(regions.into_iter().filter_map(|region| {
            let rect = clipped_to(region.rect, window);
            (rect.w > 0.0 && rect.h > 0.0).then_some(HitRegion { rect, ..region })
        }));
        if limit > 0.0 {
            let whole = count as f32 * look.row;
            let thumb = Rect::new(
                window.right() - BAR,
                window.y + window.h * scroll / whole,
                BAR,
                window.h * window.h / whole,
            );
            self.canvas.fill(thumb, Theme::FRAME);
        }
    }

    /// Draws `inside` clipped to `window`.
    pub fn clip(&mut self, window: Rect, inside: impl FnOnce(&mut Ui<'_, '_, A>)) {
        let hits = &mut *self.hits;
        let pressed = self.pressed;
        self.canvas.clipped(window, |canvas| {
            inside(&mut Ui {
                canvas,
                hits,
                pressed,
            });
        });
    }
}

fn clipped_to(rect: Rect, window: Rect) -> Rect {
    let x = rect.x.max(window.x);
    let y = rect.y.max(window.y);
    Rect::new(
        x,
        y,
        (rect.right().min(window.right()) - x).max(0.0),
        (rect.bottom().min(window.bottom()) - y).max(0.0),
    )
}
