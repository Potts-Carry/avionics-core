// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The screen is where the files of the aircraft have it, or it is not found.

use super::*;

const SIZE: [u16; 2] = [1_000, 500];
const OBJECT: &str = "A\n800\nOBJ\n\nTEXTURE none.png\nPOINT_COUNTS 8 0 0 12
VT -0.4 0.1 0.5 0 0 1 0.0 0.0
VT 0.0 0.1 0.5 0 0 1 1.0 0.0
VT 0.0 0.3 0.5 0 0 1 1.0 1.0
VT -0.4 0.3 0.5 0 0 1 0.0 1.0
VT 0.1 0.1 0.5 0 0 1 0.0 0.0
VT 0.5 0.1 0.5 0 0 1 1.0 0.0
VT 0.5 0.3 0.5 0 0 1 1.0 1.0
VT 0.1 0.3 0.5 0 0 1 0.0 1.0
IDX10 0 1 2 0 2 3 4 5 6 4
IDX 6
IDX 7
ANIM_begin
ATTR_cockpit_device <left> 1 1 1 # a remark
TRIS 0 6
ATTR_cockpit_device <right> 1 1 1
TRIS 6 6
ANIM_end
";
const AIRCRAFT: &str = "I\n1200 Version\nACF\nP _obja/0/_v10_att_body -1
P _obja/0/_v10_att_file_stl ../beside.obj
P _obja/1/_v10_att_body -1
P _obja/1/_v10_att_file_stl deep/screens.obj
P _obja/1/_v10_att_x_acf_prt_ref 0.000000000
P _obja/2/_v10_att_file_stl 
P _obja/3/_v10_att_file_stl gone.obj
P acf/_cgY 0.3
";
const SAME: [&str; 2] = ["none.png", "none.png"];

/// The object with the names that X-Plane has for its screens.
fn screens(object: &str) -> String {
    let named = object.replace("<left>", Bezel::Left.screen());
    named.replace("<right>", Bezel::Right.screen())
}

/// An aircraft in a folder of its own, with something else in its two files.
fn aircraft(change: [&str; 2], screen: [&str; 2]) -> Result<Mesh, ScreenError> {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(folder.path().join("objects/deep")).unwrap();
    let write = |file: &str, text: String| std::fs::write(folder.path().join(file), text).unwrap();
    let [[from, to], [of, by]] = [change, screen];
    assert!(change == SAME || AIRCRAFT.contains(from), "{from}");
    assert!(OBJECT.contains(of), "{of}");
    write("some.acf", AIRCRAFT.replace(from, to));
    write("beside.obj", "VT 1 2 3 0 0 1 0 0\nIDX 0\n".to_owned());
    write("objects/deep/screens.obj", screens(&OBJECT.replace(of, by)));
    Mesh::of_aircraft(&folder.path().join("some.acf"), Bezel::Left)
}

/// An eye a metre behind the middle of the pilot's screen of `OBJECT`. The window is twice as
/// wide as it is high, and shows 2 m by 1 m there.
fn view() -> View {
    let mut aircraft = [0.0; 16];
    let mut projection = [0.0; 16];
    for (place, number) in [(0, 1.0), (5, 1.0), (10, 1.0), (15, 1.0)] {
        aircraft[place] = number;
    }
    // The centre of gravity is a foot up and two aft, and the eye is measured from there.
    aircraft[12] = 0.2;
    aircraft[13] = -(0.2 - 0.304_8);
    aircraft[14] = -(1.5 - 0.609_6);
    for (place, number) in [(0, 1.0), (5, 2.0), (10, -1.0), (11, -1.0), (14, -0.1)] {
        projection[place] = number;
    }
    View {
        aircraft,
        projection,
        centre_ft: [1.0, 2.0],
        window: [0, 1_000, 2_000, 0],
    }
}

fn near(found: Option<[i32; 2]>, [x, y]: [i32; 2]) -> bool {
    found.is_some_and(|[across, up]| (across - x).abs() <= 1 && (up - y).abs() <= 1)
}

#[test]
fn the_texel_under_the_mouse_is_found() {
    let mesh = aircraft(SAME, SAME).unwrap();
    let under = |mouse| mesh.under_mouse(&view(), mouse, SIZE);
    // The screen is 0.4 m by 0.2 m, so 400 by 200 of the window, around its middle.
    for (mouse, texel) in [
        ([1_000, 500], [500, 250]),
        ([802, 402], [5, 5]),
        ([1_100, 590], [750, 475]),
    ] {
        assert!(near(under(mouse), texel), "{mouse:?}: {:?}", under(mouse));
    }
    for beside in [[798, 500], [1_202, 500], [1_000, 398], [1_000, 602]] {
        assert_eq!(under(beside), None, "{beside:?}");
    }
    // The other screen is not this one.
    assert_eq!(under([1_500, 500]), None);
}

#[test]
fn the_other_screen_is_found_by_its_own_name() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("objects")).unwrap();
    std::fs::write(folder.path().join("objects/one.obj"), screens(OBJECT)).unwrap();
    let file = folder.path().join("one.acf");
    std::fs::write(&file, "P _obja/0/_v10_att_file_stl one.obj\n").unwrap();
    let right = Mesh::of_aircraft(&file, Bezel::Right).unwrap();
    assert!(near(
        right.under_mouse(&view(), [1_500, 500], SIZE),
        [500, 250]
    ));
    assert_eq!(right.under_mouse(&view(), [1_000, 500], SIZE), None);
}

#[test]
fn a_head_that_is_turned_sees_the_screen_in_perspective() {
    let mesh = aircraft(SAME, SAME).unwrap();
    let mut view = view();
    let (sine, cosine) = 0.5_f32.sin_cos();
    let [x, y, z] = [view.aircraft[12], view.aircraft[13], view.aircraft[14]];
    // The eye looks to the right by half a radian.
    view.aircraft = [
        [cosine, 0.0, -sine, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [sine, 0.0, cosine, 0.0],
        [cosine * x + sine * z, y, cosine * z - sine * x, 1.0],
    ]
    .concat()
    .try_into()
    .unwrap();
    // A point beside the middle by `right` metres, a metre before the body, is there.
    for (right, texel) in [(0.0, 500), (-0.15, 125), (0.15, 875)] {
        let across = (right - 0.5_f32.tan()) / (1.0 + right * 0.5_f32.tan());
        let mouse = [(1_000.0 * (1.0 + across)).round() as i32, 500];
        let found = mesh.under_mouse(&view, mouse, SIZE);
        assert!(near(found, [texel, 250]), "{right}: {found:?}");
    }
    // What is behind the eye is not seen.
    view.aircraft[14] += 10.0;
    let any = (0..2_000).step_by(20);
    let mut any = any.filter_map(|x| mesh.under_mouse(&view, [x, 500], SIZE));
    assert_eq!(any.next(), None);
}

#[test]
fn a_picture_that_is_not_the_window_is_left_alone() {
    let mesh = aircraft(SAME, SAME).unwrap();
    let mut two_monitors = view();
    two_monitors.window = [0, 1_000, 4_000, 0];
    assert_eq!(mesh.under_mouse(&two_monitors, [2_000, 500], SIZE), None);
    let mut nothing = view();
    nothing.window = [0; 4];
    assert_eq!(mesh.under_mouse(&nothing, [0, 0], SIZE), None);
    nothing = view();
    nothing.projection = [0.0; 16];
    assert_eq!(mesh.under_mouse(&nothing, [1_000, 500], SIZE), None);
}

#[test]
fn a_screen_that_cannot_be_placed_is_refused() {
    let turns = ["ANIM_begin", "ANIM_begin\nANIM_rotate_begin 1 0 0 x"];
    let inner = ["ANIM_begin", "ANIM_begin\nANIM_trans 0 0 0\nANIM_begin"];
    for mesh in [
        aircraft(["prt_ref 0.0", "prt_ref 0.5"], SAME),
        aircraft(["1/_v10_att_body -1", "1/_v10_att_body 3"], SAME),
        aircraft(SAME, turns),
        aircraft(SAME, inner),
    ] {
        assert!(matches!(mesh, Err(ScreenError::Moved)), "{mesh:?}");
    }
    for broken in [
        "TRIS 0 600",
        "TRIS 0 5",
        "TRIS 0",
        "TRIS 1 18446744073709551615",
    ] {
        let mesh = aircraft(SAME, ["TRIS 0 6", broken]);
        assert!(matches!(mesh, Err(ScreenError::Broken)), "{mesh:?}");
    }
    let without = [["gone.obj", ""], ["<left>", "ANOTHER"]];
    let [change, screen] = without;
    let nowhere = aircraft(change, screen);
    assert!(matches!(nowhere, Err(ScreenError::Nowhere)), "{nowhere:?}");
    let gone = Mesh::of_aircraft(Path::new("no/such.acf"), Bezel::Left);
    assert!(matches!(gone, Err(ScreenError::Read { .. })), "{gone:?}");
}

#[test]
fn what_moved_before_the_screen_does_not_move_it() {
    let before = "ANIM_begin\nANIM_rotate 1 0 0 0 9 x\nANIM_end\nANIM_begin";
    let mesh = aircraft(SAME, ["ANIM_begin", before]);
    assert!(mesh.is_ok(), "{mesh:?}");
}
