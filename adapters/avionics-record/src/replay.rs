// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Flies a recording again.

use std::io::Read;

use avionics_base::time::Time;

use crate::code::{read_head, read_row};
use crate::deck::Deck;
use crate::digest::digest_of;
use crate::error::RecordError;
use crate::head::{Form, Head, HeadDifference};
use crate::names::Names;
use crate::row::{Cell, Cells, Place, Row, Step};

/// The first output that is not what it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// The number of the step, from 1.
    pub step: u64,
    /// Its instant.
    pub now: Time,
    /// The name of the output, as it is called today.
    pub name: String,
    /// What its bits mean.
    pub form: Form,
    /// Which entry, where it is a list.
    pub index: u16,
    /// What it was. None: it was not there.
    pub recorded: Option<Cell>,
    /// What it is today. None: it is not there.
    pub today: Option<Cell>,
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let shown = |cell: Option<Cell>| {
            cell.map_or_else(
                || "nothing".to_owned(),
                |Cell { state, bits }| match self.form {
                    Form::Number => format!("{:?} ({state:?})", f64::from_bits(bits)),
                    _ => format!("{bits} ({state:?})"),
                },
            )
        };
        let [recorded, today] = [self.recorded, self.today].map(shown);
        let (step, at_s) = (self.step, self.now.micros() as f64 / 1e6);
        let (name, index) = (&self.name, self.index);
        write!(
            f,
            "step {step} at {at_s} s, {name}[{index}]: recorded {recorded}, today {today}"
        )
    }
}

/// How it went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// In what the head differs from that of today, to be read first: with other data other
    /// outputs are no wonder.
    pub head: Vec<HeadDifference>,
    /// The first difference, at which it stops.
    pub first: Option<Difference>,
    /// How many steps were compared, those among them that a rewind took back later.
    pub steps: u64,
    /// The recording was ended properly. Otherwise whoever wrote it stopped in between.
    pub is_finished: bool,
}

/// Gives a deck `D` what the recording holds and compares what it answers. `today` is the head
/// that the deck would write now, and `inputs` and `outputs` say what names of long ago are
/// called now.
pub fn replay<D: Deck>(
    mut from: impl Read,
    today: &Head,
    inputs: &Names,
    outputs: &Names,
) -> Result<Report, RecordError> {
    let head = read_head(&mut from)?.renamed(inputs, outputs);
    let mut report = Report {
        head: head.differences(today),
        first: None,
        steps: 0,
        is_finished: false,
    };
    let mut run = Run::<D>::start(&head)?;
    // What has happened, without what a rewind took back.
    let mut kept: Vec<Row> = Vec::new();
    while let Some(row) = read_row(&mut from)? {
        let row = match row {
            Row::End => {
                if read_row(&mut from)?.is_some() {
                    return Err(RecordError::Damaged("it goes on after its end"));
                }
                report.is_finished = true;
                break;
            }
            Row::Rewind(event, to) => {
                cut_after(&mut kept, to)?;
                run = Run::start(&head)?;
                for row in &kept {
                    // It was the same the first time, so the deck does not follow from what it
                    // is given alone.
                    report.first = run.play(row)?;
                    if report.first.is_some() {
                        return Ok(report);
                    }
                }
                run.recorded = None;
                Row::Event(event)
            }
            row => row,
        };
        report.first = run.play(&row)?;
        if matches!(row, Row::Step(_)) {
            report.steps = report.steps.saturating_add(1);
        }
        if report.first.is_some() {
            break;
        }
        kept.push(row);
    }
    Ok(report)
}

/// Leaves what happened up to the end of the step `to`.
fn cut_after(kept: &mut Vec<Row>, to: u64) -> Result<(), RecordError> {
    let steps = kept.iter().enumerate();
    let mut steps = steps.filter(|(_, row)| matches!(row, Row::Step(_)));
    let length = match to.checked_sub(1) {
        None => 0,
        Some(before) => {
            let before = usize::try_from(before).ok();
            let last = before.and_then(|before| steps.nth(before));
            let (last, _) = last.ok_or(RecordError::Damaged("a rewind goes to no step"))?;
            last.saturating_add(1)
        }
    };
    kept.truncate(length);
    Ok(())
}

/// A deck on its way through a recording.
struct Run<'a, D> {
    head: &'a Head,
    deck: D,
    steps: u64,
    /// The recorded outputs of the last step. None at the start and after a rewind.
    recorded: Option<Cells>,
}

impl<'a, D: Deck> Run<'a, D> {
    fn start(head: &'a Head) -> Result<Self, RecordError> {
        Ok(Self {
            head,
            deck: D::start(head)?,
            steps: 0,
            recorded: None,
        })
    }

    fn play(&mut self, row: &Row) -> Result<Option<Difference>, RecordError> {
        match row {
            Row::Event(event) => self.deck.event(event),
            Row::Input(input) => {
                self.head.check_input(input)?;
                self.deck.input(input)?;
            }
            Row::Command(command) => self.deck.command(command)?,
            Row::Step(step) => return self.step(step),
            Row::Rewind(..) | Row::End => {}
        }
        Ok(None)
    }

    fn step(&mut self, step: &Step) -> Result<Option<Difference>, RecordError> {
        self.steps = self.steps.saturating_add(1);
        let recorded = recorded(self.recorded.take(), step)?;
        self.deck.step(step.now)?;
        let mut outputs = Vec::new();
        self.deck.outputs(&mut |output| outputs.push(output));
        let today = self.head.cells(&outputs)?;
        let mut places = recorded.keys().chain(today.keys()).collect::<Vec<_>>();
        places.sort_unstable();
        let differs = |place: &&&Place| recorded.get(place) != today.get(place);
        let Some(place) = places.iter().find(differs) else {
            self.recorded = Some(recorded);
            return Ok(None);
        };
        let named = self.head.outputs.get(usize::from(place.name));
        let named = named.ok_or(RecordError::Damaged("an output has no name"))?;
        Ok(Some(Difference {
            step: self.steps,
            now: step.now,
            name: named.name.clone(),
            form: named.form,
            index: place.index,
            recorded: recorded.get(place).copied(),
            today: today.get(place).copied(),
        }))
    }
}

/// The recorded outputs of `step`, by those of the one `before`.
fn recorded(before: Option<Cells>, step: &Step) -> Result<Cells, RecordError> {
    let mut cells = match before {
        _ if step.is_whole => Cells::new(),
        Some(before) => before,
        None => return Err(RecordError::Damaged("a step holds changes to nothing")),
    };
    for (place, cell) in &step.cells {
        match cell {
            Some(cell) => cells.insert(*place, *cell),
            None => cells.remove(place),
        };
    }
    if digest_of(&cells) != step.digest {
        return Err(RecordError::Damaged(
            "the outputs of a step are not those of its digest",
        ));
    }
    Ok(cells)
}
