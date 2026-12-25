// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! `frame-picture`: exits 0 when every picture is written, 1 when none is, 2 when the command
//! line is wrong.
use std::io::Write;
use std::process::ExitCode;

use frame_picture::Error;
use sim_render::HeadlessGpu;

fn main() -> std::io::Result<ExitCode> {
    let done = frame_picture::args::parse(std::env::args().skip(1)).and_then(|jobs| {
        let gpu = || pollster::block_on(HeadlessGpu::new());
        frame_picture::job::run_blocking(&jobs, gpu, &mut std::io::stdout().lock())
    });
    let Err(error) = done else {
        return Ok(ExitCode::SUCCESS);
    };
    let mut stderr = std::io::stderr().lock();
    write!(stderr, "frame-picture: {error}")?;
    let mut cause = std::error::Error::source(&error);
    while let Some(because) = cause {
        write!(stderr, ": {because}")?;
        cause = because.source();
    }
    writeln!(stderr)?;
    Ok(ExitCode::from(if matches!(error, Error::Usage(_)) {
        2
    } else {
        1
    }))
}
