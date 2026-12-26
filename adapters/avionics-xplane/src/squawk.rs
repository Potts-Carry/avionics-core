// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is asked of the transponder of X-Plane. Two datarefs are written, its code and its mode,
//! and one command is run.

use avionics_base::readings::UnitKind;
use avionics_base::transponder::{Code, Mode, Squawk};

use crate::datarefs::transponder::{CODE, IDENTIFY, MODE};
use crate::error::SquawkError;
use crate::installation::Installation;
use crate::wire;

/// The datagrams that ask the transponder of `fitted` for what `squawk` does.
pub(crate) fn datagrams(
    squawk: &Squawk,
    fitted: &Installation,
) -> Result<Vec<Vec<u8>>, SquawkError> {
    let unit = squawk.transponder;
    if !fitted.transponder || unit.kind != UnitKind::Transponder || unit.number != 1 {
        return Err(SquawkError::NoTransponder);
    }
    let code = squawk.code.map(|code| wire::write(CODE, number(code)));
    let mode = squawk.mode.map(|mode| wire::write(MODE, of_mode(mode)));
    // The press is the last, so that the answers it marks have the new code.
    let ident = squawk.ident.then(|| wire::command(IDENTIFY));
    Ok(code.into_iter().chain(mode).chain(ident).collect())
}

/// The code with its four digits as those of a decimal number.
fn number(code: Code) -> f32 {
    let next = |number: u16, digit| number * 10 + u16::from(digit);
    f32::from(code.digits().into_iter().fold(0, next))
}

/// Never off, being tested or on the ground, which no deck chooses.
const fn of_mode(mode: Mode) -> f32 {
    match mode {
        Mode::Standby => 1.0,
        Mode::On => 2.0,
        Mode::Altitude => 3.0,
    }
}
