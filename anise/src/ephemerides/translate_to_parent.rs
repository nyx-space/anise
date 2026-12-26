/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use snafu::ResultExt;

use super::{EphemerisError, SPKSnafu};
use crate::NaifId;
use crate::almanac::Almanac;
use crate::ephemerides::EphemInterpolationSnafu;
use crate::hifitime::Epoch;
use crate::math::Vector3;
use crate::math::cartesian::CartesianState;
use crate::naif::daf::datatypes::modified_diff::{ModifiedDiffType1, ModifiedDiffType21};
use crate::naif::daf::datatypes::{
    HermiteSetType12, HermiteSetType13, LagrangeSetType8, LagrangeSetType9, Type2ChebyshevSet,
    Type3ChebyshevSet,
};
use crate::naif::daf::{DAFError, DafDataType, NAIFDataSet, NAIFSummaryRecord};
use crate::naif::spk::summary::SPKSummaryRecord;
use crate::prelude::Frame;

#[cfg(feature = "python")]
use pyo3::prelude::*;

impl Almanac {
    /// Returns the position vector and velocity vector of the `source` with respect to its parent in the ephemeris at the provided epoch,
    /// Units are those used in the SPK, typically distances are in kilometers and velocities in kilometers per second.
    ///
    /// # Errors
    /// + As of now, some interpolation types are not supported, and if that were to happen, this would return an error.
    ///
    /// # Warning
    /// This function only performs the translation and no rotation whatsoever. Use the `transform_to_parent_from` function instead to include rotations.
    pub(crate) fn translation_parts_to_parent(
        &self,
        source_ephem_id: i32,
        epoch_et_s: f64,
        compute_velocity: bool,
    ) -> Result<(Vector3, Vector3, Frame), EphemerisError> {
        // First, let's find the SPK summary for this frame.
        let (summary, spk_no, _daf_idx, idx_in_spk) =
            self.spk_summary_at_epoch(source_ephem_id, epoch_et_s)?;

        let new_frame = Frame::from(summary.center_frame_uid());
        let (pos_km, vel_km_s) =
            self.evaluate_spk_summary(summary, spk_no, idx_in_spk, epoch_et_s, compute_velocity)?;

        Ok((pos_km, vel_km_s, new_frame))
    }

    /// Evaluates an already-resolved SPK summary record without re-searching the SPK index or re-reading the summary block.
    pub(crate) fn evaluate_spk_summary(
        &self,
        summary: &SPKSummaryRecord,
        spk_no: usize,
        idx_in_spk: usize,
        epoch_et_s: f64,
        compute_velocity: bool,
    ) -> Result<(Vector3, Vector3), EphemerisError> {
        // This should not fail because we've fetched the spk_no from above with the spk_summary_at_epoch call.
        let (_, spk_data) = self
            .spk_data
            .get_index(spk_no)
            .ok_or(EphemerisError::Unreachable)?;

        // Now let's simply evaluate the data
        let (pos_km, vel_km_s) = match summary.data_type()? {
            DafDataType::Type1ModifiedDifferenceArray => {
                let data = spk_data
                    .data_from_summary::<ModifiedDiffType1>(summary, idx_in_spk)
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.evaluate(epoch_et_s, summary, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            DafDataType::Type2ChebyshevTriplet => {
                let data = spk_data
                    .data_from_summary::<Type2ChebyshevSet>(summary, idx_in_spk)
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.evaluate(epoch_et_s, summary, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            DafDataType::Type3ChebyshevSextuplet => {
                let data = spk_data
                    .data_from_summary::<Type3ChebyshevSet>(summary, idx_in_spk)
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.evaluate(epoch_et_s, summary, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            DafDataType::Type8LagrangeEqualStep => {
                let (data, start, step) = spk_data
                    .decode_from_summary(summary, idx_in_spk, |slice| {
                        let data = LagrangeSetType8::from_f64_slice(slice)?;
                        // The validated footer preserves sub-nanosecond sampling lost in Duration.
                        let footer = &slice[data.record_data.len()..];
                        Ok((data, footer[0], footer[1]))
                    })
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.interpolate(epoch_et_s, start, step, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            DafDataType::Type9LagrangeUnequalStep => {
                let data = spk_data
                    .data_from_summary::<LagrangeSetType9>(summary, idx_in_spk)
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.evaluate(epoch_et_s, summary, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            DafDataType::Type12HermiteEqualStep => {
                let data = spk_data
                    .data_from_summary::<HermiteSetType12>(summary, idx_in_spk)
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.evaluate(epoch_et_s, summary, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            DafDataType::Type13HermiteUnequalStep => {
                let data = spk_data
                    .data_from_summary::<HermiteSetType13>(summary, idx_in_spk)
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.evaluate(epoch_et_s, summary, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            DafDataType::Type21ExtendedModifiedDifferenceArray => {
                let data = spk_data
                    .data_from_summary::<ModifiedDiffType21>(summary, idx_in_spk)
                    .context(SPKSnafu {
                        action: "fetching data for interpolation",
                    })?;
                data.evaluate(epoch_et_s, summary, compute_velocity)
                    .context(EphemInterpolationSnafu)?
            }
            dtype => {
                return Err(EphemerisError::SPK {
                    action: "translation to parent",
                    source: Box::new(DAFError::UnsupportedDatatype {
                        dtype,
                        kind: "SPK computations",
                    }),
                });
            }
        };

        Ok((pos_km, vel_km_s))
    }

    /// Performs the GEOMETRIC translation to the parent.
    ///
    /// :type source: Frame
    /// :type epoch: Epoch
    /// :rtype: Orbit
    #[deprecated(since = "1.0.0", note = "use state_to_parent instead")]
    pub fn translate_to_parent(
        &self,
        source: Frame,
        epoch: Epoch,
    ) -> Result<CartesianState, EphemerisError> {
        let (radius_km, velocity_km_s, frame) =
            self.translation_parts_to_parent(source.ephemeris_id, epoch.to_et_seconds(), true)?;

        Ok(CartesianState {
            radius_km,
            velocity_km_s,
            epoch,
            frame,
        })
    }
}

#[cfg_attr(feature = "python", pymethods)]
impl Almanac {
    /// Returns the state of the object ID with respect to its parent in the Almanac in the frame it is defined in the Almanac.
    ///
    /// :type source_ephem_id: int
    /// :type epoch: Epoch
    /// :rtype: Orbit
    pub fn state_to_parent(
        &self,
        source_ephem_id: NaifId,
        epoch: Epoch,
    ) -> Result<CartesianState, EphemerisError> {
        let (radius_km, velocity_km_s, frame) =
            self.translation_parts_to_parent(source_ephem_id, epoch.to_et_seconds(), true)?;

        Ok(CartesianState {
            radius_km,
            velocity_km_s,
            epoch,
            frame,
        })
    }

    /// Returns the position of the object ID with respect to its parent in the Almanac in the frame it is defined in the Almanac.
    /// Important: the Orbit's velocity will be zeroed in this call.
    ///
    /// :type source_ephem_id: int
    /// :type epoch: Epoch
    /// :rtype: Orbit
    pub fn position_to_parent(
        &self,
        source_ephem_id: NaifId,
        epoch: Epoch,
    ) -> Result<CartesianState, EphemerisError> {
        let (radius_km, velocity_km_s, frame) =
            self.translation_parts_to_parent(source_ephem_id, epoch.to_et_seconds(), false)?;

        Ok(CartesianState {
            radius_km,
            velocity_km_s,
            epoch,
            frame,
        })
    }
}
