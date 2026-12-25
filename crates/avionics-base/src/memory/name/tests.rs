// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::string::ToString;

use super::*;

type Five = Name<5>;

fn name(text: &str) -> Five {
    Five::new(text).expect("it fits")
}

#[test]
fn text_that_does_not_fit_is_refused_and_not_cut() {
    assert_eq!(name("KILGX"), "KILGX");
    assert_eq!(Five::new("KILGXY"), Err(Full));
    // Two bytes each: the third does not fit whole.
    assert_eq!(name("éé"), "éé");
    assert_eq!(Five::new("ééé"), Err(Full));
    assert_eq!(Name::<0>::new(""), Ok(Name::EMPTY));
}

#[test]
fn text_of_several_pieces_is_whole_or_not_there() {
    let vor = |ident: &str| Five::written(format_args!("V {ident}"));
    assert_eq!(vor("DQO"), Ok(name("V DQO")));
    assert_eq!(vor("DQOX"), Err(Full));
}

#[test]
fn it_reads_and_compares_as_its_text() {
    assert_eq!(name("ab").to_string(), "ab");
    assert_eq!(
        std::format!("{:>4}|{:?}", name("ab"), name("ab")),
        "  ab|\"ab\""
    );
    assert!(name("ab").starts_with('a') && Five::default().is_empty());
    assert!(name("") < name("a") && name("ab") < name("b"));
}

#[test]
fn it_is_stored_as_a_string_is_and_one_too_long_is_refused() {
    for text in ["", "KILG", "é\"\n"] {
        let bytes = postcard::to_stdvec(text).expect("bytes");
        assert_eq!(postcard::to_stdvec(&name(text)).expect("bytes"), bytes);
        assert_eq!(postcard::from_bytes(&bytes), Ok(name(text)));
        let json = serde_json::to_string(text).expect("text");
        assert_eq!(serde_json::to_string(&name(text)).expect("text"), json);
        assert_eq!(
            serde_json::from_str::<Five>(&json).expect("a name"),
            name(text)
        );
    }
    let bytes = postcard::to_stdvec("KILGXY").expect("bytes");
    assert!(postcard::from_bytes::<Five>(&bytes).is_err());
    let error = serde_json::from_str::<Five>("\"KILGXY\"").expect_err("too long");
    assert!(error.to_string().contains("no room left"), "{error}");
}
