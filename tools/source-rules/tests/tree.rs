// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whole trees through the public entry point.

#[cfg(test)]
mod trees {
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

    use source_rules::args::Args;
    use source_rules::job::run_blocking;
    use source_rules::{Error, Finding};

    const HEAD: &str = "// SPDX-License-Identifier: AGPL-3.0-or-later\n";
    const MANIFEST: &str = "# SPDX-License-Identifier: AGPL-3.0-or-later\n";

    /// A folder and the files in it that the check is told about.
    struct Tree(PathBuf, RefCell<BTreeSet<PathBuf>>);

    impl Tree {
        /// A tree that breaks no rule.
        /// Every package shares cargo's folder for tests, so the path has the package in it.
        fn new(name: &str) -> Self {
            let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
                .join(env!("CARGO_PKG_NAME"))
                .join(name);
            if root.exists() {
                std::fs::remove_dir_all(&root).unwrap();
            }
            let tree = Self(root, RefCell::default());
            tree.write("words.txt", "acme\n");
            let workspace = "[workspace]\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n";
            tree.write("Cargo.toml", format!("{MANIFEST}{workspace}"));
            tree.write("logic/src/lib.rs", format!("{HEAD}//! About.\nmod a;\n"));
            tree.write("logic/src/a.rs", format!("{HEAD}fn a() {{}}\n"));
            tree.write("tool/src/main.rs", format!("{HEAD}fn main() {{}}\n"));
            tree
        }

        fn write(&self, file: &str, text: impl AsRef<[u8]>) {
            let path = self.0.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
            self.1.borrow_mut().insert(file.into());
        }

        fn files(&self) -> Vec<PathBuf> {
            self.1.borrow().iter().cloned().collect()
        }

        fn args(&self) -> Args {
            Args {
                root: self.0.clone(),
                words: "words.txt".into(),
                exempt: vec!["quoted".into()],
                logic: vec!["logic".into()],
                unsafe_files: Vec::new(),
            }
        }

        fn findings(&self) -> Vec<Finding> {
            run_blocking(&self.args(), &self.files()).unwrap().findings
        }

        /// The only finding, after `file` was given `text`.
        fn breaks(&self, file: &str, text: impl AsRef<[u8]>) {
            self.write(file, text);
            let findings = self.findings();
            assert!(
                matches!(findings.as_slice(), [one] if one.file == Path::new(file)),
                "{file}: {findings:?}"
            );
        }
    }

    #[test]
    fn a_tree_that_keeps_every_rule_passes() {
        let tree = Tree::new("good");
        tree.write("quoted/table.md", "Acme said so\n");
        let report = run_blocking(&tree.args(), &tree.files()).unwrap();
        assert_eq!((report.findings.as_slice(), report.files), (&[][..], 6));
    }

    #[test]
    fn each_rule_reaches_the_files_it_is_for() {
        let logic = |body: &str| format!("{HEAD}fn a() {{\n    {body}\n}}\n");
        for (name, file, text) in [
            ("licence", "tool/src/b.rs", "fn b() {}\n".to_string()),
            ("word", "README.md", "By Acme\n".into()),
            ("name", "tool/src/mod.rs", HEAD.into()),
            ("counter", "tool/src/b.rs", logic("n += 1;")),
            ("loop", "logic/src/b.rs", logic("loop {}")),
            ("hidden", "tool/src/b.rs", logic("include!(\"c\");")),
            ("lints", "tool/Cargo.toml", format!("{MANIFEST}[package]\n")),
        ] {
            Tree::new(name).breaks(file, &text);
        }
    }

    #[test]
    fn no_crate_may_have_unsafe_code() {
        let tree = Tree::new("unsafe-crate");
        let own = "[package]\nname = \"tool\"\n[lints.rust]\nunsafe_code = \"deny\"\n";
        tree.breaks("tool/Cargo.toml", format!("{MANIFEST}{own}"));
        for (name, lints) in [
            (
                "unsafe-denied",
                "[workspace.lints.rust]\nunsafe_code = \"deny\"\n",
            ),
            (
                "unsafe-unsaid",
                "[workspace.lints.clippy]\nexit = \"forbid\"\n",
            ),
        ] {
            Tree::new(name).breaks("Cargo.toml", format!("{MANIFEST}[workspace]\n{lints}"));
        }
    }

    #[test]
    fn unsafe_code_stands_only_where_it_is_named() {
        let tree = Tree::new("unsafe-files");
        let own = "[package]\nname = \"tool\"\n[lints.rust]\nunsafe_code = \"deny\"\n\
            unsafe_op_in_unsafe_fn = \"deny\"\n[lints.clippy]\n\
            undocumented_unsafe_blocks = \"deny\"\nmultiple_unsafe_ops_per_block = \"deny\"\n";
        tree.write("tool/Cargo.toml", format!("{MANIFEST}{own}"));
        let calls = format!("{HEAD}#![allow(unsafe_code)]\n");
        tree.write("tool/src/c.rs", &calls);
        let mut args = tree.args();
        args.unsafe_files = vec!["tool/src/c.rs".into()];
        let found = |args: &Args| run_blocking(args, &tree.files()).unwrap().findings;
        assert_eq!(found(&args), []);
        // Another file of the same crate is not named, and neither is one of another crate.
        for file in ["tool/src/c/d.rs", "logic/src/b.rs"] {
            tree.write(file, &calls);
            let findings = found(&args);
            assert!(
                matches!(findings.as_slice(), [one] if one.file == Path::new(file)),
                "{findings:?}"
            );
            tree.1.borrow_mut().remove(Path::new(file));
        }
        // Without its name the file is refused, and so is the crate.
        assert_eq!(found(&tree.args()).len(), 2);
        args.unsafe_files.push("tool/src/gone.rs".into());
        let error = run_blocking(&args, &tree.files()).unwrap_err();
        assert!(matches!(error, Error::NothingThere { .. }), "{error}");
    }

    #[test]
    fn a_picture_or_a_document_of_others_is_refused() {
        for (name, file, bytes) in [
            ("picture", "quoted/fig.png", &b"\x89PNG\r\n\x1a\n"[..]),
            ("pdf", "quoted/guide.pdf", b"%PDF-1.7\n"),
            ("capital", "quoted/guide.PDF", b"%PDF-1.7\n"),
            ("drawing", "quoted/fig.svg", b"<svg/>\n"),
            ("nameless", "quoted/guide", b"text\n"),
            ("renamed", "quoted/guide.txt", b"%PDF-1.7\n"),
            ("shifted", "quoted/guide.txt", b"\n\xef\xbb\xbf%PDF-1.7\n"),
            ("bytes", "quoted/guide.md", b"a\xff\n"),
            ("control", "quoted/table.tsv", b"a\0b\n"),
        ] {
            Tree::new(name).breaks(file, bytes);
        }
    }

    #[test]
    fn a_face_of_letters_passes_with_its_mark_and_its_licence() {
        let tree = Tree::new("face");
        tree.write("faces/b612-bold.idtf", b"IDTF\x02\0\0\0\xd0\x07\xff");
        tree.write("faces/B612-OFL.txt", "SIL OPEN FONT LICENSE Version 1.1\n");
        assert_eq!(tree.findings(), []);
    }

    #[test]
    fn what_only_calls_itself_a_face_is_refused() {
        for (name, file, bytes) in [
            ("face-pdf", "faces/a.idtf", &b"%PDF-1.7\n"[..]),
            ("face-inside", "faces/a.idtf", b"IDTF\x02\0%PDF-1.7\n"),
            ("face-picture", "faces/a.idtf", b"\x89PNG\r\n\x1a\n"),
            ("face-text", "faces/a.idtf", b"a page of text\n"),
            ("face-empty", "faces/a.idtf", b""),
            ("face-other", "faces/a.ttf", b"\0\x01\0\0"),
            ("face-name", "faces/acme.idtf", b"IDTF\x02\0"),
        ] {
            Tree::new(name).breaks(file, bytes);
        }
    }

    #[test]
    fn a_tool_may_loop_and_a_test_may_count() {
        let tree = Tree::new("free");
        for file in ["tool/src/b.rs", "logic/build.rs", "logic/examples/b.rs"] {
            tree.write(file, format!("{HEAD}fn b() {{ loop {{}} }}\n"));
        }
        for file in ["logic/src/a/tests.rs", "logic/tests/a.rs"] {
            tree.write(file, format!("{HEAD}fn b() {{ loop {{ n += 1; }} }}\n"));
        }
        assert_eq!(tree.findings(), []);
    }

    #[cfg(unix)]
    fn link_to_nowhere(at: &Path) {
        std::os::unix::fs::symlink("/nowhere", at).unwrap();
    }

    /// A junction: a symbolic link needs a right that not every user has. The command takes `/` in a
    /// path for the start of a switch, so the parts are joined anew.
    #[cfg(windows)]
    fn link_to_nowhere(at: &Path) {
        let at: PathBuf = at.components().collect();
        let made = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&at, Path::new("C:\\nowhere")])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }

    #[test]
    fn a_link_is_a_finding_and_is_not_followed() {
        let tree = Tree::new("link");
        link_to_nowhere(&tree.0.join("tool/src/b.rs"));
        tree.1.borrow_mut().insert("tool/src/b.rs".into());
        let findings = tree.findings();
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].what.contains("symbolic link"));
    }

    #[test]
    fn a_check_that_would_look_at_nothing_is_an_error() {
        let tree = Tree::new("nothing");
        let mut args = tree.args();
        args.logic = vec!["logic".into(), "moved".into()];
        let error = run_blocking(&args, &tree.files()).unwrap_err();
        assert!(matches!(error, Error::NothingThere { .. }), "{error}");
        tree.write("words.txt", "# none yet\n");
        let error = run_blocking(&tree.args(), &tree.files()).unwrap_err();
        assert!(matches!(error, Error::NoWords { .. }), "{error}");
        let error = run_blocking(&tree.args(), &[]).unwrap_err();
        assert!(matches!(error, Error::NoFiles), "{error}");
    }

    #[test]
    fn the_program_exits_by_outcome() {
        let tree = Tree::new("program");
        let run = |more: &[&str]| -> Output {
            let mut program = Command::new(env!("CARGO_BIN_EXE_source-rules"))
                .arg("--root")
                .arg(&tree.0)
                .args(more)
                .stdin(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let list: Vec<_> = tree
                .files()
                .iter()
                .map(|file| file.display().to_string())
                .collect();
            // A wrong command line ends the program before it reads the list.
            program
                .stdin
                .take()
                .unwrap()
                .write_all(list.join("\n").as_bytes())
                .ok();
            program.wait_with_output().unwrap()
        };
        assert_eq!(run(&["--words", "words.txt"]).status.code(), Some(0));
        assert_eq!(run(&[]).status.code(), Some(2));
        tree.write("README.md", "Acme\n");
        let out = run(&["--words", "words.txt"]);
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(out.stderr).unwrap(),
            "README.md:1: `acme` is another maker's name\n6 files, 1 wrong\n"
        );
    }
}
