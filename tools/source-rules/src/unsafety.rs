// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Unsafe code stands in the files that are named for it, and nowhere else.
use std::path::Path;

use rows::tokens::{Kind, Token};

use crate::finding::Finding;

/// Every word of `file` that begins unsafe code or allows it. A crate that denies it can allow it
/// again anywhere, and what a module allows holds for the modules in it.
pub fn check(file: &Path, tokens: &[Token]) -> Vec<Finding> {
    let is_it = |token: &&Token| matches!(&token.kind, Kind::Word(word) if ["unsafe", "unsafe_code"].contains(&word.as_str()));
    let what = "unsafe code stands only in the files that are named for it";
    let found = tokens.iter().filter(is_it);
    found
        .map(|token| Finding::at(file, token.at, what))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::code;

    #[test]
    fn unsafe_code_is_found_and_what_only_speaks_of_it_is_not() {
        let found = |text: &str| check(Path::new("a.rs"), &code(text)).len();
        assert_eq!(found("fn a() {\n    unsafe { b() }\n}"), 1);
        assert_eq!(found("#![allow(unsafe_code)]"), 1);
        assert_eq!(
            found("#[unsafe(no_mangle)]\nunsafe extern \"C\" fn a() {}"),
            2
        );
        assert_eq!(found("//! No unsafe code.\nconst A: &str = \"unsafe\";"), 0);
    }
}
