// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The lists of names.

use crate::{Form, Names, NamesError};

const LIST: &str = "# names\n\nspeed_kt\tnumber\nis_on\tflag\n";

fn parse(text: &str) -> Names {
    Names::parse(text).expect("a list")
}

#[test]
fn a_list_may_only_grow_and_rename() {
    let before = parse(LIST);
    let check = |text: &str| parse(text).check_against(&before);
    assert_eq!(check(LIST), Ok(()));
    assert_eq!(check(&format!("{LIST}new\twhole\n")), Ok(()));
    let renamed = "speed_kt\tnumber\tias_kt\nis_on\tflag\nias_kt\tnumber\n";
    assert_eq!(check(renamed), Ok(()));
    let back = before.check_against(&parse(renamed));
    assert_eq!(back, Err(NamesError::Changed("speed_kt".to_owned())));
    for (changed, name) in [
        ("is_on\tflag\n", "speed_kt"),
        ("speed_kt\tnumber\n", "is_on"),
        ("speed_kt\twhole\nis_on\tflag\n", "speed_kt"),
        ("speed_kt\tnumber\nnew\tflag\nis_on\tflag\n", "is_on"),
    ] {
        assert_eq!(check(changed), Err(NamesError::Changed(name.to_owned())));
    }
}

#[test]
fn a_name_is_followed_to_what_it_is_called_today() {
    let names = parse("a\tflag\tb\nb\tflag\tc\nc\tflag\n");
    assert_eq!(
        ["a", "b", "c", "other"].map(|name| names.today(name)),
        ["c", "c", "c", "other"]
    );
    let used = names.used();
    assert_eq!(
        (used.len(), used[0].name.as_str(), used[0].form),
        (1, "c", Form::Flag)
    );
}

#[test]
fn a_list_that_makes_no_sense_is_refused() {
    let wrong = |text: &str| Names::parse(text).expect_err("no list");
    for line in [
        "a",
        "a\t",
        "a\tfloat",
        "\tflag",
        "a\tflag\t",
        "a\tflag\tb\tc",
        "a flag",
    ] {
        assert_eq!(wrong(line), NamesError::Line(line.to_owned()));
    }
    assert_eq!(wrong("a\tflag\na\tflag"), NamesError::Twice("a".to_owned()));
    let renamed = NamesError::Renamed("a".to_owned());
    assert_eq!(wrong("a\tflag\tb"), renamed, "to nothing");
    assert_eq!(wrong("a\tflag\tb\nb\twhole"), renamed, "to another form");
    assert_eq!(wrong("a\tflag\tb\nb\tflag\ta"), renamed, "in a circle");
}

/// Git may give the files other line endings on another system.
#[test]
fn the_digest_is_of_what_the_list_says() {
    let digest = parse(LIST).digest();
    assert_eq!(parse(&LIST.replace('\n', "\r\n")).digest(), digest);
    assert_eq!(parse("speed_kt\tnumber\nis_on\tflag").digest(), digest);
    assert_ne!(parse("is_on\tflag\nspeed_kt\tnumber").digest(), digest);
    assert_ne!(parse("speed_kt\tnumber\nis_o\tflag").digest(), digest);
}
