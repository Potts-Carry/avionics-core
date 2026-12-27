// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Pictures that are begun now and collected later, with maps drawn for the very frame.

use std::{mem, time::Instant};

use sim_glass::{MapContent, MapView, UnitFrame};
use sim_glass_view::{ComingPicture, GlassViewError, MapPicture, UnitPicture, UnitView};

use super::{CreditPlace, GroundState, OpenMapCamera, OpenMapError, OpenMaps, Plate, rest_after};

/// The most pictures that are on their way at once.
const COMING: usize = 3;

/// What came of beginning a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Begun {
    /// It is on its way.
    Coming,
    /// Three are on their way already, so nothing was drawn. Another can be begun after
    /// [`OpenMapCamera::collect`] has given one, or after [`OpenMapCamera::discard`].
    Full,
}

/// A picture that was begun, or why there is none.
#[derive(Debug)]
pub struct CollectedPicture {
    /// The number that it was begun with.
    pub number: u64,
    /// The picture.
    pub picture: Result<UnitPicture, OpenMapError>,
    /// What each map of the frame shows of the ground, by its name.
    pub grounds: Vec<(String, GroundState)>,
}

/// A picture on its way.
pub(super) struct Coming {
    number: u64,
    picture: ComingPicture,
    grounds: Vec<(String, GroundState)>,
}

/// What each map of a frame shows, by its name.
type Grounds = Vec<(String, GroundState)>;

/// The maps of `frame`, if no published chart is among them.
fn maps_of(frame: &UnitFrame) -> Result<Vec<MapView>, OpenMapError> {
    let open = |view: &MapView| match view.content {
        MapContent::TopDown(_) | MapContent::Conformal(_) => Ok(view.clone()),
        MapContent::Chart(_) => Err(OpenMapError::NotOpen {
            id: view.id.clone(),
        }),
    };
    frame.maps().map(open).collect()
}

impl OpenMapCamera {
    /// How many pixels of a picture there are for each of `frame`: the scale at which its maps
    /// have to be drawn. There is none for a frame without an area.
    #[must_use]
    pub fn scale(&self, frame: &UnitFrame) -> Option<f64> {
        let [width, height] = frame.size;
        (width > 0 && height > 0).then(|| f64::from(self.film.width()) / f64::from(width))
    }

    /// Begins the picture of `frame` with the `maps` that were drawn for it, and does not wait for
    /// the graphics device: [`Self::collect`] gives it later, with `number`, which is whatever the
    /// host tells its pictures apart by.
    ///
    /// The maps have to be drawn for this very frame at the [`Self::scale`] of the camera, or it is
    /// refused. A map from above that failed, or whose credit has no room in its place, is left
    /// out, and the picture says so. Without the ground ahead there is no picture, but
    /// [`OpenMapError::NoGroundAhead`]. Ground that is still coming is shown and said to be; a host
    /// that must not show it asks [`OpenMaps::shows_ground_from`] before it makes the frame.
    ///
    /// Errors of the device become this one's, and do not reach the host's own handler.
    pub fn begin(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        number: u64,
        frame: &UnitFrame,
        maps: &OpenMaps,
        places: &[CreditPlace<'_>],
    ) -> Result<Begun, OpenMapError> {
        let asked = maps_of(frame)?;
        let Some(scale) = self.scale(frame) else {
            let [width, height] = frame.size;
            return Err(GlassViewError::EmptyFrame { width, height }.into());
        };
        if maps.device() != device {
            return Err(OpenMapError::OtherDevice);
        }
        if self.coming.len() >= COMING {
            return Ok(Begun::Full);
        }
        let (grounds, shown) = self.shown(&asked, maps, scale, places)?;
        let picture = self.begun((device, queue), frame, &shown)?;
        self.coming.push_back(Coming {
            number,
            picture,
            grounds,
        });
        Ok(Begun::Coming)
    }

    /// The oldest picture on its way, if the graphics device is done with it. It never waits.
    pub fn collect(&mut self) -> Option<CollectedPicture> {
        let picture = self.coming.front()?.picture.take()?;
        let Coming {
            number, grounds, ..
        } = self.coming.pop_front()?;
        Some(CollectedPicture {
            number,
            picture: picture.map_err(OpenMapError::from),
            grounds,
        })
    }

    /// Gives up every picture on its way, as when the display loses its power or the aircraft is
    /// another. None of them is collected any more.
    pub fn discard(&mut self) {
        self.coming.clear();
    }

    /// What each of `asked` shows, and the pictures and credits of those that are shown.
    fn shown<'a>(
        &self,
        asked: &[MapView],
        maps: &'a OpenMaps,
        scale: f64,
        places: &[CreditPlace<'_>],
    ) -> Result<(Grounds, Vec<(MapPicture<'a>, Plate)>), OpenMapError> {
        let (mut grounds, mut shown) = (Vec::new(), Vec::new());
        let Some(first) = asked.first() else {
            return Ok((grounds, shown));
        };
        let Some((drawn, progress)) = maps.drawn_for(asked, scale) else {
            return Err(OpenMapError::NotDrawn {
                id: first.id.clone(),
            });
        };
        let pictures = drawn.pictures();
        for view in asked {
            let picture = pictures.iter().find(|picture| picture.id == view.id);
            let state = match (picture, self.letterer.place(view, places)) {
                (None, _) => GroundState::Failed,
                (Some(_), None) => GroundState::NoCredit,
                (Some(picture), Some(plate)) => {
                    let MapPicture { id, view } = *picture;
                    shown.push((MapPicture { id, view }, plate));
                    super::state(Some(progress))
                }
            };
            let is_missing = matches!(state, GroundState::Failed | GroundState::NoCredit);
            if is_missing && matches!(view.content, MapContent::Conformal(_)) {
                return Err(OpenMapError::NoGroundAhead {
                    id: view.id.clone(),
                    why: state,
                });
            }
            grounds.push((view.id.clone(), state));
        }
        Ok((grounds, shown))
    }

    /// Has the device draw `frame` over `shown`, with the credits.
    fn begun(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        frame: &UnitFrame,
        shown: &[(MapPicture<'_>, Plate)],
    ) -> Result<ComingPicture, OpenMapError> {
        let mut credited = frame.clone();
        if !shown.is_empty() {
            let plates: Vec<Plate> = shown.iter().map(|(_, plate)| *plate).collect();
            let credit = self.letterer.scene(frame.size, &plates);
            let [.., last] = &mut credited.sheets;
            last.scenes.push(credit.map_err(OpenMapError::Credit)?);
        }
        let pictures: Vec<MapPicture<'_>> = shown
            .iter()
            .map(|(MapPicture { id, view }, _)| MapPicture { id, view })
            .collect();
        let film = self.film.clone();
        let begun = UnitPicture::begun(device, queue, &film, |encoder| {
            self.renew_blocking(device)?;
            self.compose((device, queue), encoder, &credited, &pictures)
        });
        // A view keeps its buffers, and one that it got when there was no memory is good for
        // nothing.
        self.is_spoilt = begun.is_err();
        Ok(begun?)
    }

    /// Makes the view anew if the last picture failed, at most once a second.
    fn renew_blocking(&mut self, device: &wgpu::Device) -> Result<(), GlassViewError> {
        let rests = rest_after(self.renewed_at).is_some_and(|rest| !rest.is_zero());
        if !mem::take(&mut self.is_spoilt) || rests {
            return Ok(());
        }
        self.renewed_at = Some(Instant::now());
        let size = [self.film.width(), self.film.height()];
        self.view = pollster::block_on(UnitView::new(device, self.faces, size))?;
        Ok(())
    }
}
