/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use core::fmt;
use hifitime::{Duration, Epoch, TimeUnits};
use snafu::{ResultExt, ensure};

use crate::errors::{DecodingError, IntegrityError, TooFewDoublesSnafu};
use crate::math::interpolation::{
    InterpDecodingSnafu, InterpolationError, MAX_SAMPLES, hermite_eval, hermite_eval_no_deriv,
};
use crate::naif::daf::NAIFSummaryRecord;
use crate::{
    DBL_SIZE,
    math::Vector3,
    naif::daf::{NAIFDataRecord, NAIFDataSet, NAIFRecord},
};

use super::posvel::PositionVelocityRecord;

#[derive(PartialEq)]
pub struct HermiteSetType12<'a> {
    pub first_state_epoch: Epoch,
    pub step_size: Duration,
    pub samples: usize,
    pub num_records: usize,
    pub record_data: &'a [f64],
}

impl fmt::Display for HermiteSetType12<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Hermite Type 12: start: {:E}\tstep: {}\tsamples: {}\tnum records: {}\tlen data: {}",
            self.first_state_epoch,
            self.step_size,
            self.samples,
            self.num_records,
            self.record_data.len()
        )
    }
}

impl<'a> NAIFDataSet<'a> for HermiteSetType12<'a> {
    type RecordKind = PositionVelocityRecord;
    const DATASET_NAME: &'static str = "Hermite Type 12";

    fn from_f64_slice(slice: &'a [f64]) -> Result<Self, DecodingError> {
        ensure!(
            slice.len() >= 5,
            TooFewDoublesSnafu {
                dataset: Self::DATASET_NAME,
                need: 5_usize,
                got: slice.len()
            }
        );
        // For this kind of record, the metadata is stored at the very end of the dataset, so we need to read that first.
        let seconds_since_j2000 = slice[slice.len() - 4];
        if !seconds_since_j2000.is_finite() {
            return Err(DecodingError::Integrity {
                source: IntegrityError::SubNormal {
                    dataset: Self::DATASET_NAME,
                    variable: "seconds since J2000 ET",
                },
            });
        }

        let first_state_epoch = Epoch::from_et_seconds(seconds_since_j2000);
        let step_size_s = slice[slice.len() - 3];
        if !step_size_s.is_finite() {
            return Err(DecodingError::Integrity {
                source: IntegrityError::SubNormal {
                    dataset: Self::DATASET_NAME,
                    variable: "step size in seconds",
                },
            });
        }

        let step_size = step_size_s.seconds();
        // NOTE: The Type 12 and 13 specify that the windows size minus one is stored!
        // Bound this on the raw f64 rather than after the cast: a large value in the footer
        // saturates the usize cast, so the `+ 1` overflows before the sample count is
        // compared to MAX_SAMPLES, and a negative or NaN value would land on zero instead.
        let samples_m1 = slice[slice.len() - 2];
        if !(0.0..MAX_SAMPLES as f64).contains(&samples_m1) {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "number of interpolation samples",
                    value: samples_m1,
                    reason: "window size minus one must be positive and yield at most MAX_SAMPLES (32) samples",
                },
            });
        }
        let samples = samples_m1 as usize + 1;
        let num_records_f64 = slice[slice.len() - 1];
        if !num_records_f64.is_finite() || num_records_f64 <= 0.0 {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "number of records",
                    value: num_records_f64,
                    reason: "must be a finite value greater than zero",
                },
            });
        }
        let num_records = num_records_f64 as usize;

        // Type 12 stores equal-step states, so the record area is exactly six doubles per
        // record with no per-state epochs. Without this the divide in nth_record yields a
        // record length below six and the PositionVelocityRecord decoder indexes past the
        // slice. Matches the Type 8 Lagrange (equal-step) decoder.
        let record_data = &slice[0..slice.len() - 4];
        let need = num_records.saturating_mul(6);
        ensure!(
            record_data.len() == need,
            TooFewDoublesSnafu {
                dataset: Self::DATASET_NAME,
                need,
                got: record_data.len(),
            }
        );

        Ok(Self {
            first_state_epoch,
            step_size,
            samples,
            num_records,
            record_data,
        })
    }

    fn nth_record(&self, n: usize) -> Result<Self::RecordKind, DecodingError> {
        let rcrd_len = self.record_data.len() / self.num_records;
        Ok(Self::RecordKind::from_slice_f64(
            self.record_data
                .get(n * rcrd_len..(n + 1) * rcrd_len)
                .ok_or(DecodingError::InaccessibleBytes {
                    start: n * rcrd_len,
                    end: (n + 1) * rcrd_len,
                    size: self.record_data.len(),
                })?,
        ))
    }

    fn evaluate<S: NAIFSummaryRecord>(
        &self,
        epoch_et_s: f64,
        summary: &S,
        compute_derivative: bool,
    ) -> Result<(Vector3, Vector3), InterpolationError> {
        if epoch_et_s < summary.start_epoch_et_s().next_down()
            || epoch_et_s > summary.end_epoch_et_s().next_up()
        {
            return Err(InterpolationError::NoInterpolationData {
                req: Epoch::from_et_seconds(epoch_et_s),
                start: summary.start_epoch(),
                end: summary.end_epoch(),
            });
        }

        let delta_t_s = epoch_et_s - self.first_state_epoch.to_et_seconds();
        let step_size_s = self.step_size.to_seconds();
        // A zero step size comes straight from the footer, which from_f64_slice only checks
        // for finiteness, so the division below yields an infinite index that saturates the
        // usize cast and overflows `first_idx + samples`. The equal-step Lagrange Type 8
        // decoder guards this the same way.
        if step_size_s.abs() < f64::EPSILON {
            return Err(InterpolationError::CorruptedData {
                what: "step size is zero",
            });
        }
        let float_index = delta_t_s / step_size_s;

        let mut first_idx = if self.samples.is_multiple_of(2) {
            // Even window size
            let i = float_index.floor() as usize;
            i.saturating_sub(self.samples / 2 - 1)
        } else {
            // Odd window size
            let nearest_i = float_index.round() as usize;
            nearest_i.saturating_sub((self.samples - 1) / 2)
        };

        // Ensure we don't go past the end of the records. Compare against the last valid start
        // index rather than `first_idx + self.samples`: a query far from the segment start
        // saturates the usize cast of float_index, so the addition would overflow.
        let max_first_idx = self.num_records.saturating_sub(self.samples);
        if first_idx > max_first_idx {
            first_idx = max_first_idx;
        }

        // Statically allocated arrays of the maximum number of samples
        let mut epochs = [0.0; MAX_SAMPLES];
        let mut xs = [0.0; MAX_SAMPLES];
        let mut ys = [0.0; MAX_SAMPLES];
        let mut zs = [0.0; MAX_SAMPLES];
        let mut vxs = [0.0; MAX_SAMPLES];
        let mut vys = [0.0; MAX_SAMPLES];
        let mut vzs = [0.0; MAX_SAMPLES];
        for (cno, idx) in (first_idx..first_idx + self.samples).enumerate() {
            let record = self.nth_record(idx).context(InterpDecodingSnafu)?;
            xs[cno] = record.x_km;
            ys[cno] = record.y_km;
            zs[cno] = record.z_km;
            vxs[cno] = record.vx_km_s;
            vys[cno] = record.vy_km_s;
            vzs[cno] = record.vz_km_s;
            epochs[cno] = (self.first_state_epoch + (idx as f64) * self.step_size).to_et_seconds();
        }

        let (pos_km, vel_km_s) = if compute_derivative {
            // Build the interpolation polynomials making sure to limit the slices to exactly the number of items we actually used
            let (x_km, vx_km_s) = hermite_eval(
                &epochs[..self.samples],
                &xs[..self.samples],
                &vxs[..self.samples],
                epoch_et_s,
            )?;

            let (y_km, vy_km_s) = hermite_eval(
                &epochs[..self.samples],
                &ys[..self.samples],
                &vys[..self.samples],
                epoch_et_s,
            )?;

            let (z_km, vz_km_s) = hermite_eval(
                &epochs[..self.samples],
                &zs[..self.samples],
                &vzs[..self.samples],
                epoch_et_s,
            )?;

            // And build the result
            let pos_km = Vector3::new(x_km, y_km, z_km);
            let vel_km_s = Vector3::new(vx_km_s, vy_km_s, vz_km_s);

            (pos_km, vel_km_s)
        } else {
            // Even without computing the derivatives, Hermite requires the derivative inputs.

            let x_km = hermite_eval_no_deriv(
                &epochs[..self.samples],
                &xs[..self.samples],
                &vxs[..self.samples],
                epoch_et_s,
            )?;

            let y_km = hermite_eval_no_deriv(
                &epochs[..self.samples],
                &ys[..self.samples],
                &vys[..self.samples],
                epoch_et_s,
            )?;

            let z_km = hermite_eval_no_deriv(
                &epochs[..self.samples],
                &zs[..self.samples],
                &vzs[..self.samples],
                epoch_et_s,
            )?;
            // And build the result
            let pos_km = Vector3::new(x_km, y_km, z_km);
            let vel_km_s = Vector3::zeros();

            (pos_km, vel_km_s)
        };

        Ok((pos_km, vel_km_s))
    }

    fn check_integrity(&self) -> Result<(), IntegrityError> {
        for val in self.record_data {
            if !val.is_finite() {
                return Err(IntegrityError::SubNormal {
                    dataset: Self::DATASET_NAME,
                    variable: "one of the record data",
                });
            }
        }

        Ok(())
    }
}

#[derive(Default, PartialEq)]
pub struct HermiteSetType13<'a> {
    /// Number of samples to use to build the interpolation
    pub samples: usize,
    /// Total number of records stored in this data
    pub num_records: usize,
    /// State date used for the interpolation
    pub state_data: &'a [f64],
    /// Epochs of each of the state data, must be of the same length as state_data. ANISE expects this to be ordered chronologically!
    pub epoch_data: &'a [f64],
    /// Epoch registry to reduce the search space in epoch data.
    pub epoch_registry: &'a [f64],
}

impl HermiteSetType13<'_> {
    pub fn degree(&self) -> usize {
        2 * self.samples - 1
    }
}

impl fmt::Display for HermiteSetType13<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Some(first), Some(last)) = (self.epoch_data.first(), self.epoch_data.last()) else {
            return write!(f, "Hermite Type 13 (empty)");
        };
        write!(
            f,
            "Hermite Type 13 from {:E} to {:E} with degree {} ({} items, {} epoch directories)",
            Epoch::from_et_seconds(*first),
            Epoch::from_et_seconds(*last),
            self.degree(),
            self.epoch_data.len(),
            self.epoch_registry.len()
        )
    }
}

impl<'a> NAIFDataSet<'a> for HermiteSetType13<'a> {
    type RecordKind = PositionVelocityRecord;
    const DATASET_NAME: &'static str = "Hermite Type 13";

    fn from_f64_slice(slice: &'a [f64]) -> Result<Self, DecodingError> {
        ensure!(
            slice.len() >= 3,
            TooFewDoublesSnafu {
                dataset: Self::DATASET_NAME,
                need: 3_usize,
                got: slice.len()
            }
        );

        // For this kind of record, the metadata is stored at the very end of the dataset
        let num_records_f64 = slice[slice.len() - 1];
        if !num_records_f64.is_finite() {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "number of records",
                    value: num_records_f64,
                    reason: "must be a finite value",
                },
            });
        }
        let num_records = num_records_f64 as usize;

        // NOTE: The Type 12 and 13 specify that the windows size minus one is stored!
        let num_samples_f64 = slice[slice.len() - 2];
        if !num_samples_f64.is_finite() {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "number of interpolation samples",
                    value: num_samples_f64,
                    reason: "must be a finite value",
                },
            });
        }

        // Bound this on the raw f64 rather than after the cast: a large value in the footer
        // saturates the usize cast, so the `+ 1` overflows before the sample count is
        // compared to MAX_SAMPLES, and a negative value would land on zero instead.
        if !(0.0..MAX_SAMPLES as f64).contains(&num_samples_f64) {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "number of interpolation samples",
                    value: num_samples_f64,
                    reason: "window size minus one must be positive and yield at most MAX_SAMPLES (32) samples",
                },
            });
        }

        let samples = num_samples_f64 as usize + 1;
        // A non-empty segment must carry at least a full interpolation window of states.
        // With fewer, evaluate() recentres the window with `last_idx - samples`, which
        // underflows and panics when the segment is queried at an interior epoch.
        if num_records > 0 && num_records < samples {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "number of records",
                    value: num_records as f64,
                    reason: "must be at least the interpolation window size (samples)",
                },
            });
        }
        // NOTE: The ::SIZE returns the C representation memory size of this, but we only want the number of doubles.
        // num_records is an untrusted f64 cast to usize, so a crafted footer value saturates the
        // cast and this record-area size multiply overflows; saturate so the .get below rejects it.
        let state_data_end_idx =
            (PositionVelocityRecord::SIZE / DBL_SIZE).saturating_mul(num_records);
        let state_data =
            slice
                .get(0..state_data_end_idx)
                .ok_or(DecodingError::InaccessibleBytes {
                    start: 0,
                    end: state_data_end_idx,
                    size: slice.len(),
                })?;
        let epoch_data_end_idx = state_data_end_idx + num_records;
        let epoch_data = slice.get(state_data_end_idx..epoch_data_end_idx).ok_or(
            DecodingError::InaccessibleBytes {
                start: state_data_end_idx,
                end: epoch_data_end_idx,
                size: slice.len(),
            },
        )?;
        // And the epoch directory is whatever remains minus the metadata
        let epoch_registry = slice.get(epoch_data_end_idx..slice.len() - 2).ok_or(
            DecodingError::InaccessibleBytes {
                start: epoch_data_end_idx,
                end: slice.len() - 2,
                size: slice.len(),
            },
        )?;

        Ok(Self {
            samples,
            num_records,
            state_data,
            epoch_data,
            epoch_registry,
        })
    }

    fn nth_record(&self, n: usize) -> Result<Self::RecordKind, DecodingError> {
        let rcrd_len = self.state_data.len() / self.num_records;
        Ok(Self::RecordKind::from_slice_f64(
            self.state_data
                .get(n * rcrd_len..(n + 1) * rcrd_len)
                .ok_or(DecodingError::InaccessibleBytes {
                    start: n * rcrd_len,
                    end: (n + 1) * rcrd_len,
                    size: self.state_data.len(),
                })?,
        ))
    }

    fn evaluate<S: NAIFSummaryRecord>(
        &self,
        epoch_et_s: f64,
        _: &S,
        compute_derivative: bool,
    ) -> Result<(Vector3, Vector3), InterpolationError> {
        // Start by doing a binary search on the epoch registry to limit the search space in the total number of epochs.
        if self.epoch_data.is_empty() {
            return Err(InterpolationError::MissingInterpolationData {
                epoch: Epoch::from_et_seconds(epoch_et_s),
            });
        }
        // Check that we even have interpolation data for that time
        let last_epoch =
            *self
                .epoch_data
                .last()
                .ok_or(InterpolationError::MissingInterpolationData {
                    epoch: Epoch::from_et_seconds(epoch_et_s),
                })?;
        // The out-of-domain error below builds epochs from these bounds, and hifitime panics on
        // a non-finite value. check_integrity is not run on the query path, so reject them here.
        if !self.epoch_data[0].is_finite() || !last_epoch.is_finite() {
            return Err(InterpolationError::CorruptedData {
                what: "epoch data contains a non-finite value",
            });
        }
        if epoch_et_s < self.epoch_data[0].next_down() || epoch_et_s > last_epoch.next_up() {
            return Err(InterpolationError::NoInterpolationData {
                req: Epoch::from_et_seconds(epoch_et_s),
                start: Epoch::from_et_seconds(self.epoch_data[0]),
                end: Epoch::from_et_seconds(last_epoch),
            });
        }

        // Search through a reduced data slice if available
        let (search_data_slice, slice_offset) = if self.epoch_registry.is_empty() {
            // No registry, search the entire epoch_data
            (self.epoch_data, 0)
        } else {
            // Use epoch_registry to narrow down the search space.
            // dir_idx is the index of the first registry epoch such that epoch_registry[dir_idx] >= et_target.
            let dir_idx = self
                .epoch_registry
                .partition_point(|&reg_epoch| reg_epoch < epoch_et_s);

            let sub_array_start_idx = if dir_idx == 0 {
                // et_target <= self.epoch_registry[0] (i.e., et_target is before or at the first directory epoch, E_100).
                // Search in the first block of epoch_data (indices 0-99, or up to num_records-1).
                0
            } else {
                // self.epoch_registry[dir_idx - 1] < et_target.
                // The block of 100 epochs in epoch_data starts with the epoch corresponding to
                // the (dir_idx-1)-th entry in epoch_registry. This is E_(dir_idx * 100).
                // Its 0-based index in epoch_data is (dir_idx * 100) - 1.
                (dir_idx * 100) - 1
            };

            // The directory index is derived from the untrusted epoch registry, whose length
            // and values need not agree with num_records. If it lands past the epoch data the
            // slice below would panic, so treat an out-of-range directory as corrupt data.
            if sub_array_start_idx >= self.num_records {
                return Err(InterpolationError::CorruptedData {
                    what: "epoch directory index is out of bounds of the epoch data",
                });
            }

            // The block is at most 100 records long, or fewer if at the end of epoch_data.
            // Ensure end index does not exceed total number of records.
            let sub_array_end_idx = (sub_array_start_idx + 99).min(self.num_records - 1);

            // It's possible num_records is small enough that sub_array_start_idx is already past sub_array_end_idx if not careful,
            // however, epoch_registry is non-empty only if num_records >= 100 (approx), so sub_array_start_idx should be valid.
            // The slice must be valid, e.g. start <= end.
            (
                &self.epoch_data[sub_array_start_idx..=sub_array_end_idx.max(sub_array_start_idx)],
                sub_array_start_idx,
            )
        };

        // A crafted segment can hold a non-finite epoch that check_integrity would reject, but
        // that check is not run on the query path, so guard the comparison rather than
        // unwrapping a failed partial_cmp.
        let mut non_finite_epoch = false;
        let search = search_data_slice.binary_search_by(|epoch_et| {
            epoch_et.partial_cmp(&epoch_et_s).unwrap_or_else(|| {
                non_finite_epoch = true;
                core::cmp::Ordering::Equal
            })
        });
        if non_finite_epoch {
            return Err(InterpolationError::CorruptedData {
                what: "epoch data contains a non-finite value",
            });
        }
        match search {
            Ok(idx) => {
                // Oh wow, this state actually exists, no interpolation needed!
                Ok(self
                    .nth_record(idx + slice_offset)
                    .context(InterpDecodingSnafu)?
                    .to_pos_vel())
            }
            Err(idx) => {
                // We didn't find et_target exactly. `idx` is the insertion point in `search_data_slice`.
                // Convert `idx` (local insertion point) to an absolute index in `self.epoch_data`.
                let absolute_insertion_idx = idx + slice_offset;
                let num_left = self.samples / 2;

                // Ensure that we aren't fetching out of the window
                let mut first_idx = absolute_insertion_idx.saturating_sub(num_left);
                let last_idx = self.num_records.min(first_idx + self.samples);

                // Check that we have enough samples
                if last_idx == self.num_records {
                    first_idx = last_idx - self.samples;
                }

                // Statically allocated arrays of the maximum number of samples
                let mut epochs = [0.0; MAX_SAMPLES];
                let mut xs = [0.0; MAX_SAMPLES];
                let mut ys = [0.0; MAX_SAMPLES];
                let mut zs = [0.0; MAX_SAMPLES];
                let mut vxs = [0.0; MAX_SAMPLES];
                let mut vys = [0.0; MAX_SAMPLES];
                let mut vzs = [0.0; MAX_SAMPLES];
                for (cno, idx) in (first_idx..last_idx).enumerate() {
                    let record = self.nth_record(idx).context(InterpDecodingSnafu)?;
                    xs[cno] = record.x_km;
                    ys[cno] = record.y_km;
                    zs[cno] = record.z_km;
                    vxs[cno] = record.vx_km_s;
                    vys[cno] = record.vy_km_s;
                    vzs[cno] = record.vz_km_s;
                    epochs[cno] = self.epoch_data[idx];
                }

                let (pos_km, vel_km_s) = if compute_derivative {
                    // Build the interpolation polynomials making sure to limit the slices to exactly the number of items we actually used
                    let (x_km, vx_km_s) = hermite_eval(
                        &epochs[..self.samples],
                        &xs[..self.samples],
                        &vxs[..self.samples],
                        epoch_et_s,
                    )?;

                    let (y_km, vy_km_s) = hermite_eval(
                        &epochs[..self.samples],
                        &ys[..self.samples],
                        &vys[..self.samples],
                        epoch_et_s,
                    )?;

                    let (z_km, vz_km_s) = hermite_eval(
                        &epochs[..self.samples],
                        &zs[..self.samples],
                        &vzs[..self.samples],
                        epoch_et_s,
                    )?;

                    // And build the result
                    let pos_km = Vector3::new(x_km, y_km, z_km);
                    let vel_km_s = Vector3::new(vx_km_s, vy_km_s, vz_km_s);

                    (pos_km, vel_km_s)
                } else {
                    // Even without computing the derivatives, Hermite requires the derivative inputs.

                    let x_km = hermite_eval_no_deriv(
                        &epochs[..self.samples],
                        &xs[..self.samples],
                        &vxs[..self.samples],
                        epoch_et_s,
                    )?;

                    let y_km = hermite_eval_no_deriv(
                        &epochs[..self.samples],
                        &ys[..self.samples],
                        &vys[..self.samples],
                        epoch_et_s,
                    )?;

                    let z_km = hermite_eval_no_deriv(
                        &epochs[..self.samples],
                        &zs[..self.samples],
                        &vzs[..self.samples],
                        epoch_et_s,
                    )?;
                    // And build the result
                    let pos_km = Vector3::new(x_km, y_km, z_km);
                    let vel_km_s = Vector3::zeros();

                    (pos_km, vel_km_s)
                };

                Ok((pos_km, vel_km_s))
            }
        }
    }

    fn check_integrity(&self) -> Result<(), IntegrityError> {
        // Verify that none of the data is invalid once when we load it.
        for val in self.epoch_data {
            if !val.is_finite() {
                return Err(IntegrityError::SubNormal {
                    dataset: Self::DATASET_NAME,
                    variable: "one of the epoch data",
                });
            }
        }

        for val in self.epoch_registry {
            if !val.is_finite() {
                return Err(IntegrityError::SubNormal {
                    dataset: Self::DATASET_NAME,
                    variable: "one of the epoch registry data",
                });
            }
        }

        for val in self.state_data {
            if !val.is_finite() {
                return Err(IntegrityError::SubNormal {
                    dataset: Self::DATASET_NAME,
                    variable: "one of the state data",
                });
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod hermite_ut {
    use crate::{
        errors::{DecodingError, IntegrityError},
        naif::daf::NAIFDataSet,
    };

    use super::{HermiteSetType12, HermiteSetType13};

    #[test]
    fn rejects_oversized_window_without_overflow() {
        // A huge finite window size in the footer saturates the `as usize` cast, so the sample
        // count used to be computed as `usize::MAX + 1` and overflowed before the MAX_SAMPLES
        // bound was applied.
        let mut slice = vec![0.0_f64; 16];
        slice[14] = 1e300; // window size minus one
        slice[15] = 2.0; // num_records
        match HermiteSetType13::from_f64_slice(&slice) {
            Ok(_) => panic!("an oversized interpolation window must be rejected"),
            Err(e) => assert_eq!(
                e,
                DecodingError::Integrity {
                    source: IntegrityError::InvalidValue {
                        dataset: "Hermite Type 13",
                        variable: "number of interpolation samples",
                        value: 1e300,
                        reason: "window size minus one must be positive and yield at most MAX_SAMPLES (32) samples",
                    },
                }
            ),
        }

        // Same footer field on the equal-step Type 12 decoder.
        let mut slice = vec![0.0_f64; 10];
        slice[8] = 1e300; // window size minus one
        slice[9] = 1.0; // num_records
        match HermiteSetType12::from_f64_slice(&slice) {
            Ok(_) => panic!("an oversized interpolation window must be rejected"),
            Err(e) => assert_eq!(
                e,
                DecodingError::Integrity {
                    source: IntegrityError::InvalidValue {
                        dataset: "Hermite Type 12",
                        variable: "number of interpolation samples",
                        value: 1e300,
                        reason: "window size minus one must be positive and yield at most MAX_SAMPLES (32) samples",
                    },
                }
            ),
        }
    }

    #[test]
    fn rejects_oversized_num_records_without_overflow() {
        // num_records is read from the footer as an f64 and cast to usize, so a huge finite value
        // saturates the cast and the state-area size multiply `6 * num_records` used to overflow
        // and panic during decode. The equal-step Type 12 decoder already guards this with
        // saturating_mul, so only Type 13 was affected.
        let mut slice = vec![0.0_f64; 20];
        slice[18] = 2.0; // window size minus one
        slice[19] = 6e18; // num_records: 6 * 6e18 exceeds usize::MAX
        match HermiteSetType13::from_f64_slice(&slice) {
            Ok(_) => panic!("an oversized record count must be rejected"),
            Err(e) => assert!(matches!(e, DecodingError::InaccessibleBytes { .. })),
        }
    }

    #[test]
    fn too_small() {
        if HermiteSetType13::from_f64_slice(&[0.1, 0.2])
            != Err(DecodingError::TooFewDoubles {
                dataset: "Hermite Type 13",
                got: 2,
                need: 3,
            })
        {
            panic!("test failure");
        }
    }

    #[test]
    fn invalid_data() {
        // Two metadata, one state, one epoch
        let zeros = [0.0_f64; 2 * 7 + 2];

        let mut invalid_num_records = zeros;
        invalid_num_records[zeros.len() - 1] = f64::INFINITY;
        match HermiteSetType13::from_f64_slice(&invalid_num_records) {
            Ok(_) => panic!("test failed on invalid num records"),
            Err(e) => {
                assert_eq!(
                    e,
                    DecodingError::Integrity {
                        source: IntegrityError::InvalidValue {
                            dataset: "Hermite Type 13",
                            variable: "number of records",
                            value: f64::INFINITY,
                            reason: "must be a finite value",
                        },
                    }
                );
            }
        }

        let mut invalid_num_samples = zeros;
        invalid_num_samples[zeros.len() - 2] = f64::INFINITY;
        match HermiteSetType13::from_f64_slice(&invalid_num_samples) {
            Ok(_) => panic!("test failed on invalid num samples"),
            Err(e) => {
                assert_eq!(
                    e,
                    DecodingError::Integrity {
                        source: IntegrityError::InvalidValue {
                            dataset: "Hermite Type 13",
                            variable: "number of interpolation samples",
                            value: f64::INFINITY,
                            reason: "must be a finite value",
                        },
                    }
                );
            }
        }

        let mut invalid_epoch = zeros;
        invalid_epoch[zeros.len() - 3] = f64::INFINITY;

        let dataset = HermiteSetType13::from_f64_slice(&invalid_epoch).unwrap();
        match dataset.check_integrity() {
            Ok(_) => panic!("test failed on invalid interval_length"),
            Err(e) => {
                assert_eq!(
                    e,
                    IntegrityError::SubNormal {
                        dataset: "Hermite Type 13",
                        variable: "one of the epoch registry data",
                    },
                );
            }
        }

        let mut invalid_record = zeros;
        invalid_record[0] = f64::INFINITY;
        // Force the number of records to be one, otherwise everything is considered the epoch registry
        invalid_record[zeros.len() - 1] = 1.0;

        let dataset = HermiteSetType13::from_f64_slice(&invalid_record).unwrap();
        match dataset.check_integrity() {
            Ok(_) => panic!("test failed on invalid interval_length"),
            Err(e) => {
                assert_eq!(
                    e,
                    IntegrityError::SubNormal {
                        dataset: "Hermite Type 13",
                        variable: "one of the state data",
                    },
                );
            }
        }
    }

    #[test]
    fn rejects_window_larger_than_records_type13() {
        // num_records = 4 but the declared window is samples = 7. evaluate() would recentre the
        // window with `last_idx - samples` and underflow when queried at an interior epoch,
        // so the segment must be rejected at decode time.
        let mut slice = vec![0.0_f64; 30];
        slice[28] = 6.0; // window size - 1 => samples = 7
        slice[29] = 4.0; // num_records
        match HermiteSetType13::from_f64_slice(&slice) {
            Ok(_) => panic!("a window larger than the record count must be rejected"),
            Err(e) => assert_eq!(
                e,
                DecodingError::Integrity {
                    source: IntegrityError::InvalidValue {
                        dataset: "Hermite Type 13",
                        variable: "number of records",
                        value: 4.0,
                        reason: "must be at least the interpolation window size (samples)",
                    },
                }
            ),
        }
    }

    #[test]
    fn type13_registry_index_out_of_bounds() {
        use super::HermiteSetType13;
        use crate::math::interpolation::InterpolationError;
        use crate::naif::spk::summary::SPKSummaryRecord;

        // Two records (12 state doubles + 2 epochs), one epoch-registry entry, window size 2.
        // The registry entry sits below an in-range query epoch, so the directory search yields
        // start index 99, which points past the 2-element epoch data.
        let mut slice = vec![0.0_f64; 17];
        slice[12] = 0.0; // epoch_data[0]
        slice[13] = 100.0; // epoch_data[1]
        slice[14] = -1000.0; // single registry entry, below the query epoch
        slice[15] = 1.0; // samples - 1 => window size 2
        slice[16] = 2.0; // num_records
        let set = HermiteSetType13::from_f64_slice(&slice).unwrap();
        let summary = SPKSummaryRecord::default();
        match set.evaluate(50.0, &summary, true) {
            Ok(_) => panic!("an out-of-range epoch directory must be rejected"),
            Err(e) => assert_eq!(
                e,
                InterpolationError::CorruptedData {
                    what: "epoch directory index is out of bounds of the epoch data",
                }
            ),
        }
    }

    #[test]
    fn type12_zero_records() {
        use super::HermiteSetType12;

        // A Type 12 segment whose trailing metadata declares num_records = 0.
        // nth_record divides record_data.len() by num_records during evaluate, so
        // this must be rejected at decode time rather than panicking later.
        let mut slice = vec![0.0_f64; 10];
        let n = slice.len();
        slice[n - 4] = 0.0; // first state epoch
        slice[n - 3] = 10.0; // step size
        slice[n - 2] = 3.0; // window size - 1 => samples = 4
        slice[n - 1] = 0.0; // num_records = 0

        if HermiteSetType12::from_f64_slice(&slice)
            != Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: "Hermite Type 12",
                    variable: "number of records",
                    value: 0.0,
                    reason: "must be a finite value greater than zero",
                },
            })
        {
            panic!("Type 12 with zero records should be rejected at decode time");
        }
    }

    #[test]
    fn type12_short_record_data() {
        use super::HermiteSetType12;

        // record_data holds six doubles but num_records = 5, so nth_record would compute a
        // record length of one and the PositionVelocityRecord decoder would index past it.
        // Reject the mismatch at decode time.
        let mut slice = vec![0.0_f64; 10];
        let n = slice.len();
        slice[n - 4] = 0.0; // first state epoch
        slice[n - 3] = 1.0; // step size
        slice[n - 2] = 0.0; // window size - 1 => samples = 1
        slice[n - 1] = 5.0; // num_records = 5

        if HermiteSetType12::from_f64_slice(&slice)
            != Err(DecodingError::TooFewDoubles {
                dataset: "Hermite Type 12",
                need: 30,
                got: 6,
            })
        {
            panic!("Type 12 with record data shorter than num_records must be rejected");
        }
    }

    #[test]
    fn type12_zero_step_size_does_not_panic() {
        use super::HermiteSetType12;
        use crate::naif::daf::NAIFDataSet;
        use crate::naif::spk::summary::SPKSummaryRecord;

        // A Type 12 segment whose footer declares a zero step size decodes fine (the size is
        // only checked for finiteness). Evaluating at an interior epoch used to divide the
        // query offset by zero, producing an infinite index that saturated the usize cast and
        // overflowed `first_idx + samples`.
        let num_records = 4;
        let mut slice = vec![0.0_f64; num_records * 6 + 4];
        let n = slice.len();
        slice[n - 4] = 0.0; // first state epoch
        slice[n - 3] = 0.0; // step size
        slice[n - 2] = 3.0; // window size - 1 => samples = 4
        slice[n - 1] = num_records as f64;

        let dataset = HermiteSetType12::from_f64_slice(&slice).unwrap();

        let summary = SPKSummaryRecord {
            start_epoch_et_s: 0.0,
            end_epoch_et_s: 100.0,
            ..Default::default()
        };

        assert!(
            dataset.evaluate(50.0, &summary, true).is_err(),
            "zero step size must error, not panic"
        );
    }

    #[test]
    fn type12_large_offset_does_not_overflow() {
        use super::HermiteSetType12;
        use crate::naif::daf::NAIFDataSet;
        use crate::naif::spk::summary::SPKSummaryRecord;

        // The step size is nonzero and finite, so the zero-step guard does not apply, yet a
        // query epoch far from the segment start makes `float_index` a huge finite value that
        // saturates the usize cast to usize::MAX. `first_idx + samples` then overflowed.
        let num_records = 4;
        let mut slice = vec![0.0_f64; num_records * 6 + 4];
        let n = slice.len();
        slice[n - 4] = 0.0; // first state epoch
        slice[n - 3] = 1.0; // step size (nonzero, finite)
        slice[n - 2] = 3.0; // window size - 1 => samples = 4
        slice[n - 1] = num_records as f64;

        let dataset = HermiteSetType12::from_f64_slice(&slice).unwrap();

        let summary = SPKSummaryRecord {
            start_epoch_et_s: 0.0,
            end_epoch_et_s: 3e19,
            ..Default::default()
        };

        // Must not panic: the offset is clamped to the last window like any past-the-end query.
        let (pos, vel) = dataset.evaluate(2e19, &summary, true).unwrap();
        assert!(pos.iter().all(|v| v.is_finite()));
        assert!(vel.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn test_hermite_type12() {
        use super::HermiteSetType12;
        use crate::naif::spk::summary::SPKSummaryRecord;

        // Construct a synthetic HermiteSetType12
        let num_records = 10;
        let samples = 4; // Window size 4, degree 7
        let step_size_s = 10.0;
        let first_epoch_s = 100.0;

        let mut record_data = Vec::with_capacity(num_records * 6);
        for i in 0..num_records {
            let t = first_epoch_s + (i as f64) * step_size_s;
            // Linear motion: x = t, y = 2*t, z = 3*t
            record_data.push(t); // x
            record_data.push(2.0 * t); // y
            record_data.push(3.0 * t); // z
            record_data.push(1.0); // vx
            record_data.push(2.0); // vy
            record_data.push(3.0); // vz
        }

        // Add metadata at the end
        let mut slice_data = record_data.clone();
        slice_data.push(first_epoch_s);
        slice_data.push(step_size_s);
        slice_data.push((samples - 1) as f64); // stores window size - 1
        slice_data.push(num_records as f64);

        let dataset = HermiteSetType12::from_f64_slice(&slice_data).unwrap();
        assert_eq!(dataset.samples, samples);
        assert_eq!(dataset.num_records, num_records);

        let summary = SPKSummaryRecord {
            start_epoch_et_s: first_epoch_s,
            end_epoch_et_s: first_epoch_s + (num_records as f64 - 1.0) * step_size_s,
            ..Default::default()
        };

        // Test exact match
        let epoch = 120.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert!((result.0.x - 120.0).abs() < 1e-12);
        assert!((result.0.y - 240.0).abs() < 1e-12);
        assert!((result.1.x - 1.0).abs() < 1e-12);

        // Test interpolation
        let epoch = 125.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert!((result.0.x - 125.0).abs() < 1e-12);
        assert!((result.0.y - 250.0).abs() < 1e-12);
        assert!((result.1.x - 1.0).abs() < 1e-12);

        // Test boundary case: near start
        let epoch = 105.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert!((result.0.x - 105.0).abs() < 1e-12);

        // Test boundary case: near end
        let epoch = 185.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert!((result.0.x - 185.0).abs() < 1e-12);
    }

    #[test]
    fn non_finite_epoch_data_is_rejected() {
        use crate::naif::spk::summary::SPKSummaryRecord;
        // A crafted Type 13 segment whose epoch directory holds a NaN reaches the binary search
        // with a non-finite comparand. check_integrity would catch it, but it is not run on the
        // query path, so the comparator used to panic on the failed partial_cmp.
        let state_data = [0.0_f64; 7];
        let epoch_data = [f64::NAN];
        let dataset = HermiteSetType13 {
            samples: 1,
            num_records: 1,
            state_data: &state_data,
            epoch_data: &epoch_data,
            epoch_registry: &[],
        };
        let summary = SPKSummaryRecord::default();
        assert!(
            dataset.evaluate(0.0, &summary, true).is_err(),
            "a non-finite epoch must error, not panic"
        );
    }

    #[test]
    fn type13_odd_window_at_segment_end() {
        use crate::naif::spk::summary::SPKSummaryRecord;
        // An odd window was one record short at the end of the segment.
        let epoch_data = [100.0, 110.0, 120.0, 130.0];
        let state_data: Vec<f64> = epoch_data
            .iter()
            .flat_map(|t| [t + 1000.0, 0.0, 0.0, 1.0, 0.0, 0.0])
            .collect();
        let dataset = HermiteSetType13 {
            samples: 3,
            num_records: 4,
            state_data: &state_data,
            epoch_data: &epoch_data,
            epoch_registry: &[],
        };
        let summary = SPKSummaryRecord::default();
        let (pos, vel) = dataset.evaluate(125.0, &summary, true).unwrap();
        assert!((pos.x - 1125.0).abs() < 1e-12);
        assert!((vel.x - 1.0).abs() < 1e-12);
    }

    #[test]
    fn non_finite_bounding_epoch_is_rejected() {
        use crate::naif::spk::summary::SPKSummaryRecord;
        // The out-of-domain error is built from the first and last epochs, which hifitime
        // panics on when non-finite. Query outside the finite bound of each crafted segment.
        let state_data = [0.0_f64; 12];
        let summary = SPKSummaryRecord::default();
        for (epoch_data, query) in [
            ([f64::NAN, 10.0], 20.0),
            ([f64::NEG_INFINITY, 10.0], 20.0),
            ([10.0, f64::INFINITY], 0.0),
        ] {
            let dataset = HermiteSetType13 {
                samples: 1,
                num_records: 2,
                state_data: &state_data,
                epoch_data: &epoch_data,
                epoch_registry: &[],
            };
            assert!(
                dataset.evaluate(query, &summary, true).is_err(),
                "a non-finite bounding epoch must error, not panic"
            );
        }
    }
}
