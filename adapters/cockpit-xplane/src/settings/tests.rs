// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A deck is taken as it says, or not at all.

use super::*;

const DECK: &str = "# About.\n\nname = A deck # of ours\nport= 48100\n\
    display = left 1024 768\ndisplay = right 1920 1200\nleaves = nvol* menu\n";

#[test]
fn a_deck_is_read() {
    let settings = Settings::read(DECK).unwrap();
    assert_eq!((settings.name.as_str(), settings.port), ("A deck", 48_100));
    let shown = |bezel, size| Shown { bezel, size };
    let left = shown(Bezel::Left, [1_024, 768]);
    let right = shown(Bezel::Right, [1_920, 1_200]);
    assert_eq!(settings.displays, [left, right]);
    let commands = Commands::chosen(None, &["nvol*", "menu"]).unwrap();
    assert_eq!(settings.commands, commands);
    assert!(!settings.flies);
    let flies = Settings::read(&DECK.replace("# About.", "autopilot = yes"));
    assert!(flies.unwrap().flies);
    assert!(!settings.instants);
    for (said, wanted) in [("yes", true), ("no", false)] {
        let text = DECK.replace("# About.", &format!("instants = {said}"));
        assert_eq!(Settings::read(&text).unwrap().instants, wanted);
    }
    // A file may have been written on Windows.
    assert_eq!(Settings::read(&DECK.replace('\n', "\r\n")), Ok(settings));
}

#[test]
fn a_deck_that_names_no_keys_takes_all_and_one_may_take_few() {
    let with = |keys| Settings::read(&DECK.replace("leaves = nvol* menu", keys)).unwrap();
    let chosen = |takes, leaves| Commands::chosen(takes, leaves).unwrap();
    assert_eq!(with("").commands, chosen(None, &[]));
    let few = with("takes = softkey* ent\nleaves = softkey3");
    assert_eq!(
        few.commands,
        chosen(Some(&["softkey*", "ent"]), &["softkey3"])
    );
    assert_eq!(with("takes =").commands.all(), []);
}

#[test]
fn what_cannot_be_is_said_with_its_line() {
    let wrong = |line, setting| SettingsError::Wrong { line, setting };
    let long = format!("name = {}", "a".repeat(33));
    for (from, to, error) in [
        ("name = A deck", "name =", wrong(3, "name")),
        ("name = A deck", &long, wrong(3, "name")),
        ("name = A deck", "name = A\tdeck", wrong(3, "name")),
        ("48100", "0", wrong(4, "port")),
        ("48100", "65536", wrong(4, "port")),
        ("left 1024", "middle 1024", wrong(5, "display")),
        ("left 1024", "left 0", wrong(5, "display")),
        ("1920 1200", "1920 4097", wrong(6, "display")),
        ("1920 1200", "1920", wrong(6, "display")),
        ("1920 1200", "1920 1200 60", wrong(6, "display")),
        ("right 1920", "left 1920", SettingsError::Twice(6)),
        ("# About.", "instants = 1", wrong(1, "instants")),
        ("# About.", "port = 5", SettingsError::Twice(4)),
        ("# About.", "leaves = ent", SettingsError::Twice(7)),
        (
            "# About.",
            "takes = ent\ntakes = ent",
            SettingsError::Twice(2),
        ),
        ("# About.", "name = B", SettingsError::Twice(3)),
        ("# About.", "autopilot = on", wrong(1, "autopilot")),
        (
            "# About.",
            "autopilot = no\nautopilot = no",
            SettingsError::Twice(2),
        ),
        ("# About.", "colour = red", SettingsError::Unknown(1)),
        ("# About.", "about", SettingsError::Unknown(1)),
        ("name = A deck", "", SettingsError::Missing("name")),
        ("port= 48100", "", SettingsError::Missing("port")),
        (" menu", " men", SettingsError::NoKey("men".to_owned())),
    ] {
        assert!(DECK.contains(from), "{from}");
        assert_eq!(Settings::read(&DECK.replace(from, to)), Err(error), "{to}");
    }
    let none = Settings::read("name = A deck\nport = 1\n");
    assert_eq!(none, Err(SettingsError::Missing("display")));
}
