// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::path::Path;

use rows::Finding;

use crate::fixture::{Fixture, TESTS, row};

#[test]
fn a_tag_may_only_cite_rows_that_exist() {
    let fixture = Fixture::new("no_such_row");
    fixture.write(
        "src/src/lib.rs",
        TESTS.replace("2: CNS-001]", "2: CNS-001, 009]"),
    );
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [Finding::NoSuchRow { row: r, .. }] if *r == row(9)),
        "{findings:?}"
    );
}

/// Ignored and compiled-out tests are both simply absent from the report.
#[test]
fn a_tagged_test_absent_from_the_run_fails() {
    for (name, attribute) in [
        ("ignored", "#[ignore]\n#[test]\nfn a"),
        ("compiled_out", "#[cfg(any())]\n#[test]\nfn a"),
    ] {
        let fixture = Fixture::new(name);
        fixture.write("src/src/lib.rs", TESTS.replace("#[test]\nfn a", attribute));
        fixture.report("2000-01-01T00:00:00Z", &[("tests::b", "")]);
        let findings = fixture.findings();
        assert!(
            matches!(findings.as_slice(), [
                Finding::DidNotRun { test, .. },
                Finding::NoEvidence { .. },
            ] if test == "p tests::a"),
            "{findings:?}"
        );
    }
}

#[test]
fn two_tagged_tests_of_one_name_fail() {
    let fixture = Fixture::new("same_name");
    let twin = "mod tests {\n/// [2: CNS-001]\n#[test]\nfn a() {}\n}\n";
    fixture.write("src/src/lib.rs", format!("{TESTS}{twin}"));
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [Finding::SameName { .. }]),
        "{findings:?}"
    );
}

#[test]
fn a_tag_on_a_function_that_is_not_a_test_fails() {
    let fixture = Fixture::new("helper");
    let helper = "/// [2: CNS-001]\nfn helper() {}\n";
    fixture.write("src/src/lib.rs", format!("{TESTS}{helper}"));
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [Finding::TagNotOnTest { place }] if place.line == 10),
        "{findings:?}"
    );
}

/// The findings once `added` follows the complete tests in the fixture's library.
fn appended(name: &str, added: &str) -> Vec<Finding> {
    let fixture = Fixture::new(name);
    fixture.write("src/src/lib.rs", format!("{TESTS}{added}"));
    fixture.findings()
}

#[test]
fn a_tag_inside_a_macro_fails() {
    let added = "macro_rules! m {\n() => {\n/// [2: CNS-001]\n#[test]\nfn t() {}\n};\n}\n";
    let findings = appended("macro_rules", added);
    assert!(
        matches!(findings.as_slice(), [Finding::HiddenTag { .. }]),
        "{findings:?}"
    );
    let findings = appended("macro_call", "/// [2: CNS-001]\nmake_test!(t);\n");
    assert!(
        matches!(findings.as_slice(), [Finding::TagNotOnTest { .. }]),
        "{findings:?}"
    );
}

#[test]
fn a_path_module_fails() {
    let findings = appended("path_module", "#[path = \"other.rs\"]\nmod moved;\n");
    assert!(
        matches!(findings.as_slice(), [Finding::PathAttribute { .. }]),
        "{findings:?}"
    );
}

#[test]
fn a_malformed_or_inner_doc_tag_fails() {
    let findings = appended("malformed", "/// [2:CNS-001]\n#[test]\nfn c() {}\n");
    assert!(
        matches!(findings.as_slice(), [Finding::UnreadableTag { .. }]),
        "{findings:?}"
    );
    let findings = appended("inner_doc", "mod m {\n//! [2: CNS-001]\n}\n");
    assert!(
        matches!(findings.as_slice(), [Finding::HiddenTag { .. }]),
        "{findings:?}"
    );
}

#[test]
fn a_tagged_test_outside_any_target_fails() {
    let test = "/// [2: CNS-001]\n#[test]\nfn x() {}\n";
    for (name, file) in [("bench", "src/benches/b.rs"), ("no_package", "loose/t.rs")] {
        let fixture = Fixture::new(name);
        fixture.write(file, test);
        let mut args = fixture.args();
        if file.starts_with("loose") {
            args.src.push(fixture.dir.join("loose"));
        }
        let findings = rows::job::run_blocking(&args).unwrap().outcome.findings;
        assert!(
            matches!(findings.as_slice(), [Finding::TagOutsideTarget { .. }]),
            "{findings:?}"
        );
    }
}

#[test]
fn a_module_folder_called_target_is_read_and_cargo_output_is_not() {
    let fixture = Fixture::new("target_folder");
    let stray = "/// [2: CNS-001]\nfn not_a_test() {}\n";
    fixture.write("src/target/CACHEDIR.TAG", "");
    fixture.write("src/target/debug/x.rs", stray);
    assert_eq!(fixture.findings(), []);
    fixture.write("src/src/target/x.rs", stray);
    let findings = fixture.findings();
    assert!(
        matches!(findings.as_slice(), [Finding::TagNotOnTest { .. }]),
        "{findings:?}"
    );
}

#[test]
fn this_crate_carries_no_tags_of_its_own() {
    let (mut tests, mut findings) = (Vec::new(), Vec::new());
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    rows::sources::collect_blocking(here, &mut tests, &mut findings).unwrap();
    assert!(tests.is_empty(), "{tests:?}");
    assert_eq!(findings, []);
}
