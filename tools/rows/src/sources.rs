// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Walks source folders and gives each tagged test the name the test runner gives it.
use std::path::{Path, PathBuf};

use crate::case::Case;
use crate::error::Error;
use crate::finding::{Finding, Place};
use crate::ids::RowId;
use crate::tags::scan;

/// One tag line on a test the runner can be asked about.
#[derive(Debug, Clone)]
pub struct Tagged {
    /// Cited rows.
    pub rows: std::collections::BTreeSet<RowId>,
    /// Named picture.
    pub picture: Option<PathBuf>,
    /// Which side of the rows the test tries.
    pub case: Option<Case>,
    /// nextest's binary id.
    pub binary: String,
    /// Test name inside the binary.
    pub name: String,
    /// The function's line.
    pub place: Place,
}

/// The package around a folder.
#[derive(Debug, Clone)]
struct Package {
    root: PathBuf,
    name: String,
    library: bool,
}

/// Adds every tagged test below `dir`.
pub fn collect_blocking(
    dir: &Path,
    tests: &mut Vec<Tagged>,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    walk(dir, None, tests, findings)
}

fn walk(
    dir: &Path,
    around: Option<&Package>,
    tests: &mut Vec<Tagged>,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let own = package(dir)?;
    let around = own.as_ref().or(around);
    let mut paths = std::fs::read_dir(dir)
        .and_then(|entries| {
            entries
                .map(|entry| Ok(entry?.path()))
                .collect::<std::io::Result<Vec<_>>>()
        })
        .map_err(Error::io(dir))?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            // Cargo marks its output folders; a module folder may also be called `target`.
            if !path.join("CACHEDIR.TAG").is_file() && !path.ends_with(".git") {
                walk(&path, around, tests, findings)?;
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            file(&path, around, tests, findings)?;
        }
    }
    Ok(())
}

fn file(
    path: &Path,
    package: Option<&Package>,
    tests: &mut Vec<Tagged>,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let text = std::fs::read_to_string(path).map_err(Error::io(path))?;
    let scanned = scan(path, &text);
    findings.extend(scanned.findings);
    let target = package.and_then(|package| {
        let relative = path.strip_prefix(&package.root).ok()?;
        target(relative, &package.name, package.library)
    });
    for tag in scanned.tags {
        let Some((binary, module)) = &target else {
            findings.push(Finding::TagOutsideTarget { place: tag.place });
            continue;
        };
        let name: Vec<&str> = module.iter().chain(&tag.path).map(String::as_str).collect();
        tests.push(Tagged {
            rows: tag.rows,
            picture: tag.picture,
            case: tag.case,
            binary: binary.clone(),
            name: name.join("::"),
            place: tag.place,
        });
    }
    Ok(())
}

fn package(dir: &Path) -> Result<Option<Package>, Error> {
    let path = dir.join("Cargo.toml");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(Error::io(path)(error)),
    };
    let mut lines = text.lines().map(str::trim);
    if !lines.any(|line| line == "[package]") {
        return Ok(None);
    }
    let name = lines
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| {
            let value = line.strip_prefix("name")?.trim_start().strip_prefix('=')?;
            value.split(['"', '\'']).nth(1)
        })
        .ok_or(Error::NoPackageName { path })?;
    Ok(Some(Package {
        root: dir.to_path_buf(),
        name: name.into(),
        library: dir.join("src/lib.rs").is_file(),
    }))
}

/// Binary id and module path of a file. Rests on default target paths and no `mod.rs`.
fn target(relative: &Path, package: &str, library: bool) -> Option<(String, Vec<String>)> {
    let bare = relative.with_extension("");
    let parts: Vec<String> = bare
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let program = |name: &str| format!("{package}::bin/{name}");
    let owned = |parts: &[&str]| parts.iter().map(ToString::to_string).collect();
    let (binary, module) = match parts.as_slice() {
        ["src", "lib"] => (package.into(), vec![]),
        ["src", "main"] => (program(package), vec![]),
        ["src", "bin", name] | ["src", "bin", name, "main"] => (program(name), vec![]),
        ["src", "bin", name, module @ ..] => (program(name), owned(module)),
        ["src", module @ ..] if library => (package.into(), owned(module)),
        ["src", module @ ..] => (program(package), owned(module)),
        ["tests", name] | ["tests", name, "main"] => (format!("{package}::{name}"), vec![]),
        ["tests", name, module @ ..] => (format!("{package}::{name}"), owned(module)),
        _ => return None,
    };
    Some((binary, module))
}

#[cfg(test)]
mod tests;
