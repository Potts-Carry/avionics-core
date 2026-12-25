// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The lists of the names a deck has used, `inputs.txt` and `outputs.txt`.
//!
//! They only guard the names: a recording holds its own in its head. Each line has a name, a
//! tab and its form: `number`, `whole`, `flag` or `bytes`. A name that is not used any more
//! stays, and a third column says what the same thing is called now. Empty lines and those
//! that begin with `#` are left out.

use std::collections::BTreeSet;

use crate::digest::{Digest, digest_of_rows};
use crate::head::{Form, Named};

/// What is wrong with a list of names.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NamesError {
    /// A line does not have two or three columns, or no known form.
    #[error("this line has no name and form: {0}")]
    Line(String),
    /// A name is there twice.
    #[error("the name {0} is there twice")]
    Twice(String),
    /// A name is said to be called something that is not in the list, has another form, or is
    /// itself called something else without end.
    #[error("the name {0} is called something now that cannot be")]
    Renamed(String),
    /// A line of before is gone or has changed.
    #[error("the line of {0} was there before and has to stay as it was")]
    Changed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    name: String,
    form: Form,
    now_called: Option<String>,
}

/// One of the two lists.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Names {
    rows: Vec<Row>,
}

const fn written(form: Form) -> &'static str {
    match form {
        Form::Number => "number",
        Form::Whole => "whole",
        Form::Flag => "flag",
        Form::Bytes => "bytes",
    }
}

impl Row {
    fn read(line: &str) -> Result<Self, NamesError> {
        let wrong = || NamesError::Line(line.to_owned());
        let mut columns = line.split('\t');
        let (name, form) = (columns.next(), columns.next());
        let name = name.filter(|name| !name.is_empty()).ok_or_else(wrong)?;
        let form = Form::ALL.into_iter().find(|of| form == Some(written(*of)));
        let row = Self {
            name: name.to_owned(),
            form: form.ok_or_else(wrong)?,
            now_called: columns.next().map(str::to_owned),
        };
        if columns.next().is_some() || row.now_called.as_deref() == Some("") {
            return Err(wrong());
        }
        Ok(row)
    }
}

impl Names {
    /// Reads the list `text`, with line endings of either kind.
    pub fn parse(text: &str) -> Result<Self, NamesError> {
        let lines = text
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        let names = Self {
            rows: lines.map(Row::read).collect::<Result<_, _>>()?,
        };
        let mut seen = BTreeSet::new();
        for row in &names.rows {
            if !seen.insert(&row.name) {
                return Err(NamesError::Twice(row.name.clone()));
            }
            let today = names.row(names.today(&row.name));
            if !today.is_some_and(|today| today.now_called.is_none() && today.form == row.form) {
                return Err(NamesError::Renamed(row.name.clone()));
            }
        }
        Ok(names)
    }

    fn row(&self, name: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.name == name)
    }

    /// What `name` is called today: itself, unless the list says something else.
    #[must_use]
    pub fn today<'a>(&'a self, name: &'a str) -> &'a str {
        let mut name = name;
        // Longer than this it goes round in a circle.
        for _ in &self.rows {
            match self.row(name).and_then(|row| row.now_called.as_deref()) {
                Some(now) => name = now,
                None => break,
            }
        }
        name
    }

    /// The names that are used today, as a head has them.
    #[must_use]
    pub fn used(&self) -> Vec<Named> {
        let used = self.rows.iter().filter(|row| row.now_called.is_none());
        used.map(|row| Named {
            name: row.name.clone(),
            form: row.form,
        })
        .collect()
    }

    /// Whether every line of `before` is still there, in the same order. New ones come behind
    /// them, and a line may get its third column.
    pub fn check_against(&self, before: &Self) -> Result<(), NamesError> {
        let mut now = self.rows.iter();
        for old in &before.rows {
            let stays = now.next().is_some_and(|new| {
                let is_same = new.name == old.name && new.form == old.form;
                is_same && (old.now_called.is_none() || new.now_called == old.now_called)
            });
            if !stays {
                return Err(NamesError::Changed(old.name.clone()));
            }
        }
        Ok(())
    }

    /// Its digest, which does not depend on comments or line endings.
    #[must_use]
    pub fn digest(&self) -> Digest {
        digest_of_rows(self.rows.iter().map(|row| {
            let mut fields = vec![row.name.as_str(), written(row.form)];
            fields.extend(row.now_called.as_deref());
            fields
        }))
    }
}
