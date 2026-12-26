// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One screen, dark or with a picture.

use std::error::Error;
use std::time::Duration;

use sim_glass::UnitFrame;

use crate::{Camera, Numbers};

/// How long a frame that could not be drawn waits before it is tried again.
pub const RETRY: Duration = Duration::from_secs(1);

/// Why there is no picture of a frame.
#[derive(Debug, thiserror::Error)]
pub enum ScreenError<E: Error + 'static> {
    /// The camera gave none.
    #[error("the frame cannot be drawn")]
    Camera(#[source] E),
    /// It gave one that does not fit the screen.
    #[error("a picture of {bytes} bytes is none for a screen of {size:?} pixels")]
    Size {
        /// The bytes of the picture.
        bytes: usize,
        /// The pixels of the screen, across and down.
        size: [u32; 2],
    },
}

/// What a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown<'a> {
    /// Nothing.
    Dark,
    /// A picture.
    Picture {
        /// Its pixels, across and down.
        size: [u32; 2],
        /// Four bytes for each of them, in rows from the top left.
        rgba: &'a [u8],
        /// Another number for every other picture.
        number: u64,
        /// How many steps the unit had taken when the picture was last what it has to show. A
        /// host can tell by it that the unit has stopped, or that nobody asks it for frames.
        steps: u64,
    },
}

/// What came of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Went {
    /// The picture on the screen is that of this frame already.
    Stands,
    /// There is a new picture.
    Drawn,
    /// It could not be drawn, and the screen is dark.
    Failed {
        /// The cause is another one than before, or there has been a picture since. A host logs
        /// it then, and not in every frame.
        news: bool,
    },
    /// It could not be drawn a moment ago, and it is too early to try the same again.
    Waits,
}

/// A screen. It is dark until there is a picture.
#[derive(Debug)]
pub struct Screen<E: Error + 'static> {
    lit: Option<Lit>,
    failed: Option<Failed<E>>,
    /// The cause of the last failure in words, until there is a picture again.
    told: Option<String>,
}

#[derive(Debug)]
struct Lit {
    frame: UnitFrame,
    size: [u32; 2],
    rgba: Vec<u8>,
    number: u64,
    steps: u64,
    at: Duration,
    again_after: Option<Duration>,
}

impl Lit {
    /// Whether the same frame is worth another picture at `now`. A clock that was set back must
    /// not keep an unfinished one for long.
    fn is_due(&self, now: Duration) -> bool {
        self.again_after.is_some_and(|after| {
            let stood = now.checked_sub(self.at);
            stood.is_some_and(|stood| stood >= after)
        })
    }
}

#[derive(Debug)]
struct Failed<E: Error + 'static> {
    frame: UnitFrame,
    size: [u32; 2],
    at: Duration,
    why: ScreenError<E>,
}

impl<E: Error + 'static> Default for Screen<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: Error + 'static> Screen<E> {
    /// A dark screen.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            lit: None,
            failed: None,
            told: None,
        }
    }

    /// Compares `frame`, which a unit has to show after `steps` steps, with the picture of
    /// `size` pixels that is there. Returns whether it has to be drawn: also when it is the same
    /// frame and its camera [has more to show by now](Camera::again_after).
    ///
    /// `now` is any clock of the host that goes on while the flight stands still. A host with
    /// several screens can ask all of them and draw one. Those that wait keep their picture with
    /// its old count of steps, so it does not pass for one of now.
    pub fn wants(&mut self, frame: &UnitFrame, steps: u64, size: [u32; 2], now: Duration) -> bool {
        if let Some(lit) = &mut self.lit
            && lit.size == size
            && lit.frame == *frame
        {
            lit.steps = steps;
            return lit.is_due(now);
        }
        !self.failed.as_ref().is_some_and(|failed| {
            let waited = now.checked_sub(failed.at);
            let early = waited.is_some_and(|waited| waited < RETRY);
            early && failed.size == size && failed.frame == *frame
        })
    }

    /// Shows `frame`, as [`Self::wants`] is told of it, and has `camera` draw it if need be.
    ///
    /// The last picture is gone before a new one is tried, so whatever fails leaves a dark
    /// screen.
    pub fn show<C: Camera<Error = E>>(
        &mut self,
        frame: &UnitFrame,
        steps: u64,
        size: [u32; 2],
        now: Duration,
        (camera, numbers): (&mut C, &mut Numbers),
    ) -> Went {
        if !self.wants(frame, steps, size, now) {
            return if self.lit.is_some() {
                Went::Stands
            } else {
                Went::Waits
            };
        }
        self.lit = None;
        self.failed = None;
        match drawn(camera, frame, size) {
            Ok(rgba) => {
                self.told = None;
                self.lit = Some(Lit {
                    frame: frame.clone(),
                    size,
                    rgba,
                    number: numbers.next(),
                    steps,
                    at: now,
                    again_after: camera.again_after(),
                });
                Went::Drawn
            }
            Err(why) => {
                let words = in_words(&why);
                let news = self.told.as_ref() != Some(&words);
                self.told = Some(words);
                self.failed = Some(Failed {
                    frame: frame.clone(),
                    size,
                    at: now,
                    why,
                });
                Went::Failed { news }
            }
        }
    }

    /// Makes the screen dark: its unit has no power, or no frame.
    pub fn go_dark(&mut self) {
        *self = Self::new();
    }

    /// Why the last frame could not be drawn, while there is no picture.
    #[must_use]
    pub fn failure(&self) -> Option<&ScreenError<E>> {
        self.failed.as_ref().map(|failed| &failed.why)
    }

    /// What it shows.
    #[must_use]
    pub fn shown(&self) -> Shown<'_> {
        self.lit.as_ref().map_or(Shown::Dark, |lit| Shown::Picture {
            size: lit.size,
            rgba: &lit.rgba,
            number: lit.number,
            steps: lit.steps,
        })
    }
}

/// A picture that fits the screen.
fn drawn<C: Camera>(
    camera: &mut C,
    frame: &UnitFrame,
    size: [u32; 2],
) -> Result<Vec<u8>, ScreenError<C::Error>> {
    let rgba = camera.picture(frame, size).map_err(ScreenError::Camera)?;
    let [across, down] = size.map(u128::from);
    let wanted = across * down * 4;
    if wanted == 0 || rgba.len() as u128 != wanted {
        let bytes = rgba.len();
        return Err(ScreenError::Size { bytes, size });
    }
    Ok(rgba)
}

/// An error with all its causes.
fn in_words(why: &dyn Error) -> String {
    let mut words = why.to_string();
    let mut cause = why.source();
    while let Some(why) = cause {
        words = format!("{words}: {why}");
        cause = why.source();
    }
    words
}
