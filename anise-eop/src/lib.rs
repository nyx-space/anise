/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

pub mod bpc;
pub mod bpc_validation;
pub mod eop;

pub use bpc::{EARTH_ITRF20_FILE_PREFIX, build_earth_bpc, celestial_to_terrestrial};
pub use bpc_validation::{
    BpcValidationReport, DEFAULT_VALIDATION_SAMPLES_PER_RECORD, VALIDATION_REFERENCE_MODEL,
    validate_earth_bpc,
};
pub use eop::{EopError, EopFormat, EopRecord, EopSeries};
