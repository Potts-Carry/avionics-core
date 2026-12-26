// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Where a screen is in X-Plane's 3D cockpit, for a mouse X-Plane tells nothing of.
//!
//! X-Plane tells a plugin of the mouse on a screen in the 3D cockpit only where the aircraft
//! has an `ATTR_manip_device` over it, which came with 12.1. Others open an enlarged view with
//! a click there. But the aircraft's own files say where the screen is, and X-Plane says how it
//! draws the cockpit, so the place under the mouse can be found.

mod view;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::Bezel;

pub use view::View;

/// Why it is not known where the screen is.
#[derive(Debug, thiserror::Error)]
pub enum ScreenError {
    /// A file of the aircraft cannot be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// No object of the aircraft has the screen.
    #[error("no object of the aircraft has the screen")]
    Nowhere,
    /// The screen is on something that moves or stands elsewhere, which is not followed.
    #[error("the screen is on a part that is moved")]
    Moved,
    /// The object has a triangle without its corners.
    #[error("the object with the screen is not whole")]
    Broken,
}

/// A corner of a triangle of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Corner {
    /// Metres from the aircraft's reference point: right, up and aft.
    place: [f64; 3],
    /// The place on the picture, from 0 to 1, from the lower left corner.
    picture: [f64; 2],
}

/// The screen as the aircraft's files have it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh(Vec<[Corner; 3]>);

/// An object of the aircraft.
#[derive(Debug, Default, PartialEq)]
struct Object {
    file: Option<String>,
    /// It does not stand as it was drawn, or is on a part of its own.
    moved: bool,
}

impl Mesh {
    /// Reads where the screen of `bezel` is in the aircraft whose `.acf` file is `aircraft`.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, and where the screen cannot be found for certain.
    pub fn of_aircraft(aircraft: &Path, bezel: Bezel) -> Result<Self, ScreenError> {
        let folder = aircraft.with_file_name("objects");
        let mut triangles = Vec::new();
        let mut unread = None;
        for object in objects(&read(aircraft)?).into_values() {
            let Some(file) = object.file else { continue };
            // An aircraft may name objects it does not have; X-Plane flies it all the same.
            let text = match read(&folder.join(file)) {
                Ok(text) => text,
                Err(error) => {
                    unread = Some(error);
                    continue;
                }
            };
            let found = screen_of(&text, bezel.screen())?;
            if object.moved && !found.is_empty() {
                return Err(ScreenError::Moved);
            }
            triangles.extend(found);
        }
        if triangles.is_empty() {
            return Err(unread.unwrap_or(ScreenError::Nowhere));
        }
        Ok(Self(triangles))
    }
}

fn read(path: &Path) -> Result<String, ScreenError> {
    let bytes = std::fs::read(path).map_err(|source| ScreenError::Read {
        path: path.to_owned(),
        source,
    })?;
    // Names in other languages may be in any encoding; the numbers are not touched by it.
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The objects an `.acf` file attaches to the aircraft, by their numbers.
fn objects(aircraft: &str) -> BTreeMap<u32, Object> {
    let mut objects = BTreeMap::<u32, Object>::new();
    for line in aircraft.lines() {
        let property = line.trim().strip_prefix("P _obja/");
        let Some((name, value)) = property.and_then(|rest| rest.split_once(' ')) else {
            continue;
        };
        let Some((number, name)) = name.split_once('/') else {
            continue;
        };
        let Ok(number) = number.parse() else {
            continue;
        };
        let object = objects.entry(number).or_default();
        let value = value.trim();
        match name {
            "_v10_att_file_stl" if !value.is_empty() => object.file = Some(value.to_owned()),
            "_v10_att_body" | "_v10_att_gear" | "_v10_att_wing" => {
                object.moved |= value != "-1";
            }
            "_v10_att_x_acf_prt_ref"
            | "_v10_att_y_acf_prt_ref"
            | "_v10_att_z_acf_prt_ref"
            | "_v10_att_phi_ref"
            | "_v10_att_psi_ref"
            | "_v10_att_the_ref" => object.moved |= value.parse() != Ok(0.0_f32),
            _ => {}
        }
    }
    objects
}

/// The triangles of the screen `device` in an object's file.
fn screen_of(object: &str, device: &str) -> Result<Vec<[Corner; 3]>, ScreenError> {
    if !object.contains(device) {
        return Ok(Vec::new());
    }
    let mut corners = Vec::new();
    let mut order = Vec::<usize>::new();
    let mut triangles = Vec::new();
    let mut on_screen = false;
    // Whether something moves what is drawn, for each animation this line is in.
    let mut moved = Vec::new();
    for line in object.lines() {
        let mut words = line.split_whitespace();
        match words.next().unwrap_or_default() {
            "VT" => corners.push(corner(words)),
            "IDX" | "IDX10" => order.extend(words.map_while(|word| word.parse::<usize>().ok())),
            "ATTR_cockpit_device" => on_screen = words.next() == Some(device),
            "ATTR_no_cockpit" | "ATTR_cockpit" | "ATTR_cockpit_region" => on_screen = false,
            "ANIM_begin" => moved.push(moved.last() == Some(&true)),
            "ANIM_end" => {
                moved.pop();
            }
            word if word.starts_with("ANIM_trans") || word.starts_with("ANIM_rotate") => {
                if let Some(moved) = moved.last_mut() {
                    *moved = true;
                }
            }
            "TRIS" if on_screen => {
                if moved.last() == Some(&true) {
                    return Err(ScreenError::Moved);
                }
                let mut numbers = words.map_while(|word| word.parse::<usize>().ok());
                let (Some(first), Some(count)) = (numbers.next(), numbers.next()) else {
                    return Err(ScreenError::Broken);
                };
                triangles.extend(triangles_of(&corners, &order, first, count)?);
            }
            _ => {}
        }
    }
    Ok(triangles)
}

/// The corner in a line `VT`: its place, what stands up from it, and its place on the picture.
fn corner<'a>(words: impl Iterator<Item = &'a str>) -> Option<Corner> {
    let numbers = words.map_while(|word| word.parse::<f64>().ok());
    let numbers = numbers.collect::<Vec<_>>();
    let [x, y, z, _, _, _, across, up, ..] = *numbers.as_slice() else {
        return None;
    };
    Some(Corner {
        place: [x, y, z],
        picture: [across, up],
    })
}

fn triangles_of(
    corners: &[Option<Corner>],
    order: &[usize],
    first: usize,
    count: usize,
) -> Result<Vec<[Corner; 3]>, ScreenError> {
    let end = first.checked_add(count).ok_or(ScreenError::Broken)?;
    let order = order.get(first..end).ok_or(ScreenError::Broken)?;
    let find = |index: &usize| corners.get(*index).copied().flatten();
    order
        .chunks(3)
        .map(|three| match three {
            [a, b, c] => Some([find(a)?, find(b)?, find(c)?]),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(ScreenError::Broken)
}
