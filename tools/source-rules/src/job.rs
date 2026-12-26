// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One whole check: apply every rule to every file.
use std::path::{Path, PathBuf};

use crate::args::Args;
use crate::code::{code, without_tests};
use crate::error::Error;
use crate::finding::Finding;
use crate::{bounded, hidden, manifest, sizes, text, unsafety};

/// What was found and how much was looked at.
#[derive(Debug, Default)]
pub struct Report {
    /// Broken rules.
    pub findings: Vec<Finding>,
    /// Files read.
    pub files: usize,
}

/// Runs what the arguments describe on `files`, whose paths are relative to the root.
pub fn run_blocking(args: &Args, files: &[PathBuf]) -> Result<Report, Error> {
    if files.is_empty() {
        return Err(Error::NoFiles);
    }
    let read = |file: &Path| {
        let path = args.root.join(file);
        std::fs::read(&path).map_err(Error::io(&path))
    };
    // What is not text here has a finding of its own below.
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap_or_default();
    let words = text::words(&text(read(&args.words)?));
    if words.is_empty() {
        let path = args.root.join(&args.words);
        return Err(Error::NoWords { path });
    }
    let root = Path::new("Cargo.toml");
    let workspace = text(read(root)?);
    for logic in &args.logic {
        let rust = |file: &PathBuf| file.starts_with(logic) && is_rust(file);
        if !files.iter().any(rust) {
            let path = args.root.join(logic);
            return Err(Error::NothingThere { path });
        }
    }
    for named in &args.unsafe_files {
        if !files.contains(named) {
            let path = args.root.join(named);
            return Err(Error::NothingThere { path });
        }
    }
    let mut report = Report::default();
    report
        .findings
        .extend(manifest::no_unsafe(root, &workspace));
    for file in files {
        report.files = report.files.saturating_add(1);
        report.findings.extend(sizes::name(file));
        let path = args.root.join(file);
        let kind = std::fs::symlink_metadata(&path).map_err(Error::io(&path))?;
        if kind.is_symlink() {
            let what = "a symbolic link hides what is compiled";
            report.findings.push(Finding::at(file, 0, what));
            continue;
        }
        let text = match text::plain(file, read(file)?) {
            Ok(text) => text,
            Err(finding) => {
                report.findings.push(finding);
                continue;
            }
        };
        if *file != args.words && !args.exempt.iter().any(|exempt| file.starts_with(exempt)) {
            report.findings.extend(text::foreign(file, &text, &words));
        }
        report.findings.extend(text::licence(file, &text));
        if file.file_name().is_some_and(|name| name == "Cargo.toml") {
            let logic = args.logic.iter().any(|logic| file.starts_with(logic));
            let folder = file.parent().unwrap_or(Path::new(""));
            let mut named = args.unsafe_files.iter();
            let has_unsafe = named.any(|named| named.starts_with(folder));
            let kind = manifest::Kind { logic, has_unsafe };
            let found = manifest::check(file, &text, &workspace, kind);
            report.findings.extend(found);
        }
        if is_rust(file) {
            report.findings.extend(rust(file, &text, &args.logic));
            if !args.unsafe_files.contains(file) {
                report.findings.extend(unsafety::check(file, &code(&text)));
            }
        }
    }
    Ok(report)
}

fn is_rust(file: &Path) -> bool {
    file.extension().is_some_and(|kind| kind == "rs")
}

/// Whether the whole file is a test: `tests.rs`, or anything in a folder `tests`.
fn is_test(file: &Path) -> bool {
    file.iter()
        .any(|part| part == "tests" || part == "tests.rs")
}

fn rust(file: &Path, text: &str, logic: &[PathBuf]) -> Vec<Finding> {
    let tokens = code(text);
    let mut findings = sizes::check(file, text, &tokens);
    if !is_test(file) {
        let product = without_tests(&tokens);
        findings.extend(sizes::counters(file, &product));
        findings.extend(hidden::check(file, &product));
        // What builds or shows the crate is not part of it.
        if logic
            .iter()
            .any(|folder| file.starts_with(folder.join("src")))
        {
            findings.extend(bounded::check(file, text, &product));
        }
    }
    findings
}
