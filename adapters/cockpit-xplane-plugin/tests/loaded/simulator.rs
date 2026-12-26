// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! X-Plane with the plugin in it.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;

use cockpit_xplane::Bezel;
use libloading::Library;

/// The newest library `name` that cargo made for this test. It leaves some in folders of their own,
/// beside the one this test is in.
fn built(name: &str) -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let mut found = Vec::new();
    for folder in test.ancestors().skip(1).take(5) {
        let own = std::fs::read_dir(folder).unwrap();
        let own = own.map(|entry| entry.unwrap().path().join("out").join(name));
        let beside = ["", "examples"].map(|under| folder.join(under).join(name));
        let all = own.chain(beside).filter(|path| path.is_file());
        found.extend(all.map(|path| (path.metadata().unwrap().modified().unwrap(), path)));
    }
    let newest = found.into_iter().max();
    newest.unwrap_or_else(|| panic!("{name} is not built")).1
}

/// Calls a function of a library by its name.
macro_rules! call {
    ($library:expr, $name:literal, ($($kind:ty),*) -> $gives:ty, $($value:expr),*) => {
        unsafe {
            let function = $library
                .get::<unsafe extern "C" fn($($kind),*) -> $gives>($name)
                .unwrap();
            function($($value),*)
        }
    };
}

const SETTINGS: &str = "deck.txt";

/// X-Plane with the plugin in it. The plugin is unloaded first.
pub(crate) struct XPlane {
    plugin: Library,
    xplm: Library,
    opengl: Library,
    folder: tempfile::TempDir,
    /// The name and the signature that the plugin gives itself.
    pub(crate) texts: [String; 2],
}

impl XPlane {
    /// Loads the plugin with these `settings` beside it.
    pub(crate) fn start(settings: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let copy = |from: &str, to: &str| {
            let to = folder.path().join(to);
            std::fs::copy(built(from), &to).unwrap();
            to
        };
        let xplm = copy("xplm_stand_in.dll", "XPLM_64.dll");
        let opengl = copy("opengl_stand_in.dll", "opengl32.dll");
        let plugin = copy("cockpit_xplane_plugin.dll", "a deck.xpl");
        std::fs::write(folder.path().join(SETTINGS), settings).unwrap();
        // SAFETY: no other thread of this process reads its environment now.
        unsafe { std::env::set_var("STAND_IN_PLUGIN", &plugin) }
        // As in X-Plane, these libraries are there before any plugin, which gets them by name.
        let opengl = unsafe { Library::new(opengl) }.unwrap();
        let xplm = unsafe { Library::new(xplm) }.unwrap();
        let plugin = unsafe { Library::new(plugin) }.unwrap();
        let mut texts = [[0 as c_char; 256]; 3];
        let [name, signature, description] = &mut texts;
        type Text = *mut c_char;
        let started = call!(plugin, b"XPluginStart", (Text, Text, Text) -> c_int,
            name.as_mut_ptr(), signature.as_mut_ptr(), description.as_mut_ptr());
        assert_eq!(started, 1);
        assert!(texts.iter().all(|text| text[0] != 0 && text.contains(&0)));
        let read = |text: &[c_char; 256]| {
            let text = unsafe { CStr::from_ptr(text.as_ptr()) };
            text.to_str().unwrap().to_owned()
        };
        let [name, signature, _] = &texts;
        Self {
            texts: [read(name), read(signature)],
            plugin,
            xplm,
            opengl,
            folder,
        }
    }

    /// Adds a line to the settings, which hold when the plugin is enabled next.
    pub(crate) fn set(&self, line: &str) {
        let file = self.folder.path().join(SETTINGS);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(file, format!("{text}{line}\n")).unwrap();
    }

    pub(crate) fn enable(&self) {
        let enabled = call!(self.plugin, b"XPluginEnable", () -> c_int,);
        assert_eq!(enabled, 1, "{}", self.log());
    }

    pub(crate) fn disable(&self) {
        call!(self.plugin, b"XPluginDisable", () -> (),);
    }

    pub(crate) fn stop(&self) {
        call!(self.plugin, b"XPluginStop", () -> (),);
    }

    /// Whether the plugin drew each display in a frame. If it did, X-Plane has to show it.
    pub(crate) fn frame(&self) -> [bool; 2] {
        call!(self.xplm, b"stand_in_frame", () -> (),);
        Bezel::ALL.map(|bezel| {
            let device = bezel.device();
            let drew = call!(self.xplm, b"stand_in_draw", (c_int) -> c_int, device) == 0;
            let shown = call!(self.opengl, b"stand_in_shown", () -> c_int,) == 1;
            assert_eq!(drew, shown, "the {bezel} is black, or not left as it was");
            drew
        })
    }

    /// The first byte of the picture that came into a texture last for the display of this size. The
    /// two are of different widths.
    pub(crate) fn shade(&self, [width, _]: [u16; 2]) -> c_int {
        call!(self.opengl, b"stand_in_shade", (c_int) -> c_int, c_int::from(width))
    }

    /// How many pictures the plugin has tried to put in a texture.
    pub(crate) fn pictures(&self) -> c_int {
        call!(self.opengl, b"stand_in_pictures", () -> c_int,)
    }

    /// Whether OpenGL has all that a shared picture needs, and whether the graphics processor is
    /// done with everything.
    pub(crate) fn shares(&self, shares: bool, idle: bool) {
        let (shares, idle) = (c_int::from(shares), c_int::from(idle));
        call!(self.opengl, b"stand_in_shares", (c_int, c_int) -> (), shares, idle);
    }

    /// What OpenGL was asked about shared textures since this was last called.
    pub(crate) fn events(&self) -> String {
        let mut text = vec![0_u8; 256 << 10];
        let length = call!(self.opengl, b"stand_in_events", (*mut u8, usize) -> usize,
            text.as_mut_ptr(), text.len());
        String::from_utf8(text[..length].to_vec()).unwrap()
    }

    /// The texture that was bound last.
    pub(crate) fn bound(&self) -> c_int {
        call!(self.xplm, b"stand_in_bound", () -> c_int,)
    }

    /// Has OpenGL take pixels from a buffer of its own, or from memory.
    pub(crate) fn buffer(&self, has_buffer: bool) {
        let has_buffer = c_int::from(has_buffer);
        call!(self.opengl, b"stand_in_buffer", (c_int) -> (), has_buffer);
    }

    /// Puts the mouse over a texel of a display, or with a negative one beside all.
    pub(crate) fn mouse(&self, bezel: Bezel, x: c_int, y: c_int) {
        let device = bezel.device();
        call!(self.xplm, b"stand_in_mouse", (c_int, c_int, c_int) -> (), device, x, y);
    }

    /// Puts the mouse on the desktop, and X-Plane does not say what it is over.
    pub(crate) fn pointer(&self, [x, y]: [c_int; 2]) {
        call!(self.xplm, b"stand_in_pointer", (c_int, c_int) -> (), x, y);
    }

    /// 1 if the invisible window took the button, -1 if there was none.
    pub(crate) fn click(&self, status: c_int) -> c_int {
        call!(self.xplm, b"stand_in_click", (c_int) -> c_int, status)
    }

    pub(crate) fn wheel(&self, clicks: c_int) -> c_int {
        call!(self.xplm, b"stand_in_wheel", (c_int) -> c_int, clicks)
    }

    /// Whether the plugin took the button on X-Plane's enlarged screen of a display.
    pub(crate) fn touch(&self, bezel: Bezel, [x, y]: [c_int; 2], status: c_int) -> bool {
        let device = bezel.device();
        call!(self.xplm, b"stand_in_touch", (c_int, c_int, c_int, c_int) -> c_int,
            device, x, y, status)
            == 1
    }

    /// The user's aircraft has its screens on a wall a metre before the eye: each 0.4 m wide and
    /// 0.3 m high, the left one in the middle of what it sees, the right one 0.5 m beside it.
    pub(crate) fn own_aircraft(&self) {
        let folder = self.folder.path();
        let mut object = String::new();
        for x in [0.0, 0.5] {
            let [left, right] = [x - 0.2, x + 0.2];
            object += &format!(
                "VT {left} -0.15 0 0 0 1 0 0\nVT {right} -0.15 0 0 0 1 1 0\n\
                 VT {right} 0.15 0 0 0 1 1 1\nVT {left} 0.15 0 0 0 1 0 1\n"
            );
        }
        object += "IDX10 0 1 2 0 2 3 4 5 6 4\nIDX 6\nIDX 7\n";
        for (first, bezel) in [(0, Bezel::Left), (6, Bezel::Right)] {
            let screen = bezel.screen();
            object += &format!("ATTR_cockpit_device {screen} 1 1 1\nTRIS {first} 6\n");
        }
        std::fs::create_dir(folder.join("objects")).unwrap();
        std::fs::write(folder.join("objects/wall.obj"), object).unwrap();
        let file = folder.join("own.acf");
        std::fs::write(&file, "P _obja/0/_v10_att_file_stl wall.obj\n").unwrap();
        let file = CString::new(file.to_str().unwrap()).unwrap();
        call!(self.xplm, b"stand_in_file", (*const c_char) -> (), file.as_ptr());
    }

    /// Loads an aircraft that has the displays or not, with so much of their voltage.
    pub(crate) fn aircraft(&self, fitted: bool, volts: f32) {
        let fitted = c_int::from(fitted);
        call!(self.xplm, b"stand_in_aircraft", (c_int, f32) -> (), fitted, volts);
        let user = std::ptr::null_mut::<c_void>();
        call!(self.plugin, b"XPluginReceiveMessage", (c_int, c_int, *mut c_void) -> (),
            0, 102, user);
    }

    /// The aircraft is placed at an airport, as when a flight begins.
    pub(crate) fn new_flight(&self) {
        let nothing = std::ptr::null_mut::<c_void>();
        call!(self.plugin, b"XPluginReceiveMessage", (c_int, c_int, *mut c_void) -> (),
            0, 103, nothing);
    }

    /// Whether X-Plane goes on with a phase of the command `name` of a display.
    pub(crate) fn command(&self, bezel: Bezel, name: &str, phase: c_int) -> bool {
        self.any_command(&format!("{}{name}", bezel.keys()), phase)
    }

    /// Whether X-Plane goes on with a phase of a command by its whole name.
    pub(crate) fn any_command(&self, name: &str, phase: c_int) -> bool {
        let name = CString::new(name).unwrap();
        call!(self.xplm, b"stand_in_command", (*const c_char, c_int) -> c_int,
            name.as_ptr(), phase)
            == 1
    }

    /// Engages the servos or not, and tells whether they are engaged.
    pub(crate) fn servos(&self, engage: bool) -> bool {
        call!(self.xplm, b"stand_in_servos", (c_int) -> c_int, c_int::from(engage)) == 1
    }

    pub(crate) fn pause(&self, paused: bool) {
        call!(self.xplm, b"stand_in_pause", (c_int) -> (), c_int::from(paused));
    }

    /// The number that the plugin offers as the dataref `name`, or 0.
    pub(crate) fn number(&self, name: &str) -> c_int {
        let name = CString::new(name).unwrap();
        call!(self.xplm, b"stand_in_number", (*const c_char) -> c_int, name.as_ptr())
    }

    /// Another deck's plugin offers its number of the run.
    pub(crate) fn others(&self, number: c_int) {
        call!(self.xplm, b"stand_in_others", (c_int) -> (), number);
    }

    /// How many things of the plugin are left, and how often it did wrong.
    pub(crate) fn left(&self) -> (u64, u64) {
        let left = call!(self.xplm, b"stand_in_left", () -> u64,);
        (left >> 32, left & u64::from(u32::MAX))
    }

    pub(crate) fn log(&self) -> String {
        let mut text = vec![0_u8; 256 << 10];
        let length = call!(self.xplm, b"stand_in_log", (*mut u8, usize) -> usize,
            text.as_mut_ptr(), text.len());
        String::from_utf8(text[..length].to_vec()).unwrap()
    }
}

impl Drop for XPlane {
    /// X-Plane unloads no plugin that has not stopped. After a test that fails this one would go
    /// with its thread, where Windows lets no other thread end that it waits for, and nobody would
    /// hear what has failed.
    fn drop(&mut self) {
        self.stop();
    }
}
