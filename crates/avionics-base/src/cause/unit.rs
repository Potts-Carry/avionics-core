// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the units of an aircraft report about themselves.

use serde::{Deserialize, Serialize};

/// What is wrong with a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FaultKind {
    /// Its hardware has failed.
    Hardware,
    /// Its configuration memory cannot be written or read.
    ConfigurationError,
    /// Its configuration memory is not connected.
    ConfigurationMissing,
    /// It is heard over its second wire only.
    BackupInterface,
    /// It is too hot or too cold.
    Temperature,
    /// Its supply voltage is out of limits.
    PowerSupply,
    /// Another unit answers to its network address.
    NetworkConflict,
    /// Its network address is not certain.
    NetworkAddress,
    /// The attitude reference has not been calibrated.
    NotCalibrated,
    /// The magnetometer has not been calibrated.
    MagnetometerNotCalibrated,
    /// The field the magnetometer measures is not the Earth's.
    MagneticAnomaly,
    /// The model of the Earth's field cannot be used.
    FieldModelInvalid,
    /// The model of the Earth's field is too old for the day.
    FieldModelOutOfDate,
    /// The sounds are not installed.
    AudioDatabaseMissing,
    /// The sounds are of another version.
    AudioDatabaseIncompatible,
    /// A database cannot be read.
    DatabaseError,
    /// The satellite antenna draws no current.
    AntennaOpen,
    /// The satellite antenna is short-circuited.
    AntennaShorted,
    /// The satellite receiver does not answer.
    ReceiverService,
    /// Nothing is heard from it.
    Silent,
    /// It answers with another course than the one it was given.
    CourseMismatch,
}

impl FaultKind {
    /// Every kind.
    pub const ALL: [Self; 21] = [
        Self::Hardware,
        Self::ConfigurationError,
        Self::ConfigurationMissing,
        Self::BackupInterface,
        Self::Temperature,
        Self::PowerSupply,
        Self::NetworkConflict,
        Self::NetworkAddress,
        Self::NotCalibrated,
        Self::MagnetometerNotCalibrated,
        Self::MagneticAnomaly,
        Self::FieldModelInvalid,
        Self::FieldModelOutOfDate,
        Self::AudioDatabaseMissing,
        Self::AudioDatabaseIncompatible,
        Self::DatabaseError,
        Self::AntennaOpen,
        Self::AntennaShorted,
        Self::ReceiverService,
        Self::Silent,
        Self::CourseMismatch,
    ];
}
