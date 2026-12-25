// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn read(text: &str) -> Scanned {
    scan(Path::new("f.rs"), text)
}

fn names(scanned: &Scanned) -> Vec<String> {
    scanned.tags.iter().map(|t| t.path.join("::")).collect()
}

fn only(text: &str) -> Finding {
    let scanned = read(text);
    assert!(scanned.tags.is_empty(), "{text}: {:?}", scanned.tags);
    assert_eq!(scanned.findings.len(), 1, "{text}: {:?}", scanned.findings);
    scanned.findings.into_iter().next().unwrap()
}

#[test]
fn tests_are_found_under_modules_attributes_comments_and_blank_lines() {
    let text = "mod a {\n  mod b;\n  mod tests {\n    fn x() { if true {} }\n\
                /// [2: CNS-001]\n\n    // note\n    #[tokio::test(flavor = \"x\")]\n\
                pub(crate) async fn one() {}\n  }\n}\n\
                #[test] /// [2: CNS-002]\nfn two() {}\n\
                /// [2: CNS-003]\n#[test] fn three() {}\n";
    let scanned = read(text);
    assert!(scanned.findings.is_empty(), "{:?}", scanned.findings);
    assert_eq!(names(&scanned), ["a::tests::one", "two", "three"]);
}

#[test]
fn a_tag_on_anything_but_a_test_is_reported() {
    for text in [
        "/// [2: CNS-001]\nfn helper() {}",
        "/// [2: CNS-001]\npub const fn helper() {}",
        "/// [2: CNS-001]\nstruct S;",
        "/// [2: CNS-001]\nconst C: u8 = 0;",
        "/// [2: CNS-001]\nmod tests { #[test] fn t() {} }",
        "#[test]\nfn t() {} /// [2: CNS-001]",
        "mod m {\n/// [2: CNS-001]\n}\n#[test] fn t() {}",
        "/// [2: CNS-001]\n#[rstest]\nfn t() {}",
        "/// [2: CNS-001]\nmake_test!(name);",
        "cases! {\n/// [2: CNS-001]\nname => 1,\n}",
    ] {
        assert!(matches!(only(text), Finding::TagNotOnTest { .. }), "{text}");
    }
}

#[test]
fn a_tag_where_no_function_exists_is_reported() {
    for text in [
        "macro_rules! m { ($n:ident) => {\n/// [2: CNS-001]\n#[test] fn $n() {} } }",
        "macro_rules! m ( () => {\n/// [2: CNS-001]\n#[test] fn t() {} } );",
        "/** [2: CNS-001] */\n#[test]\nfn t() {}",
        "//! Tests for [2: CNS-001-003].\n",
        "/*! [2: CNS-001] */",
        "#[doc = \"[2: CNS-001]\"]\n#[test]\nfn t() {}",
        "#[cfg_attr(test, doc = \"[2: CNS-001]\")]\nfn t() {}",
    ] {
        assert!(matches!(only(text), Finding::HiddenTag { .. }), "{text}");
    }
}

#[test]
fn a_path_attribute_is_reported_with_or_without_a_tag() {
    for text in [
        "#[path = \"x.rs\"]\nmod y;",
        "#[cfg_attr(unix, path = \"x.rs\")]\nmod y;",
    ] {
        assert!(
            matches!(only(text), Finding::PathAttribute { .. }),
            "{text}"
        );
    }
}

#[test]
fn text_that_opens_like_a_tag_must_read_as_one() {
    for tag in [
        "[2: CNS-1]",
        "[2:CNS-001]",
        "[2： CNS-001]",
        "[2: CNS-001 to nothing]",
        "[2: CNS-001,",
    ] {
        let text = format!("/// {tag}\n#[test]\nfn t() {{}}");
        assert!(
            matches!(only(&text), Finding::UnreadableTag { .. }),
            "{tag}"
        );
    }
}

#[test]
fn a_picture_is_named_only_in_its_one_form() {
    let scanned = read("/// Picture a.png [2: CNS-001]\n#[test]\nfn t() {}");
    let picture = scanned.tags.first().and_then(|t| t.picture.clone());
    assert_eq!(picture, Some(PathBuf::from("a.png")));
    for doc in [
        "Picture a.png",
        "[2: CNS-001] Picture a.png",
        "picture a.png [2: CNS-001]",
        "Picture shot.jpg [2: CNS-001]",
        "Picture shot [2: CNS-001]",
        "[2: CNS-001] shot.JPEG",
    ] {
        let text = format!("/// {doc}\n#[test]\nfn t() {{}}");
        assert!(
            matches!(only(&text), Finding::MisplacedPicture { .. }),
            "{doc}"
        );
    }
}

#[test]
fn source_text_inside_strings_is_not_code() {
    let scanned = read("const S: &str = r#\"\n/// [2: CNS-001]\n#[path = \"x\"]\n\"#;");
    assert!(scanned.tags.is_empty() && scanned.findings.is_empty());
}
