// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::format;
use std::string::ToString;
use std::vec::Vec;

use super::*;

mod decks;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scale {
    Airspeed,
    Altitude,
    Pitch,
}

fn scale(name: &str, unit: &str) -> Option<Scale> {
    match (name, unit) {
        ("airspeed", "kt") => Some(Scale::Airspeed),
        ("altitude", "ft") => Some(Scale::Altitude),
        ("pitch", "deg") => Some(Scale::Pitch),
        _ => None,
    }
}

const HEAD: &str = "rows\tscale\tunit\tmark\tevery\tfrom\tto\n";

fn all(lines: &str) -> Result<Vec<(Mark, f32, Option<f32>)>, ScalesError> {
    let text = format!("{HEAD}{lines}");
    let marks = read(&text, scale)?;
    marks
        .map(|marks| marks.map(|m| (m.mark, m.every, m.from)))
        .collect()
}

#[test]
fn a_scale_is_its_figures_its_ticks_and_what_is_in_view() {
    let lines = "A\tpitch\tdeg\tlabel\t10\t-90\t90\nA\tpitch\tdeg\tminor\t5\t-\t-\n\
                 A\tpitch\tdeg\tminor\t2.5\t-7.5\t-\nA\tpitch\tdeg\tview\t17\t-7\t10\n";
    let expected = [
        (Mark::Label, 10.0, Some(-90.0)),
        (Mark::Minor, 5.0, None),
        (Mark::Minor, 2.5, Some(-7.5)),
        (Mark::View, 17.0, Some(-7.0)),
    ];
    assert_eq!(all(lines).unwrap(), expected);
}

#[test]
fn a_line_that_cannot_be_drawn_is_refused_by_its_number() {
    let first = "A\taltitude\tft\tmajor\t100\t-\t-\n";
    for (line, error) in [
        (
            "depth\tft\tminor\t20\t-\t-",
            ScalesError::NoScale { line: 3 },
        ),
        (
            "altitude\tkt\tminor\t20\t-\t-",
            ScalesError::NoScale { line: 3 },
        ),
        (
            "altitude\tft\tthin\t20\t-\t-",
            ScalesError::NoMark { line: 3 },
        ),
        (
            "altitude\tft\tminor\t0\t-\t-",
            ScalesError::NoDistance { line: 3 },
        ),
        (
            "altitude\tft\tminor\t-20\t-\t-",
            ScalesError::NoDistance { line: 3 },
        ),
        (
            "altitude\tft\tminor\tinf\t-\t-",
            ScalesError::NoDistance { line: 3 },
        ),
        (
            "altitude\tft\tminor\t20\tlow\t-",
            ScalesError::NoEnds { line: 3 },
        ),
        (
            "altitude\tft\tminor\t20\t10\t-",
            ScalesError::NoEnds { line: 3 },
        ),
        (
            "altitude\tft\tminor\t20\t40\t40",
            ScalesError::NoEnds { line: 3 },
        ),
        (
            "altitude\tft\tmajor\t50\t-\t-",
            ScalesError::OutOfOrder { line: 3 },
        ),
        (
            "altitude\tft\tlabel\t100\t-\t-",
            ScalesError::OutOfOrder { line: 3 },
        ),
        (
            "airspeed\tkt\tminor\t5\t-\t-",
            ScalesError::OutOfOrder { line: 3 },
        ),
    ] {
        assert_eq!(all(&format!("{first}A\t{line}\n")), Err(error), "{line}");
    }
    let minor = |every: &str| format!("A\taltitude\tft\tminor\t{every}\t-\t-\n");
    let error = Err(ScalesError::OutOfOrder { line: 4 });
    assert_eq!(
        all(&format!("{first}{}{}", minor("20"), minor("20"))),
        error
    );
}

#[test]
fn an_error_says_its_line_and_what_is_wrong() {
    for (error, words) in [
        (
            ScalesError::NoMark { line: 3 },
            "line 3: there is no such mark",
        ),
        (
            ScalesError::from(TableError::NoColumns),
            "no line names the columns",
        ),
        (
            ScalesError::from(TableError::LooseCell { line: 5 }),
            "line 5: a cell is empty or not trimmed",
        ),
    ] {
        assert_eq!(error.to_string(), words);
    }
}

fn marks(every: f32, from: Option<f32>, to: Option<f32>) -> Marks<'static, Scale> {
    Marks {
        rows: "A",
        scale: Scale::Altitude,
        mark: Mark::Minor,
        every,
        from,
        to,
    }
}

#[test]
fn the_marks_in_view_are_those_between_its_ends() {
    let view = |marks: Marks<'_, Scale>, low, high| {
        let all = marks.between(low, high).unwrap();
        all.collect::<Vec<_>>()
    };
    let open = marks(100.0, None, None);
    assert_eq!(view(open, -150.0, 199.0), [-100.0, 0.0, 100.0]);
    assert_eq!(view(open, 100.0, 300.0), [100.0, 200.0, 300.0]);
    assert_eq!(view(open, 101.0, 199.0), []);
    assert_eq!(view(open, -199.0, -101.0), []);
    assert_eq!(view(open, -300.0, -200.0), [-300.0, -200.0]);
    let ends = marks(2.5, Some(-5.0), Some(5.0));
    assert_eq!(view(ends, -90.0, -3.0), [-5.0]);
    assert_eq!(view(ends, 4.0, 90.0), [5.0]);
    assert_eq!(view(ends, 6.0, 90.0), []);
}

#[test]
fn a_view_gives_all_its_marks_or_an_error() {
    let every = marks(1.0, None, None);
    let count = |low, high| every.between(low, high).map(Iterator::count);
    assert_eq!(count(0.0, 127.0), Ok(128));
    assert_eq!(count(0.0, 128.0), Err(TooManyMarks));
    assert_eq!(count(-1e9, 1e9), Err(TooManyMarks));
    // So far out the next mark is the same number.
    assert_eq!(count(1e9, 1e9), Err(TooManyMarks));
    let endless = f32::INFINITY;
    for [low, high] in [[-endless, endless], [0.0, endless], [endless, endless]] {
        assert_eq!(count(low, high), Err(TooManyMarks), "{low} {high}");
    }
    // The ends of a scale bound a view that has none.
    let ends = marks(2.5, Some(-5.0), Some(5.0));
    assert_eq!(ends.between(-endless, endless).map(Iterator::count), Ok(5));
}

#[test]
fn a_view_that_is_no_number_has_no_marks() {
    let nan = f32::NAN;
    // The second has ends, which must not stand in for the view.
    for scale in [marks(1.0, None, None), marks(2.5, Some(-5.0), Some(5.0))] {
        for [low, high] in [[nan, nan], [nan, 5.0], [-5.0, nan], [5.0, -5.0]] {
            let count = scale.between(low, high).map(Iterator::count);
            assert_eq!(count, Ok(0), "{low} {high}");
        }
    }
}

#[test]
fn a_value_has_a_mark_only_within_the_ends() {
    let ends = marks(2.5, Some(-5.0), Some(5.0));
    let having = [-7.5, -5.0, -2.0, 0.0, 5.0, 7.5].map(|value| ends.has(value));
    assert_eq!(having, [false, true, false, true, true, false]);
}
