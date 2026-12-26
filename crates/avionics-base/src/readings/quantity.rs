// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is measured. These types say what a number means where it is handed over. They have
//! no arithmetic: sums are made with the numbers themselves.

use crate::calendar::DAY_S;

/// What a number measures.
pub trait Quantity: Copy {
    /// The quantity that is `value` in its unit.
    fn of(value: f64) -> Self;

    /// Its number, in its unit.
    fn value(self) -> f64;

    /// Whether `value` means anything at all.
    fn exists(value: f64) -> bool {
        value.is_finite()
    }
}

macro_rules! quantity {
    ($(#[$what:meta])* $name:ident $($exists:item)?) => {
        $(#[$what])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(pub f64);

        impl Quantity for $name {
            fn of(value: f64) -> Self {
                Self(value)
            }

            fn value(self) -> f64 {
                self.0
            }

            $($exists)?
        }
    };
}

quantity! {
    /// An angle, degrees.
    Degrees
}
quantity! {
    /// A direction over the ground, degrees clockwise from north, from 0 up to but not 360.
    Bearing
    fn exists(value: f64) -> bool {
        (0.0..360.0).contains(&value)
    }
}
quantity! {
    /// A rate of turn, degrees a second.
    DegreesPerSecond
}
quantity! {
    /// An acceleration, in units of standard gravity.
    Gravities
}
quantity! {
    /// A speed, knots.
    Knots
}
quantity! {
    /// A speed as a part of that of sound.
    Mach
}
quantity! {
    /// A distance, nautical miles.
    NauticalMiles
}
quantity! {
    /// A height, feet.
    Feet
}
quantity! {
    /// A vertical speed, feet a minute.
    FeetPerMinute
}
quantity! {
    /// A temperature, degrees Celsius.
    Celsius
}
quantity! {
    /// A radio frequency, kilohertz.
    Kilohertz
}
quantity! {
    /// How strong a signal is against the noise in a band of one hertz, decibel-hertz.
    DecibelHertz
}
quantity! {
    /// A voltage, volts.
    Volts
}
quantity! {
    /// An electric current, amperes.
    Amperes
}
quantity! {
    /// A share of the greatest there is, from minus one to one.
    Share
    fn exists(value: f64) -> bool {
        (-1.0..=1.0).contains(&value)
    }
}
quantity! {
    /// How far a needle is moved, in parts of its full scale. It can be more than all of it.
    FullScales
}
quantity! {
    /// A speed of rotation, revolutions a minute.
    RevolutionsPerMinute
}
quantity! {
    /// A part of what something is made for, per cent. It can be more than all of it.
    Percent
}
quantity! {
    /// A pressure, inches of mercury.
    InchesOfMercury
}
quantity! {
    /// A pressure, pounds per square inch.
    PoundsPerSquareInch
}
quantity! {
    /// A weight, pounds.
    Pounds
}
quantity! {
    /// What flows by weight, pounds an hour.
    PoundsPerHour
}
quantity! {
    /// A time of day, seconds since midnight, from 0 up to but not 86 400.
    SecondsOfDay
    fn exists(value: f64) -> bool {
        (0.0..DAY_S).contains(&value)
    }
}
