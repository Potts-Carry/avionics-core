// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which codes there are, and what is asked with nothing.

use std::collections::HashSet;
use std::format;
use std::string::{String, ToString};
use std::vec::Vec;

use super::{Code, Squawk};
use crate::readings::{Unit, UnitKind};

#[test]
fn there_are_4096_codes_and_each_reads_like_its_number() {
    let codes: Vec<Code> = (0..=u16::MAX).filter_map(Code::new).collect();
    assert_eq!(codes.len(), 4096);
    assert_eq!(codes.iter().collect::<HashSet<_>>().len(), 4096);
    for code in codes {
        let written: String = code.digits().iter().map(ToString::to_string).collect();
        assert_eq!(written, format!("{:04o}", code.get()));
        assert_eq!(Code::new(code.get()), Some(code));
        assert_eq!(Code::from_digits(code.digits()), Some(code));
    }
}

#[test]
fn a_digit_above_seven_or_a_fifth_one_makes_no_code() {
    for number in [0o10_000, 0o17_777, u16::MAX] {
        assert_eq!(Code::new(number), None, "{number:o}");
    }
    for place in 0..4 {
        for digit in [8, 9, u8::MAX] {
            let mut digits = [1, 2, 0, 0];
            digits[place] = digit;
            assert_eq!(Code::from_digits(digits), None, "{digits:?}");
        }
    }
}

#[test]
fn the_first_digit_comes_first() {
    let code = Code::from_digits([0, 0, 2, 1]).expect("a code");
    assert_eq!((code.get(), code.digits()), (0o21, [0, 0, 2, 1]));
    assert_eq!(Code::VISUAL.digits(), [1, 2, 0, 0]);
}

#[test]
fn nothing_asked_changes_nothing() {
    let transponder = Unit {
        kind: UnitKind::Transponder,
        number: 2,
    };
    let nothing = Squawk::nothing(transponder);
    assert_eq!(nothing.transponder, transponder);
    let asks = (nothing.code, nothing.mode, nothing.ident);
    assert_eq!(asks, (None, None, false));
}
