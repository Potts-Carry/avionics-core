// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a recording is of.

use std::collections::BTreeSet;

use avionics_base::readings::State;
use avionics_base::step::Seed;

use crate::bytes::{Parts, put_text};
use crate::digest::Digest;
use crate::error::RecordError;
use crate::names::Names;
use crate::row::{Body, Cells, Input, Output};

/// What the bits of a value mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Form {
    /// The bits of an `f64`.
    Number = 0,
    /// A whole number, or the number of a choice.
    Whole = 1,
    /// 0 or 1.
    Flag = 2,
    /// Bytes in a written form of the deck. Only an input can be that.
    Bytes = 3,
}

impl Form {
    pub(crate) const ALL: [Self; 4] = [Self::Number, Self::Whole, Self::Flag, Self::Bytes];
}

/// The name of an input or output, with its unit of measure in it, such as `airspeed_kt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The name.
    pub name: String,
    /// What its bits mean.
    pub form: Form,
}

/// What a recording is of. In the file: the deck, its revision, the seed in eight bytes, the
/// length of a step in eight, then each list with the number of its entries in two bytes
/// before it: the data, each a text and a digest; the inputs and the outputs, each a text and
/// a byte for the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// The name of the deck.
    pub deck: String,
    /// The revision it was built from.
    pub revision: String,
    /// What its made-up noise begins with.
    pub seed: Seed,
    /// The length of a step, microseconds.
    pub step_micros: u64,
    /// The data it uses, each by its name and digest.
    pub data: Vec<(String, Digest)>,
    /// The inputs. The place in this list is the number of the name.
    pub inputs: Vec<Named>,
    /// The outputs, likewise.
    pub outputs: Vec<Named>,
}

/// Something in which two heads differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadDifference {
    /// What it is.
    pub what: String,
    /// What the recording says; empty where it has nothing.
    pub recorded: String,
    /// What it would say today; empty where there is nothing.
    pub today: String,
}

impl Head {
    pub(crate) fn bytes(&self) -> Result<Vec<u8>, RecordError> {
        self.check()?;
        let mut out = Vec::new();
        put_text(&mut out, &self.deck)?;
        put_text(&mut out, &self.revision)?;
        out.extend(self.seed.0.to_le_bytes());
        out.extend(self.step_micros.to_le_bytes());
        put_count(&mut out, self.data.len())?;
        for (name, digest) in &self.data {
            put_text(&mut out, name)?;
            out.extend(digest);
        }
        for list in [&self.inputs, &self.outputs] {
            put_count(&mut out, list.len())?;
            for named in list {
                put_text(&mut out, &named.name)?;
                out.push(named.form as u8);
            }
        }
        Ok(out)
    }

    pub(crate) fn read(body: &[u8]) -> Result<Self, RecordError> {
        let mut parts = Parts(body);
        let (deck, revision) = (parts.text()?, parts.text()?);
        let (seed, step_micros) = (Seed(parts.eight()?), parts.eight()?);
        let count = parts.two()?;
        let data = (0..count).map(|_| Ok((parts.text()?, parts.array()?)));
        let data = data.collect::<Result<_, RecordError>>()?;
        let (inputs, outputs) = (read_names(&mut parts)?, read_names(&mut parts)?);
        parts.end()?;
        let head = Self {
            deck,
            revision,
            seed,
            step_micros,
            data,
            inputs,
            outputs,
        };
        head.check()?;
        Ok(head)
    }

    fn check(&self) -> Result<(), RecordError> {
        for list in [&self.inputs, &self.outputs] {
            let mut names = BTreeSet::new();
            if let Some(twice) = list.iter().find(|named| !names.insert(&named.name)) {
                let twice = format!("the name {} is there twice", twice.name);
                return Err(RecordError::Unfit(twice));
            }
        }
        if self.outputs.iter().any(|named| named.form == Form::Bytes) {
            return Err(RecordError::Unfit("an output is made of bytes".to_owned()));
        }
        Ok(())
    }

    /// The same with the names that are used today.
    #[must_use]
    pub fn renamed(&self, inputs: &Names, outputs: &Names) -> Self {
        let mut head = self.clone();
        for (list, names) in [(&mut head.inputs, inputs), (&mut head.outputs, outputs)] {
            for named in list {
                named.name = names.today(&named.name).to_owned();
            }
        }
        head
    }

    /// In what it differs from the head that the deck would write `today`.
    #[must_use]
    pub fn differences(&self, today: &Self) -> Vec<HeadDifference> {
        let mut pairs = Vec::new();
        let own = [self, today].map(|head| {
            let seed = head.seed.0.to_string();
            [
                head.deck.clone(),
                head.revision.clone(),
                seed,
                head.step_micros.to_string(),
            ]
        });
        let [recorded, now] = own;
        let whats = ["deck", "revision", "seed", "step, microseconds"];
        for ((what, recorded), today) in whats.into_iter().zip(recorded).zip(now) {
            pairs.push((what.to_owned(), recorded, today));
        }
        let data = |head: &Self| {
            let rows = head.data.iter();
            rows.map(|(name, digest)| (name.clone(), hex(digest)))
                .collect()
        };
        compare("data", data(self), data(today), &mut pairs);
        let forms = |list: &[Named]| {
            let rows = list.iter();
            rows.map(|named| (named.name.clone(), format!("{:?}", named.form)))
                .collect()
        };
        compare(
            "input",
            forms(&self.inputs),
            forms(&today.inputs),
            &mut pairs,
        );
        compare(
            "output",
            forms(&self.outputs),
            forms(&today.outputs),
            &mut pairs,
        );
        pairs.retain(|(_, recorded, today)| recorded != today);
        let rows = pairs.into_iter();
        rows.map(|(what, recorded, today)| HeadDifference {
            what,
            recorded,
            today,
        })
        .collect()
    }

    /// Whether `input` is one of this head.
    pub(crate) fn check_input(&self, input: &Input) -> Result<(), RecordError> {
        let place = input.place;
        let Some(named) = self.inputs.get(usize::from(place.name)) else {
            let unknown = format!("the head has no input {}", place.name);
            return Err(RecordError::Unfit(unknown));
        };
        if (named.form == Form::Bytes) != matches!(input.body, Body::Bytes(_)) {
            let other = format!("the input {} has another form", named.name);
            return Err(RecordError::Unfit(other));
        }
        Ok(())
    }

    /// The outputs in their order, if all of them are of this head, none is there twice and
    /// each valid number is one.
    pub(crate) fn cells(&self, outputs: &[Output]) -> Result<Cells, RecordError> {
        let mut cells = Cells::new();
        for Output { place, cell } in outputs {
            let Some(named) = self.outputs.get(usize::from(place.name)) else {
                let unknown = format!("the head has no output {}", place.name);
                return Err(RecordError::Unfit(unknown));
            };
            let is_valid = cell.state == State::Valid;
            if named.form == Form::Number && is_valid && !f64::from_bits(cell.bits).is_finite() {
                return Err(RecordError::NotFinite {
                    name: named.name.clone(),
                    index: place.index,
                });
            }
            if cells.insert(*place, *cell).is_some() {
                let twice = format!(
                    "the output {}, entry {}, comes twice",
                    named.name, place.index
                );
                return Err(RecordError::Unfit(twice));
            }
        }
        Ok(cells)
    }
}

type Pairs = Vec<(String, String)>;

/// Puts what two lists say of each name side by side.
fn compare(kind: &str, recorded: Pairs, today: Pairs, pairs: &mut Vec<(String, String, String)>) {
    let said = |list: &Pairs, name: &str| {
        let row = list.iter().find(|(other, _)| other == name);
        row.map_or_else(String::new, |(_, said)| said.clone())
    };
    let names: BTreeSet<&String> = recorded
        .iter()
        .chain(&today)
        .map(|(name, _)| name)
        .collect();
    for name in names {
        pairs.push((
            format!("{kind} {name}"),
            said(&recorded, name),
            said(&today, name),
        ));
    }
}

fn hex(digest: &Digest) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn put_count(out: &mut Vec<u8>, count: usize) -> Result<(), RecordError> {
    let too_many = |_| RecordError::Unfit("a list of the head is too long".to_owned());
    let count = u16::try_from(count).map_err(too_many)?;
    out.extend(count.to_le_bytes());
    Ok(())
}

fn read_names(parts: &mut Parts<'_>) -> Result<Vec<Named>, RecordError> {
    let count = parts.two()?;
    let read = |_| {
        let (name, code) = (parts.text()?, parts.byte()?);
        let form = Form::ALL.into_iter().find(|form| *form as u8 == code);
        let form = form.ok_or(RecordError::Damaged("a name has no known form"))?;
        Ok(Named { name, form })
    };
    (0..count).map(read).collect()
}
