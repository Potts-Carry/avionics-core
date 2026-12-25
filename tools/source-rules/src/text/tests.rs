// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

#[test]
fn a_source_file_names_its_licence_first() {
    let named = |file: &str, text: &str| licence(Path::new(file), text).is_none();
    assert!(named("a.rs", &format!("// {LICENCE}\n")));
    assert!(named("a.toml", &format!("# {LICENCE}\n")));
    assert!(named("a.py", &format!("# {LICENCE}\n")));
    assert!(!named("a.js", "let a = 1;\n"));
    assert!(named(
        "a.sh",
        &format!("#!/usr/bin/env bash\n# {LICENCE}\n")
    ));
    assert!(named("a.md", "# Title\n"));
    assert!(named("LICENSE", ""));
    assert!(!named("a.rs", ""));
    assert!(!named("a.rs", &format!("\n// {LICENCE}\n")));
    assert!(!named("a.rs", &format!("// {LICENCE} WITH x\n")));
    assert!(!named(
        "a.rs",
        "// SPDX-License-Identifier: AGPL-3.0-only\n"
    ));
    assert!(!named("a.sh", "#!/usr/bin/env bash\nset -e\n"));
}

#[test]
fn a_list_has_remarks_and_any_case() {
    assert_eq!(words("# why\nAcme\n\n  AB  \n"), ["acme", "ab"]);
}

#[test]
fn foreign_words_are_found_in_text_and_in_paths() {
    let words = words("abc\nlongname\n");
    let found = |file: &str, text: &str| {
        foreign(Path::new(file), text, &words)
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>()
    };
    assert_eq!(found("a.rs", "x\nABC 12\nAbc1200\nx_abc_y\n"), [2, 3, 4]);
    assert_eq!(found("a.rs", "MyLongNameUnit\n"), [1]);
    assert_eq!(
        found("a.rs", "AbcMode\nUnitAbc3\nABCMode\nunitABC\nabcMode\n"),
        [1, 2, 3, 4, 5]
    );
    assert_eq!(found("abc.rs", ""), [1]);
    assert_eq!(
        found("a.rs", "abcess xabc 9abc ABCESS XABC Abcess\n"),
        [0_usize; 0]
    );
}

#[test]
fn a_number_does_not_make_a_word_long() {
    let words = words("k 1000\nk1000\n");
    let found = |text: &str| !foreign(Path::new("a.rs"), text, &words).is_empty();
    for text in ["the K 1000", "K1000", "K1000X", "MyK1000Unit", "k1000_page"] {
        assert!(found(text), "{text}");
    }
    for text in ["back 1000 feet", "BACK 1000", "back1000"] {
        assert!(!found(text), "{text}");
    }
}
