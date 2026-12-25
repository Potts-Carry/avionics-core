// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::string::ToString;
use std::vec::Vec;

use super::*;

fn read(text: &str) -> Result<Vec<Entry<'_, 2>>, TableError> {
    entries(text, ["a", "b"])?.collect()
}

#[test]
fn entries_keep_their_line_and_remarks_are_passed_over() {
    let read = read("# why\na\tb\n\n1\t-\n# more\n2\tx y\n").unwrap();
    let entry = |line, cells| Entry { line, cells };
    assert_eq!(read, [entry(4, ["1", "-"]), entry(6, ["2", "x y"])]);
}

#[test]
fn what_is_wrong_comes_with_its_line() {
    use TableError::*;
    for (text, error) in [
        ("", NoColumns),
        ("# only a remark\n", NoColumns),
        ("a\tb\n", NoEntries),
        ("b\ta\n1\t2\n", OtherColumns { line: 1 }),
        ("#\na\tb\tc\n1\t2\t3\n", OtherColumns { line: 2 }),
        ("a\tb\n1\t2\n1\n", OtherCells { line: 3 }),
        ("a\tb\n1\t2\t3\n", OtherCells { line: 2 }),
        ("a\tb\n1\t\n", LooseCell { line: 2 }),
        ("a\tb\n1\t2 \n", LooseCell { line: 2 }),
        ("a\tb\r\n1\t2\r\n3\t\r\n", LooseCell { line: 3 }),
    ] {
        assert_eq!(read(text), Err(error), "{text:?}");
    }
    assert_eq!(
        OtherCells { line: 3 }.to_string(),
        "line 3: the number of cells is not the number of columns"
    );
}
