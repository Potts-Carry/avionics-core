// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Manifests: every crate keeps the lints of the workspace, and none is left out of it. Cargo only
//! warns about the first and says nothing about the second.
use std::path::Path;

use crate::finding::Finding;

/// What the pure logic has on top of the lints of the workspace: overflow is a decision there.
const LOGIC: &str = "arithmetic_side_effects";

/// The lines `key = value` under one `[head]`, without spaces and remarks. What comes before the
/// first head has an empty one.
struct Section {
    head: String,
    at: usize,
    lines: Vec<String>,
}

fn sections(text: &str) -> Vec<Section> {
    let new = |head: &str, at| Section {
        head: plain(head),
        at,
        lines: Vec::new(),
    };
    let (mut out, mut last) = (Vec::new(), new("", 0));
    for (at, line) in text.lines().enumerate() {
        let line = without_remark(line).trim();
        if let Some(head) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            out.push(std::mem::replace(&mut last, new(head, at)));
        } else if !line.is_empty() {
            last.lines.push(plain(line));
        }
    }
    out.push(last);
    out
}

/// The line up to a `#` that is not inside quotes.
fn without_remark(line: &str) -> &str {
    let mut quote = None;
    let remark = line.find(|c: char| {
        match quote {
            Some(open) if c == open => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            _ => {}
        }
        quote.is_none() && c == '#'
    });
    remark.and_then(|at| line.get(..at)).unwrap_or(line)
}

/// `key = value` without spaces, and the key without quotes.
fn plain(line: &str) -> String {
    let line: String = line.split_whitespace().collect();
    let (key, value) = line.split_at(line.find('=').unwrap_or(line.len()));
    key.replace(['"', '\''], "") + value
}

/// How unsafe code is forbidden, which nothing in the crate can allow again, and how it is denied.
const FORBIDDEN: &str = "unsafe_code=\"forbid\"";
const DENIED: &str = "unsafe_code=\"deny\"";

/// What a crate with unsafe code has on top of the lints of the workspace.
const CAREFUL: [(&str, &str); 3] = [
    ("lints.rust", "unsafe_op_in_unsafe_fn=\"deny\""),
    ("lints.clippy", "undocumented_unsafe_blocks=\"deny\""),
    ("lints.clippy", "multiple_unsafe_ops_per_block=\"deny\""),
];

/// What is special about a crate.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Kind {
    /// It is pure logic.
    pub logic: bool,
    /// Files of it are named for unsafe code.
    pub has_unsafe: bool,
}

/// Whether the manifest of the workspace forbids unsafe code. Every crate has its lints, but for one
/// whose files are named for unsafe code.
pub fn no_unsafe(file: &Path, workspace: &str) -> Option<Finding> {
    let said = sections(workspace).iter().any(|section| {
        section.head == "workspace.lints.rust" && section.lines.iter().any(|line| line == FORBIDDEN)
    });
    let what = "[workspace.lints.rust] needs `unsafe_code = \"forbid\"`";
    (!said).then(|| Finding::at(file, 0, what))
}

/// Checks the manifest `text` of `file`, of a crate of this `kind`, against that of the workspace.
pub fn check(file: &Path, text: &str, workspace: &str, kind: Kind) -> Vec<Finding> {
    let own = sections(text);
    let find = |head: &str| own.iter().find(|section| section.head == head);
    let has = |head: &str, wanted: &str| {
        find(head).is_some_and(|section| section.lines.iter().any(|line| line == wanted))
    };
    let at = |head: &str| find(head).map_or(0, |section| section.at);
    let mut findings = Vec::new();
    if let Some(section) = find("workspace")
        && section.lines.iter().any(|line| line.starts_with("exclude"))
    {
        let what = "a crate that is left out of the workspace is not checked";
        findings.push(Finding::at(file, section.at, what));
    }
    if find("package").is_none() {
        let dotted = find("")
            .is_some_and(|section| section.lines.iter().any(|line| line.starts_with("package")));
        if dotted || find("workspace").is_none() {
            let what = "a crate says what it is under [package], or its lints are not checked";
            findings.push(Finding::at(file, 0, what));
        }
        return findings;
    }
    if kind.logic
        && !["deny", "forbid"]
            .iter()
            .any(|level| has("lints.clippy", &format!("{LOGIC}=\"{level}\"")))
    {
        let what = format!("[lints.clippy] of pure logic needs `{LOGIC} = \"deny\"`");
        findings.push(Finding::at(file, 0, what));
    }
    let inherits = has("lints", "workspace=true")
        || has("", "lints.workspace=true")
        || has("", "lints={workspace=true}");
    if inherits {
        return findings;
    }
    for wanted in sections(workspace) {
        let Some(head) = wanted.head.strip_prefix("workspace.lints.") else {
            continue;
        };
        let head = format!("lints.{head}");
        for line in &wanted.lines {
            let is_eased = kind.has_unsafe && line == FORBIDDEN && head == "lints.rust";
            let line = if is_eased { DENIED } else { line.as_str() };
            if !has(&head, line) && !(is_eased && has(&head, FORBIDDEN)) {
                let what = format!("[{head}] lacks `{line}` of the workspace");
                findings.push(Finding::at(file, at(&head), what));
            }
        }
    }
    if kind.has_unsafe {
        for (head, line) in CAREFUL.iter().filter(|(head, line)| !has(head, line)) {
            let what = format!("[{head}] lacks `{line}`, which unsafe code needs");
            findings.push(Finding::at(file, at(head), what));
        }
    }
    findings
}

#[cfg(test)]
mod tests;
