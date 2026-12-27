// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A navaid or a fix of the pack in the words of the avionics.

use alloc::format;

use avionics_base::earth::LatLon;
use avionics_base::memory::Ident;
use avionics_base::navdata::{NavPoint, NavaidKind, NavaidMark, PlaceName, PointKind, Region};
use flightbag_core::waypoints::{NavPointKind, NavPointRecord};

/// The kinds of points that the pack answers for.
pub(super) const KINDS: [PointKind; 4] = [
    PointKind::Vor,
    PointKind::Ndb,
    PointKind::Fix,
    PointKind::VisualPoint,
];

/// Where `record` is.
pub(super) const fn place(record: &NavPointRecord) -> LatLon {
    LatLon::new(record.lat_deg, record.lon_deg)
}

/// What a navaid sends. None if it is no navaid.
pub(super) const fn navaid(kind: NavPointKind) -> Option<NavaidKind> {
    match kind {
        NavPointKind::Vor => Some(NavaidKind::Vor),
        NavPointKind::VorDme => Some(NavaidKind::VorDme),
        NavPointKind::Vortac => Some(NavaidKind::Vortac),
        NavPointKind::Dme => Some(NavaidKind::Dme),
        NavPointKind::Tacan => Some(NavaidKind::Tacan),
        NavPointKind::Ndb | NavPointKind::NdbDme => Some(NavaidKind::Ndb),
        _ => None,
    }
}

/// What it is as a point. None if this pack is not asked for it.
pub(super) const fn kind(kind: NavPointKind) -> Option<PointKind> {
    match (kind, navaid(kind)) {
        (_, Some(NavaidKind::Ndb | NavaidKind::Locator)) => Some(PointKind::Ndb),
        (_, Some(_)) => Some(PointKind::Vor),
        (NavPointKind::Fix, None) => Some(PointKind::Fix),
        (NavPointKind::VfrWaypoint, None) => Some(PointKind::VisualPoint),
        _ => None,
    }
}

/// Whether one who asks for `asked` wants it: a range has to send radials.
pub(super) fn is_a(found: NavPointKind, asked: PointKind) -> bool {
    kind(found) == Some(asked) && !matches!(found, NavPointKind::Dme | NavPointKind::Tacan)
}

/// `112.30` in thousandths.
fn thousandths(text: &str) -> Option<u32> {
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    if part.len() > 3 {
        return None;
    }
    let part: u32 = format!("{part:0<3}").parse().ok()?;
    let whole: u32 = whole.parse().ok()?;
    whole.checked_mul(1_000)?.checked_add(part)
}

/// `112.30 MHz` or `356 kHz` in kilohertz. None if it is anything else, or no whole number.
fn khz(text: &str) -> Option<u32> {
    if let Some(mhz) = text.strip_suffix(" MHz") {
        return thousandths(mhz);
    }
    let fine = thousandths(text.strip_suffix(" kHz")?)?;
    (fine % 1_000 == 0).then_some(fine / 1_000)
}

/// The name of `record` and its frequency. Only navaids have either: with a fix the pack writes
/// which centre it belongs to.
pub(super) fn name(record: &NavPointRecord) -> (&str, Option<u32>) {
    let text = record.name.as_str();
    // The reader puts the identifier where there is no text.
    if navaid(record.kind).is_none() || text == record.ident {
        return ("", None);
    }
    let inside = text.strip_suffix(')');
    let (name, tuned) = inside
        .and_then(|text| text.rsplit_once(" ("))
        .unwrap_or(("", text));
    khz(tuned).map_or((text, None), |khz| (name, Some(khz)))
}

/// `record` as a point. None if it lies nowhere on earth, or a name does not fit.
pub(super) fn point(record: &NavPointRecord) -> Option<NavPoint> {
    let at = place(record);
    if !at.is_on_earth() {
        return None;
    }
    let (name, khz) = name(record);
    Some(NavPoint {
        name: PlaceName::new(name).ok()?,
        region: Region::new(&record.state).ok()?,
        khz,
        ..NavPoint::new(Ident::new(&record.ident).ok()?, kind(record.kind)?, at)
    })
}

/// `record` as a chart marks it.
pub(super) fn mark(record: &NavPointRecord) -> Option<NavaidMark> {
    Some(NavaidMark {
        point: point(record)?,
        kind: navaid(record.kind)?,
    })
}
