/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use hifitime::{Epoch, HifitimeError};
use snafu::prelude::*;

use crate::{
    NaifId,
    astro::Aberration,
    errors::PhysicsError,
    math::interpolation::InterpolationError,
    naif::daf::{DAFError, data_types::DataType},
    orientations::OrientationError,
    prelude::FrameUid,
};

#[cfg(feature = "analysis")]
pub mod ephemeris;
#[cfg(feature = "analysis")]
pub mod opm;
pub mod paths;
pub mod translate_to_parent;
pub mod translations;

#[derive(Debug, Snafu, PartialEq)]
#[snafu(visibility(pub))]
#[non_exhaustive]
pub enum EphemerisError {
    /// Somehow you've entered code that should not be reachable, please file a bug.
    Unreachable,
    #[snafu(display("could not {action} because {alias} is not loaded"))]
    AliasNotFound { alias: String, action: &'static str },
    #[snafu(display(
        "could not translate from {from} to {to}: no common origin found at epoch {epoch}"
    ))]
    TranslationOrigin {
        from: FrameUid,
        to: FrameUid,
        epoch: Epoch,
    },
    #[snafu(display(
        "could not translate from {from} to {to} at {epoch} mixed orientation ephemerides failed to rotate: {source}"
    ))]
    TranslationMixedOrientation {
        from: FrameUid,
        to: FrameUid,
        epoch: Epoch,
        #[snafu(source(from(OrientationError, Box::new)))]
        source: Box<OrientationError>,
    },
    #[snafu(display("no ephemeris data loaded (must call load_spk)"))]
    NoEphemerisLoaded,
    #[snafu(display("when {action} caused {source}"))]
    SPK {
        action: &'static str,
        #[snafu(source(from(DAFError, Box::new)))]
        source: Box<DAFError>,
    },
    #[snafu(display("when {action} for ephemeris {source}"))]
    EphemerisPhysics {
        action: &'static str,
        #[snafu(backtrace)]
        source: PhysicsError,
    },
    #[snafu(display("during an ephemeris interpolation {source}"))]
    EphemInterpolation {
        #[snafu(backtrace)]
        source: InterpolationError,
    },
    #[snafu(display(
        "ephemeris segments use different interpolation methods; query interpolation_at(epoch)"
    ))]
    MixedInterpolation,
    #[snafu(display(
        "ephemeris segments use different interpolation degrees; query degree_at(epoch)"
    ))]
    MixedInterpolationDegree,
    #[snafu(display("interpolation degree must be strictly positive, got {degree}"))]
    InvalidInterpolationDegree { degree: usize },
    #[snafu(display("interpolation type {dtype} is not supported for in-memory ephemeris query"))]
    UnsupportedInterpolation { dtype: DataType },
    #[snafu(display("{ab_corr} corrects epoch from {epoch} to {epoch_lt}, but {source}"))]
    LightTimeCorrection {
        epoch: Epoch,
        epoch_lt: Epoch,
        ab_corr: Aberration,
        #[snafu(source(from(EphemerisError, Box::new)))]
        source: Box<EphemerisError>,
    },
    #[snafu(display("unknown name associated with NAIF ID {id}"))]
    IdToName { id: NaifId },
    #[snafu(display("unknown NAIF ID associated with `{name}`"))]
    NameToId { name: String },
    #[snafu(display("CCSDS OEM parsing error on line {lno}: {details}"))]
    OEMParsingError { lno: usize, details: String },
    #[snafu(display("STK Ephemeris parsing error on line {lno}: {details}"))]
    STKEParsingError { lno: usize, details: String },
    #[snafu(display("CCSDS OEM epoch parsing error on line {line}: {details}"))]
    OEMTimeParsingError {
        line: usize,
        details: String,
        source: HifitimeError,
    },
    #[snafu(display("CCSDS OEM writing error: {details}"))]
    OEMWritingError { details: String },
    #[snafu(display("SPICE BSP/SPK writing error: {details}"))]
    SPKWritingError { details: String },
    #[snafu(display("CCSDS OPM parsing error on line {lno}: {details}"))]
    OPMParsingError { lno: usize, details: String },
    #[snafu(display("CCSDS OPM epoch parsing error on line {line}: {details}"))]
    OPMTimeParsingError {
        line: usize,
        details: String,
        source: HifitimeError,
    },
    #[snafu(display("CCSDS OPM writing error: {details}"))]
    OPMWritingError { details: String },
}
