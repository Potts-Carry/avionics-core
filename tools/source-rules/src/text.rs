// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What may be in the repository at all, the licence line, and words that may not appear.
use std::ffi::OsStr;
use std::path::Path;

use crate::finding::Finding;

const LICENCE: &str = "SPDX-License-Identifier: AGPL-3.0-or-later";

/// How a line starts that is a remark in a source file of this kind.
fn comment(file: &Path) -> Option<&'static str> {
    match file.extension()?.to_str()? {
        "rs" | "wgsl" | "glsl" | "metal" | "js" | "mjs" | "ts" | "swift" | "c" | "h" | "cpp" => {
            Some("// ")
        }
        "toml" | "sh" | "py" | "yml" | "yaml" => Some("# "),
        _ => None,
    }
}

/// What may be here besides source code.
const KINDS: [&str; 4] = ["lock", "md", "tsv", "txt"];
const NAMES: [&str; 2] = ["LICENSE", ".gitignore"];
/// Faces of letters, the only files here that are not text, and the mark each begins with. The
/// licence of a face stands beside it as `txt`.
const FACE: (&str, &[u8]) = ("idtf", b"IDTF");

/// The text of a file, if it is one that belongs here. The originals are other people's property
/// and a push cannot be taken back, so a new kind of file needs a line above, not an exception.
/// A face has no text to read.
pub fn plain(file: &Path, bytes: Vec<u8>) -> Result<String, Finding> {
    let among = |list: &[&str], part: Option<&OsStr>| {
        part.and_then(OsStr::to_str)
            .is_some_and(|part| list.contains(&part))
    };
    // Readers of the format look for its mark this far into a file.
    let document = |bytes: &[u8]| {
        let mut start = bytes.windows(5).take(1024);
        start.any(|five| five == b"%PDF-")
    };
    let (face, mark) = FACE;
    if among(&[face], file.extension()) {
        return if bytes.starts_with(mark) && !document(&bytes) {
            Ok(String::new())
        } else {
            Err(Finding::at(file, 0, "is not a face of letters"))
        };
    }
    let known = comment(file).is_some()
        || among(&KINDS, file.extension())
        || among(&NAMES, file.file_name());
    if !known {
        return Err(Finding::at(file, 0, "no kind of file that belongs here"));
    }
    let shown = |c: char| !c.is_control() || matches!(c, '\n' | '\r' | '\t');
    String::from_utf8(bytes)
        .ok()
        .filter(|text| !document(text.as_bytes()) && text.chars().all(shown))
        .ok_or_else(|| Finding::at(file, 0, "is not text"))
}

/// Whether a source file names its licence in the first line, or in the second below a `#!`.
pub fn licence(file: &Path, text: &str) -> Option<Finding> {
    let comment = comment(file)?;
    let mut lines = text.lines().skip_while(|line| line.starts_with("#!/"));
    let named = lines.next().and_then(|line| line.strip_prefix(comment)) == Some(LICENCE);
    (!named).then(|| Finding::at(file, 0, format!("does not start with `{comment}{LICENCE}`")))
}

/// The words of a list, one on a line, in lower case; `#` starts a remark.
pub fn words(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_ascii_lowercase)
        .collect()
}

/// With fewer letters a word is only found on its own, `abc`, `ABC 12` and `Abc1200`, or as a part of
/// a joined name, `UnitAbc` and `ABCMode`, but not in `abcess`. Longer ones are found anywhere.
const SHORT: usize = 5;

/// Every line, and the path itself, that holds one of `words`, in any case.
pub fn foreign(file: &Path, text: &str, words: &[String]) -> Vec<Finding> {
    let path = file.to_string_lossy();
    std::iter::once(path.as_ref())
        .map(|path| (0, path))
        .chain(text.lines().enumerate())
        .flat_map(|(at, line)| {
            let lower = line.to_ascii_lowercase();
            words
                .iter()
                .filter(|word| holds(line, &lower, word))
                .map(|word| Finding::at(file, at, format!("`{word}` is another maker's name")))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether `line`, which is `lower` in lower case, holds `word`.
fn holds(line: &str, lower: &str, word: &str) -> bool {
    let letters = word.chars().filter(|c| c.is_alphabetic()).count();
    lower.match_indices(word).any(|(at, found)| {
        let (before, rest) = line.split_at_checked(at).unwrap_or((line, ""));
        let (found, after) = rest.split_at_checked(found.len()).unwrap_or((rest, ""));
        letters >= SHORT || (starts(before, found) && ends(found, after))
    })
}

/// Whether a name can start with `found` after `before`: at an edge, or where capitals begin.
fn starts(before: &str, found: &str) -> bool {
    let joined = found.starts_with(char::is_uppercase) && !before.ends_with(char::is_uppercase);
    !before.ends_with(char::is_alphanumeric) || joined
}

/// Whether a name can end with `found` before `after`: at an edge, which a letter after a digit is
/// as well, or where another word begins.
fn ends(found: &str, after: &str) -> bool {
    let mut after = after.chars();
    let (first, second) = (after.next(), after.next());
    let next_word = found.ends_with(char::is_lowercase) || second.is_some_and(char::is_lowercase);
    let model = found.ends_with(char::is_numeric);
    model
        || !first.is_some_and(char::is_alphabetic)
        || (first.is_some_and(char::is_uppercase) && next_word)
}

#[cfg(test)]
mod tests;
