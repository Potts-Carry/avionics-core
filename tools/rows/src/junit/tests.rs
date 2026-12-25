// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

fn read(text: &str) -> (Result<(), Error>, Run) {
    let mut run = Run::new();
    let result = parse(Path::new("j.xml"), text, &mut run);
    (result, run)
}

fn report(at: &str, cases: &str) -> String {
    format!(
        "<testsuites timestamp=\"{at}\">\n<testsuite name=\"p::it\">\n{cases}</testsuite>\n</testsuites>\n"
    )
}

fn passed(run: &Run, name: &str) -> Option<bool> {
    run.get(&("p::it".into(), name.into())).map(|r| r.passed)
}

#[test]
fn failures_and_skips_do_not_pass_and_flaky_does() {
    let cases = "<testcase name=\"ok\"/>\n\
                 <testcase name=\"bad\"><failure message=\"m\">&lt;testcase name=&quot;no&quot;</failure></testcase>\n\
                 <testcase name=\"skip\"><skipped/></testcase>\n\
                 <testcase name=\"flaky\"><flakyFailure/></testcase>\n";
    let (result, run) = read(&report("2000-01-01T00:00:00Z", cases));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(run.len(), 4);
    assert_eq!(passed(&run, "ok"), Some(true));
    assert_eq!(passed(&run, "bad"), Some(false));
    assert_eq!(passed(&run, "skip"), Some(false));
    assert_eq!(passed(&run, "flaky"), Some(true));
}

#[test]
fn reports_merge_to_the_worst_result_and_earliest_start() {
    let mut run = Run::new();
    let bad = "<testcase name=\"t\"><error/></testcase>";
    let early = report("2000-01-01T00:00:00Z", bad);
    let late = report("2001-01-01T00:00:00Z", "<testcase name=\"t\"/>");
    for text in [late, early] {
        assert!(parse(Path::new("j.xml"), &text, &mut run).is_ok());
    }
    let ran = run.values().next().unwrap();
    assert!(!ran.passed);
    assert_eq!(Some(ran.started), rfc3339("2000-01-01T00:00:00Z"));
}

#[test]
fn a_cut_off_or_undated_report_is_refused() {
    let whole = report("2000-01-01T00:00:00Z", "<testcase name=\"t\"/>");
    let cut = whole.replace("</testsuites>", "");
    let undated = whole.replace("timestamp", "when");
    for text in ["", cut.as_str(), undated.as_str()] {
        assert!(
            matches!(read(text).0, Err(Error::BadReport { .. })),
            "{text}"
        );
    }
}
