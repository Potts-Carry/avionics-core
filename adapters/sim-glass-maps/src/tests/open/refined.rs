// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How long the engine still refines a map after its last tile has come.

use super::*;

/// The pictures alone do not show it: a fast engine may have nothing coarse left before its time.
#[test]
fn a_map_is_not_called_whole_before_the_engine_has_had_its_time() {
    /// Less than the engine is given, for the clocks are read one after the other.
    const NEARLY: Duration = Duration::from_millis(650);
    let (world, line) = lake_world("open12", false);
    let asked = Arc::clone(&line.asked);
    let requests = || asked.lock().expect("no panic").values().sum::<usize>();
    let supply = Supply::of(line, &["https://open12.test/"], world.sources(), None);
    let mut engine = Engine::new_blocking(supply).expect("an engine");
    let view = above(RECT, looks(), nothing_but(true, true));
    let begun = Instant::now();
    let (mut before, mut known, mut last) = (begun, requests(), begun);
    loop {
        let now = Instant::now();
        let drawn = engine.draw(0, std::slice::from_ref(&view), 1.0);
        // The request was made after the drawing before this one had begun.
        if requests() != known {
            (known, last) = (requests(), before);
        }
        if drawn.expect("it draws").progress == Progress::Whole {
            let since = now.duration_since(last);
            assert!(since >= NEARLY, "whole {since:?} after a request");
            break;
        }
        assert!(begun.elapsed() < PATIENCE, "it is never whole");
        before = now;
        thread::sleep(Duration::from_millis(5));
    }
    assert!(last > begun, "the map asks for tiles");
}
