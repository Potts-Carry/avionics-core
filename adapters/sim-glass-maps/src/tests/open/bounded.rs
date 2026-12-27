// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How many maps there are at a time, and that one which fails ends no other.

use super::{
    frame_by_frame::{Cockpit, from_the_cockpit},
    *,
};
use crate::{DrawnFor, GlassMapError, OpenMapError};

const NOW: Duration = Duration::from_secs(1);

fn named(id: &str) -> MapView {
    let mut view = above(
        Rect::new(0.0, 0.0, 40.0, 40.0),
        looks(),
        nothing_but(true, false),
    );
    view.id = id.to_owned();
    view
}

fn names(cockpit: &Cockpit) -> Vec<String> {
    let pictures = cockpit.maps.pictures(DrawnFor::Picture);
    let mut names: Vec<_> = pictures.iter().map(|map| map.id.to_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_fifth_map_is_refused_by_name_and_old_ones_give_way() {
    let (mut cockpit, _) = Cockpit::new("bound0", &["https://bound0.test/"], false);
    let mut draw = |now: Duration, ids: &[&str]| {
        let frame = frame_of(ids.iter().map(|id| named(id)).collect());
        let drawn = cockpit.maps.draw(DrawnFor::Picture, now, &frame, 0.5);
        let failed: Vec<_> = cockpit.maps.failed(DrawnFor::Picture).collect();
        (failed.join(" "), names(&cockpit), drawn)
    };
    let (failed, there, refused) = draw(NOW, &["a", "b", "c", "d", "e"]);
    assert_eq!((failed.as_str(), there), ("e", names_of("abcd")));
    let is_e = |id: &str, most| id == "e" && most == 4;
    assert!(matches!(refused, Err(GlassMapError::TooMany { id, most }) if is_e(&id, most)));
    // Those that the frame does not ask for any more go first, and not one that it asks for.
    let (failed, there, drawn) = draw(2 * NOW, &["d", "f", "a"]);
    drawn.expect("there is room");
    assert_eq!(failed, "");
    assert_eq!(there.len(), 4);
    assert!(
        ["a", "d", "f"]
            .iter()
            .all(|id| there.iter().any(|t| t == id))
    );
    let (.., drawn) = draw(3 * NOW, &["g", "h", "a", "f"]);
    drawn.expect("there is room");
    let (_, there, _) = draw(4 * NOW, &["g", "h", "a", "f"]);
    assert_eq!(there, names_of("afgh"));
}

fn names_of(letters: &str) -> Vec<String> {
    letters.chars().map(String::from).collect()
}

/// A map larger than any texture of the device can be.
#[test]
fn a_map_that_the_device_refuses_ends_no_other() {
    let (mut cockpit, _) = Cockpit::new("bound1", &["https://bound1.test/"], false);
    let mut frame = frame_of(vec![named("small"), from_the_cockpit(0.0)]);
    let most = cockpit.gpu.device.limits().max_texture_dimension_2d;
    // In pixels of the frame, which are two for each of the picture.
    frame.sheets[0].maps[1].rect.w = most as f32 * 2.0 + 64.0;
    let mut draw = |now, frame: &UnitFrame| {
        let drawn = cockpit.maps.draw(DrawnFor::Picture, now, frame, 0.5);
        let failed: Vec<_> = cockpit.maps.failed(DrawnFor::Picture).collect();
        (drawn, failed.join(" "), names(&cockpit))
    };
    let (refused, failed, there) = draw(NOW, &frame);
    refused.expect_err("it is too large");
    assert_eq!(
        (failed.as_str(), there),
        ("ahead", vec!["small".to_owned()])
    );
    // It is not tried again at once, and is still named.
    let (drawn, failed, _) = draw(NOW + Duration::from_millis(500), &frame);
    drawn.expect("nothing is tried");
    assert_eq!(failed, "ahead");
    let begun = cockpit.begin(1, &frame);
    let is_ahead = |id: &str, why| id == "ahead" && why == GroundState::Failed;
    assert!(matches!(begun, Err(OpenMapError::NoGroundAhead { id, why }) if is_ahead(&id, why)));
    frame.sheets[0].maps[1].rect.w = RECT.w;
    let drawn = cockpit.maps.draw(DrawnFor::Picture, 3 * NOW, &frame, 0.5);
    drawn.expect("it is tried again");
    assert_eq!(names(&cockpit).len(), 2);
}
