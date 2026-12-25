// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::path::PathBuf;

use rows::args::Args;
use rows::job::{Report, run_blocking};
use rows::{Error, Finding, RowId};

pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest\0\0\0\0IEND\xaeB`\x82";

pub const TABLE: &str = "| id | source | requirement | basis | level |\n|---|---|---|---|---|\n\
                         | CNS-001 | 1a#s1 | a | sourced | high |\n\
                         | CNS-002 | 1a#s1, 1a#fig-1 | b | derived | medium |\n";

pub const PLAN: &str = "## `s1`: 2 rows\n\nstd: CNS 001-002 (2)\n";

/// One asserting test for the high row, one picture for the other.
pub const TESTS: &str = "#[cfg(test)]\nmod tests {\n\
    /// [2: CNS-001]\n#[test]\nfn a() {}\n\
    /// Picture b.png [2: CNS-002]\n#[test]\nfn b() {}\n}\n";

/// A folder of inputs under which every rule holds, until a test changes one.
/// Every package shares cargo's folder for tests, so the path has the package in it.
pub struct Fixture {
    pub dir: PathBuf,
}

impl Fixture {
    pub fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(env!("CARGO_PKG_NAME"))
            .join(name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        let fixture = Self { dir };
        fixture.write("table.md", TABLE);
        fixture.write("plan.md", PLAN);
        fixture.write(
            "reasons.tsv",
            "# About.\nrow\twhy\nCNS-002\tfollows from a\n",
        );
        fixture.write("anchors.txt", "1a#fig-1\n1a#s1\n");
        fixture.write("src/Cargo.toml", "[package]\nname = \"p\"\n");
        fixture.write("src/src/lib.rs", TESTS);
        fixture.write("pictures/b.png", PNG);
        fixture.report(
            "2000-01-01T00:00:00Z",
            &[("tests::a", ""), ("tests::b", "")],
        );
        fixture
    }

    pub fn write(&self, file: &str, content: impl AsRef<[u8]>) {
        let path = self.dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    /// A report of binary `p`; each case is its name and what its element holds.
    pub fn report(&self, start: &str, cases: &[(&str, &str)]) {
        let cases: String = cases
            .iter()
            .map(|(name, inside)| format!("<testcase name=\"{name}\">{inside}</testcase>\n"))
            .collect();
        self.write(
            "junit.xml",
            format!(
                "<testsuites timestamp=\"{start}\">\n<testsuite name=\"p\">\n{cases}</testsuite>\n</testsuites>\n"
            ),
        );
    }

    pub fn args(&self) -> Args {
        Args {
            tables: vec![("2".into(), self.dir.join("table.md"))],
            steps: vec![("2".into(), self.dir.join("plan.md"))],
            anchors: Some(self.dir.join("anchors.txt")),
            reasons: vec![("2".into(), self.dir.join("reasons.tsv"))],
            done: vec!["s1".into()],
            junit: vec![self.dir.join("junit.xml")],
            src: vec![self.dir.join("src")],
            pictures: Some(self.dir.join("pictures")),
            out: Some(self.dir.join("out.tsv")),
        }
    }

    pub fn run(&self) -> Result<Report, Error> {
        run_blocking(&self.args())
    }

    pub fn findings(&self) -> Vec<Finding> {
        self.run().unwrap().outcome.findings
    }
}

pub fn row(number: u32) -> RowId {
    RowId {
        deck: "2".into(),
        group: "CNS".into(),
        number,
    }
}
