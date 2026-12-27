// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! An airport of the pack in the words of the avionics.

use alloc::vec::Vec;

use avionics_base::earth::{LatLon, wrap_360};
use avionics_base::memory::Ident;
use avionics_base::navdata::{
    Airport, AirportFrequency, COMMON_TRAFFIC, FrequencyUse, NavDbError, NavPoint, PlaceName,
    PointKind, Region, Runway, RunwayEnd, RunwayLights, RunwaySurface, Site, Usage,
};
use flightbag_core::AuthoritySource;
use flightbag_core::airport::{
    AirportFrequency as Listed, AirportLightingPolicy, AirportRecord, FrequencyRole,
    LightGroupMask, LightingSchedule, RunwayEndRecord, RunwayRecord, RunwaySurfaceKind, offset_deg,
};

/// Metres in a foot.
const FOOT_M: f64 = 0.3048;

/// The reference point of `record`.
pub(super) const fn place(record: &AirportRecord) -> LatLon {
    LatLon::new(record.lat_deg, record.lon_deg)
}

/// Feet, to the tenth: the pack has lost what is finer.
fn feet(metres: f32) -> f64 {
    let tenths = f64::from(metres) / FOOT_M * 10.0;
    // Half away from zero, without the standard library.
    let whole = if tenths < 0.0 {
        tenths - 0.5
    } else {
        tenths + 0.5
    };
    (whole as i64) as f64 / 10.0
}

/// `record` as a point. None if a name of it is longer than a plan can hold.
pub(super) fn point(record: &AirportRecord) -> Option<NavPoint> {
    let region = record.region_code.as_str();
    let region = region.strip_prefix("US-").unwrap_or(record.country());
    Some(NavPoint {
        name: PlaceName::new(&record.name).ok()?,
        region: Region::new(region).ok()?,
        elevation_ft: Some(feet(record.elevation_msl_m)),
        longest_runway_ft: Some(feet(record.longest_runway_m)),
        towered: record.towered,
        ..NavPoint::new(
            Ident::new(record.ids.primary.as_str()).ok()?,
            PointKind::Airport,
            place(record),
        )
    })
}

const fn surface(kind: RunwaySurfaceKind) -> RunwaySurface {
    match kind {
        RunwaySurfaceKind::Asphalt | RunwaySurfaceKind::Concrete | RunwaySurfaceKind::Paved => {
            RunwaySurface::Hard
        }
        RunwaySurfaceKind::Turf => RunwaySurface::Turf,
        RunwaySurfaceKind::Gravel => RunwaySurface::Gravel,
        RunwaySurfaceKind::Dirt => RunwaySurface::Dirt,
        RunwaySurfaceKind::PavedTurf => RunwaySurface::Soft,
        RunwaySurfaceKind::Water => RunwaySurface::Water,
        RunwaySurfaceKind::Unknown => RunwaySurface::Unknown,
    }
}

/// The edge lights of `runway`. A runway without any looks in the pack like one of which
/// nothing is published.
fn lights(record: &AirportRecord, runway: &RunwayRecord) -> RunwayLights {
    if record.authority != AuthoritySource::FaaNasr || !runway.edge_lights.is_lighted() {
        return RunwayLights::Unknown;
    }
    let AirportLightingPolicy {
        schedule,
        pcl_freq_khz,
        pcl_groups,
        ..
    } = record.lighting;
    match (pcl_freq_khz, schedule) {
        (Some(khz), _) if pcl_groups.contains(LightGroupMask::EDGE) => RunwayLights::Piloted(khz),
        (_, LightingSchedule::DuskToDawn | LightingSchedule::Continuous) => RunwayLights::FullTime,
        _ => RunwayLights::Unknown,
    }
}

pub(super) fn end(end: &RunwayEndRecord) -> RunwayEnd<'_> {
    let course_deg = f64::from(end.true_heading_deg);
    let (lat_deg, lon_deg) = offset_deg(
        (end.lat_deg, end.lon_deg),
        course_deg.to_radians(),
        f64::from(end.displaced_threshold_m),
    );
    RunwayEnd {
        ident: end.designator.as_str(),
        threshold: LatLon::new(lat_deg, lon_deg),
        course_deg: wrap_360(course_deg),
        elevation_ft: feet(end.elevation_msl_m),
        displaced_ft: feet(end.displaced_threshold_m),
        traffic: None,
    }
}

pub(super) fn runways(record: &AirportRecord) -> Vec<Runway<'_>> {
    let each = record.runways.iter().map(|runway| Runway {
        length_ft: feet(runway.length_m),
        width_ft: feet(runway.width_m),
        surface: surface(runway.surface),
        lights: lights(record, runway),
        ends: runway.ends.each_ref().map(end),
    });
    let mut runways: Vec<_> = each.collect();
    runways.sort_by(|one, other| other.length_ft.total_cmp(&one.length_ft));
    runways
}

/// What a service is called, and what a pilot can do on its frequency.
const fn service(role: FrequencyRole) -> (&'static str, FrequencyUse) {
    match role {
        FrequencyRole::Ctaf => ("Other", FrequencyUse::TalkAndListen),
        FrequencyRole::Unicom => ("Unicom", FrequencyUse::TalkAndListen),
        FrequencyRole::Atis => ("ATIS", FrequencyUse::ReceiveOnly),
        FrequencyRole::Awos => ("AWOS", FrequencyUse::ReceiveOnly),
        FrequencyRole::Ground => ("Ground", FrequencyUse::TalkAndListen),
        FrequencyRole::Tower => ("Tower", FrequencyUse::TalkAndListen),
        FrequencyRole::Approach => ("Approach", FrequencyUse::TalkAndListen),
        FrequencyRole::Departure => ("Departure", FrequencyUse::TalkAndListen),
    }
}

/// The frequencies of `record`. The common one of the traffic is a note on the tower or the
/// station that has the same, and an entry of its own only where none has.
pub(super) fn frequencies(record: &AirportRecord) -> Vec<AirportFrequency<'_>> {
    let is_common = |khz| {
        let mut all = record.frequencies.iter();
        all.any(|listed| listed.role == FrequencyRole::Ctaf && listed.khz == khz)
    };
    let stations =
        |listed: &Listed| matches!(listed.role, FrequencyRole::Tower | FrequencyRole::Unicom);
    let has_station = |khz| {
        let mut all = record.frequencies.iter();
        all.any(|listed| stations(listed) && listed.khz == khz)
    };
    let all = record.frequencies.iter();
    all.filter(|listed| listed.role != FrequencyRole::Ctaf || !has_station(listed.khz))
        .map(|listed| {
            let (service, usable) = service(listed.role);
            let common =
                listed.role == FrequencyRole::Ctaf || (stations(listed) && is_common(listed.khz));
            AirportFrequency {
                service,
                khz: listed.khz,
                usable,
                part_time: false,
                notes: if common { &[COMMON_TRAFFIC] } else { &[] },
            }
        })
        .collect()
}

/// Lends all that the pack has on `record`.
pub(super) fn airport(
    record: &AirportRecord,
    take: &mut dyn FnMut(&Airport<'_>),
) -> Result<(), NavDbError> {
    let runways = runways(record);
    let frequencies = frequencies(record);
    let afloat = !runways.is_empty() && runways.iter().all(|r| r.surface == RunwaySurface::Water);
    take(&Airport {
        point: point(record).ok_or(NavDbError::Unreadable)?,
        city: &record.municipality,
        usage: Usage::Unknown,
        site: if afloat { Site::Water } else { Site::Land },
        fuel: None,
        fuels: &[],
        runways: &runways,
        frequencies: &frequencies,
        time_zone: None,
    });
    Ok(())
}
