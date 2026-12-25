// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a reader should look at although no rule is broken.
use std::fmt;

use crate::case::Case;
use crate::ids::RowId;

/// One thing to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hint {
    /// A high row of a finished step whose tests name no such cases. Not every row has them all.
    CasesNotNamed {
        /// The row.
        row: RowId,
        /// The cases no test of it names.
        cases: Vec<Case>,
    },
    /// Rows of a step are proven and the step was not given as finished, so nothing holds it.
    StepOpen {
        /// The step.
        step: String,
        /// Its rows that are proven.
        proven: usize,
        /// All its rows.
        rows: usize,
    },
}

impl fmt::Display for Hint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CasesNotNamed { row, cases } => {
                let cases: Vec<String> = cases.iter().map(ToString::to_string).collect();
                write!(
                    f,
                    "hint: [{row}] is level high; no test names: {}",
                    cases.join(", ")
                )
            }
            Self::StepOpen { step, proven, rows } => write!(
                f,
                "hint: step {step} has {proven} of {rows} rows proven and is not given as finished"
            ),
        }
    }
}
