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

use crate::{
    DBL_SIZE,
    errors::{DecodingError, IntegrityError, TooFewDoublesSnafu},
    math::{
        Vector3,
        interpolation::{
            InterpDecodingSnafu, InterpolationError, MAX_SAMPLES, lagrange_eval_no_deriv,
        },
    },
    naif::daf::{NAIFDataRecord, NAIFDataSet, NAIFRecord, NAIFSummaryRecord},
};

use super::posvel::PositionVelocityRecord;

#[derive(PartialEq)]
pub struct LagrangeSetType8<'a> {
    pub first_state_epoch: Epoch,
    pub step_size: Duration,
    pub degree: usize,
    pub num_records: usize,
    pub record_data: &'a [f64],
}

impl fmt::Display for LagrangeSetType8<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Lagrange Type 8: start: {:E}\tstep: {}\twindow size: {}\tnum records: {}\tlen data: {}",
            self.first_state_epoch,
            self.step_size,
            self.degree,
            self.num_records,
            self.record_data.len()
        )
    }
}

impl<'a> NAIFDataSet<'a> for LagrangeSetType8<'a> {
    type RecordKind = PositionVelocityRecord;
    const DATASET_NAME: &'static str = "Lagrange Type 8";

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
        // Bound the degree on the raw f64 rather than after the cast: a large value in the
        // footer saturates the usize cast, so `degree + 1` overflows before the window size
        // is compared to MAX_SAMPLES, and a negative or NaN value would land on zero instead.
        let degree_f64 = slice[slice.len() - 2];
        if !(0.0..MAX_SAMPLES as f64).contains(&degree_f64) {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "interpolation window size",
                    value: degree_f64,
                    reason: "degree must be positive and its window size (degree + 1) at most MAX_SAMPLES (32)",
                },
            });
        }
        let degree = degree_f64 as usize;
        let num_records = slice[slice.len() - 1] as usize;

        let record_data = &slice[0..slice.len() - 4];
        // num_records is an untrusted f64 cast to usize, so a crafted footer value saturates the
        // cast and the record-area size multiply overflows before the length check runs. Match the
        // Type 12 Hermite decoder and compute the size with saturating_mul.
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
            degree,
            num_records,
            record_data,
        })
    }

    fn nth_record(&self, n: usize) -> Result<Self::RecordKind, DecodingError> {
        let rcrd_len = 6;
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
        _: &S,
        compute_derivative: bool,
    ) -> Result<(Vector3, Vector3), InterpolationError> {
        let t0 = self.first_state_epoch.to_et_seconds();
        let h = self.step_size.to_seconds();

        if h.abs() < f64::EPSILON {
            return Err(InterpolationError::CorruptedData {
                what: "step size is zero",
            });
        }

        // Find the index such that t0 + idx * h <= et < t0 + (idx + 1) * h
        let idx_f = (epoch_et_s - t0) / h;

        // Exact match check
        if (idx_f - idx_f.round()).abs() < 1e-12 {
            let idx = idx_f.round() as isize;
            if idx >= 0 && idx < self.num_records as isize {
                return Ok(self
                    .nth_record(idx as usize)
                    .context(InterpDecodingSnafu)?
                    .to_pos_vel());
            }
        }

        let group_size = self.degree + 1;
        let idx = idx_f.floor() as isize;

        // Selection logic from SPICE: centered as closely as possible.
        // For N points, if target is in [t_i, t_{i+1}], we use i - (N-1)/2 as the first index.
        // `idx` is a saturating float-to-int cast of (epoch - first_state_epoch) / step_size, both
        // read from the segment footer, so a crafted kernel can drive it to isize::MIN; subtract
        // with saturation so the following clamps run instead of underflowing.
        let first_idx = idx
            .saturating_sub((group_size as isize - 1) / 2)
            .max(0)
            .min((self.num_records as isize - group_size as isize).max(0));

        let last_idx = (first_idx + group_size as isize).min(self.num_records as isize);
        let actual_group_size = (last_idx - first_idx) as usize;

        // Statically allocated arrays of the maximum number of samples
        let mut epochs = [0.0; MAX_SAMPLES];
        let mut xs = [0.0; MAX_SAMPLES];
        let mut ys = [0.0; MAX_SAMPLES];
        let mut zs = [0.0; MAX_SAMPLES];
        let mut vxs = [0.0; MAX_SAMPLES];
        let mut vys = [0.0; MAX_SAMPLES];
        let mut vzs = [0.0; MAX_SAMPLES];

        for (cno, cur_idx) in (first_idx..last_idx).enumerate() {
            let record = self
                .nth_record(cur_idx as usize)
                .context(InterpDecodingSnafu)?;
            xs[cno] = record.x_km;
            ys[cno] = record.y_km;
            zs[cno] = record.z_km;
            if compute_derivative {
                vxs[cno] = record.vx_km_s;
                vys[cno] = record.vy_km_s;
                vzs[cno] = record.vz_km_s;
            }
            epochs[cno] = t0 + (cur_idx as f64) * h;
        }

        let x_km = lagrange_eval_no_deriv(
            &epochs[..actual_group_size],
            &xs[..actual_group_size],
            epoch_et_s,
        )?;
        let y_km = lagrange_eval_no_deriv(
            &epochs[..actual_group_size],
            &ys[..actual_group_size],
            epoch_et_s,
        )?;
        let z_km = lagrange_eval_no_deriv(
            &epochs[..actual_group_size],
            &zs[..actual_group_size],
            epoch_et_s,
        )?;

        let vel_km_s = if compute_derivative {
            let vx_km_s = lagrange_eval_no_deriv(
                &epochs[..actual_group_size],
                &vxs[..actual_group_size],
                epoch_et_s,
            )?;
            let vy_km_s = lagrange_eval_no_deriv(
                &epochs[..actual_group_size],
                &vys[..actual_group_size],
                epoch_et_s,
            )?;
            let vz_km_s = lagrange_eval_no_deriv(
                &epochs[..actual_group_size],
                &vzs[..actual_group_size],
                epoch_et_s,
            )?;
            Vector3::new(vx_km_s, vy_km_s, vz_km_s)
        } else {
            Vector3::zeros()
        };

        Ok((Vector3::new(x_km, y_km, z_km), vel_km_s))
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

#[derive(PartialEq)]
pub struct LagrangeSetType9<'a> {
    pub degree: usize,
    pub num_records: usize,
    pub state_data: &'a [f64],
    pub epoch_data: &'a [f64],
    pub epoch_registry: &'a [f64],
}

impl fmt::Display for LagrangeSetType9<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Some(first), Some(last)) = (self.epoch_data.first(), self.epoch_data.last()) else {
            return write!(f, "Lagrange Type 9 (empty)");
        };
        write!(
            f,
            "Lagrange Type 9 from {:E} to {:E} with degree {} ({} items, {} epoch directories)",
            Epoch::from_et_seconds(*first),
            Epoch::from_et_seconds(*last),
            self.degree,
            self.epoch_data.len(),
            self.epoch_registry.len()
        )
    }
}

impl<'a> NAIFDataSet<'a> for LagrangeSetType9<'a> {
    type RecordKind = PositionVelocityRecord;
    const DATASET_NAME: &'static str = "Lagrange Type 9";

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
        let num_records = slice[slice.len() - 1] as usize;
        // Bound the degree on the raw f64 rather than after the cast: a large value in the
        // footer saturates the usize cast, so `degree + 1` overflows before the window size
        // is compared to MAX_SAMPLES, and a negative or NaN value would land on zero instead.
        let degree_f64 = slice[slice.len() - 2];
        if !(0.0..MAX_SAMPLES as f64).contains(&degree_f64) {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "interpolation window size",
                    value: degree_f64,
                    reason: "degree must be positive and its window size (degree + 1) at most MAX_SAMPLES (32)",
                },
            });
        }
        let degree = degree_f64 as usize;
        // A non-empty segment must carry at least a full interpolation window of states.
        // With fewer, evaluate() recentres the window with `last_idx - group_size`, which
        // underflows and panics when the segment is queried at an interior epoch.
        if num_records > 0 && num_records < degree + 1 {
            return Err(DecodingError::Integrity {
                source: IntegrityError::InvalidValue {
                    dataset: Self::DATASET_NAME,
                    variable: "number of records",
                    value: num_records as f64,
                    reason: "must be at least the interpolation window size (degree + 1)",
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
            degree,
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
        if epoch_et_s < self.epoch_data[0] - 1e-7 || epoch_et_s > last_epoch + 1e-7 {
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

        // Now, perform a binary search on the epochs themselves. A crafted segment can hold a
        // non-finite epoch that check_integrity would reject, but that check is not run on the
        // query path, so guard the comparison rather than unwrapping a failed partial_cmp.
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
                // We didn't find it, so let's build an interpolation here.
                let absolute_insertion_idx = idx + slice_offset;
                let group_size = self.degree + 1;
                let num_left = group_size / 2;

                // Ensure that we aren't fetching out of the window
                let mut first_idx = absolute_insertion_idx.saturating_sub(num_left);
                let last_idx = self.num_records.min(first_idx + group_size);

                // Check that we have enough samples
                if last_idx == self.num_records {
                    first_idx = last_idx - group_size;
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
                    if compute_derivative {
                        vxs[cno] = record.vx_km_s;
                        vys[cno] = record.vy_km_s;
                        vzs[cno] = record.vz_km_s;
                    }
                    epochs[cno] = self.epoch_data[idx];
                }

                // TODO: Build a container that uses the underlying data and provides an index into it.

                // Build the interpolation polynomials making sure to limit the slices to exactly the number of items we actually used
                // The other ones are zeros, which would cause the interpolation function to fail.
                let x_km =
                    lagrange_eval_no_deriv(&epochs[..group_size], &xs[..group_size], epoch_et_s)?;

                let y_km =
                    lagrange_eval_no_deriv(&epochs[..group_size], &ys[..group_size], epoch_et_s)?;

                let z_km =
                    lagrange_eval_no_deriv(&epochs[..group_size], &zs[..group_size], epoch_et_s)?;

                let vel_km_s = if compute_derivative {
                    let vx_km_s = lagrange_eval_no_deriv(
                        &epochs[..group_size],
                        &vxs[..group_size],
                        epoch_et_s,
                    )?;
                    let vy_km_s = lagrange_eval_no_deriv(
                        &epochs[..group_size],
                        &vys[..group_size],
                        epoch_et_s,
                    )?;
                    let vz_km_s = lagrange_eval_no_deriv(
                        &epochs[..group_size],
                        &vzs[..group_size],
                        epoch_et_s,
                    )?;
                    Vector3::new(vx_km_s, vy_km_s, vz_km_s)
                } else {
                    Vector3::zeros()
                };

                // And build the result
                let pos_km = Vector3::new(x_km, y_km, z_km);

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
mod ut_lagrange {
    use super::*;
    use crate::naif::spk::summary::SPKSummaryRecord;
    use hifitime::Epoch;

    #[test]
    fn rejects_oversized_window_without_overflow() {
        // A huge finite degree in the footer saturates the `as usize` cast, so the window size
        // used to be computed as `usize::MAX + 1` and overflowed before the MAX_SAMPLES bound
        // was applied.
        let mut slice = vec![0.0_f64; 20];
        slice[18] = 1e300; // degree
        slice[19] = 2.0; // num_records
        match LagrangeSetType9::from_f64_slice(&slice) {
            Ok(_) => panic!("an oversized interpolation window must be rejected"),
            Err(e) => assert_eq!(
                e,
                DecodingError::Integrity {
                    source: IntegrityError::InvalidValue {
                        dataset: "Lagrange Type 9",
                        variable: "interpolation window size",
                        value: 1e300,
                        reason: "degree must be positive and its window size (degree + 1) at most MAX_SAMPLES (32)",
                    },
                }
            ),
        }

        // Same footer field on the equal-step Type 8 decoder.
        let mut slice = vec![0.0_f64; 10];
        slice[8] = 1e300; // degree
        slice[9] = 1.0; // num_records
        match LagrangeSetType8::from_f64_slice(&slice) {
            Ok(_) => panic!("an oversized interpolation window must be rejected"),
            Err(e) => assert_eq!(
                e,
                DecodingError::Integrity {
                    source: IntegrityError::InvalidValue {
                        dataset: "Lagrange Type 8",
                        variable: "interpolation window size",
                        value: 1e300,
                        reason: "degree must be positive and its window size (degree + 1) at most MAX_SAMPLES (32)",
                    },
                }
            ),
        }
    }

    #[test]
    fn rejects_oversized_num_records_without_overflow() {
        // num_records is read from the footer as an f64 and cast to usize, so a huge finite value
        // saturates the cast and the record-area size multiply `6 * num_records` used to overflow
        // and panic during decode. The equal-step Type 8 decoder builds the record slice length
        // from that product directly.
        let mut slice = vec![0.0_f64; 20];
        slice[18] = 2.0; // degree
        slice[19] = 6e18; // num_records: 6 * 6e18 exceeds usize::MAX
        match LagrangeSetType8::from_f64_slice(&slice) {
            Ok(_) => panic!("an oversized record count must be rejected"),
            Err(e) => assert!(matches!(e, DecodingError::TooFewDoubles { .. })),
        }

        // The unequal-step Type 9 decoder slices the state area with the same product.
        let mut slice = vec![0.0_f64; 20];
        slice[18] = 2.0; // degree
        slice[19] = 6e18; // num_records
        match LagrangeSetType9::from_f64_slice(&slice) {
            Ok(_) => panic!("an oversized record count must be rejected"),
            Err(e) => assert!(matches!(e, DecodingError::InaccessibleBytes { .. })),
        }
    }

    #[test]
    fn rejects_window_larger_than_records_type9() {
        // num_records = 4 but the declared window is degree + 1 = 7. evaluate() would recentre
        // the window with `last_idx - group_size` and underflow when queried at an interior
        // epoch, so the segment must be rejected at decode time.
        let mut slice = vec![0.0_f64; 30];
        slice[28] = 6.0; // degree => window size 7
        slice[29] = 4.0; // num_records
        match LagrangeSetType9::from_f64_slice(&slice) {
            Ok(_) => panic!("a window larger than the record count must be rejected"),
            Err(e) => assert_eq!(
                e,
                DecodingError::Integrity {
                    source: IntegrityError::InvalidValue {
                        dataset: "Lagrange Type 9",
                        variable: "number of records",
                        value: 4.0,
                        reason: "must be at least the interpolation window size (degree + 1)",
                    },
                }
            ),
        }
    }

    #[test]
    fn type9_registry_index_out_of_bounds() {
        // Two records (12 state doubles + 2 epochs), one epoch-registry entry, window size 2.
        // The registry entry sits below an in-range query epoch, so the directory search yields
        // start index 99, which points past the 2-element epoch data.
        let mut slice = vec![0.0_f64; 17];
        slice[12] = 0.0; // epoch_data[0]
        slice[13] = 100.0; // epoch_data[1]
        slice[14] = -1000.0; // single registry entry, below the query epoch
        slice[15] = 1.0; // degree => window size 2
        slice[16] = 2.0; // num_records
        let set = LagrangeSetType9::from_f64_slice(&slice).unwrap();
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
    fn test_lagrange_type8() {
        let num_records = 100;
        let degree = 3;
        let h = 60.0;
        let t0 = Epoch::from_et_seconds(0.0);

        let mut record_data = Vec::with_capacity(num_records * 6);
        for i in 0..num_records {
            let t = (i as f64) * h;
            // Quadratic motion: x = t^2 + t + 1, vx = 2t + 1
            record_data.push(t * t + t + 1.0); // x
            record_data.push(0.0); // y
            record_data.push(0.0); // z
            record_data.push(2.0 * t + 1.0); // vx
            record_data.push(0.0); // vy
            record_data.push(0.0); // vz
        }

        let dataset = LagrangeSetType8 {
            first_state_epoch: t0,
            step_size: h.seconds(),
            degree,
            num_records,
            record_data: &record_data,
        };

        let summary = SPKSummaryRecord::default();

        // Test exact match
        let epoch = 60.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert!((result.0.x - (60.0 * 60.0 + 60.0 + 1.0)).abs() < 1e-12);
        assert!((result.1.x - (2.0 * 60.0 + 1.0)).abs() < 1e-12);

        // Test interpolation (mid-point of an interval)
        let epoch = 90.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        // Since motion is quadratic and degree is 3, Lagrange should be exact.
        assert!((result.0.x - (90.0 * 90.0 + 90.0 + 1.0)).abs() < 1e-12);
        assert!((result.1.x - (2.0 * 90.0 + 1.0)).abs() < 1e-12);

        // Test near start
        let epoch = 10.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert!((result.0.x - (10.0 * 10.0 + 10.0 + 1.0)).abs() < 1e-12);

        // Test near end
        let epoch = (num_records as f64 - 1.5) * h;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        let et = (num_records as f64 - 1.5) * h;
        assert!((result.0.x - (et * et + et + 1.0)).abs() < 1e-12);
    }

    #[test]
    fn test_lagrange_optimization() {
        // Construct a synthetic LagrangeSetType9
        let num_records = 250;
        let degree = 1; // Linear interpolation
        let mut epoch_data = Vec::with_capacity(num_records);
        let mut state_data = Vec::with_capacity(num_records * 6);
        let mut epoch_registry = Vec::new();

        for i in 0..num_records {
            let t = i as f64;
            epoch_data.push(t);
            // Linear motion: x = t, y = 2*t, z = 3*t
            state_data.push(t); // x
            state_data.push(2.0 * t); // y
            state_data.push(3.0 * t); // z
            state_data.push(1.0); // vx
            state_data.push(2.0); // vy
            state_data.push(3.0); // vz

            // Build registry every 100 records (indices 99, 199, ...)
            if (i + 1) % 100 == 0 {
                epoch_registry.push(t);
            }
        }

        let dataset = LagrangeSetType9 {
            degree,
            num_records,
            state_data: &state_data,
            epoch_data: &epoch_data,
            epoch_registry: &epoch_registry,
        };

        let summary = SPKSummaryRecord::default();

        // Test exact match
        let epoch = 10.0;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert_eq!(result.0.x, 10.0);

        // Test interpolation
        let epoch = 10.5;
        let result = dataset.evaluate(epoch, &summary, true).unwrap();
        assert_eq!(result.0.x, 10.5);
        assert_eq!(result.0.y, 21.0);

        // Test boundary of registry block

        // Target: 99.5.
        // partition_point(|x| x < 99.5): returns 1.
        // sub_array_start_idx = 99.
        // Slice: 99..=198.
        // 99.5 is > epoch_data[99] (99.0).
        let epoch = 99.5;
        let result = dataset.evaluate(epoch, &summary, false).unwrap();
        assert_eq!(result.0.x, 99.5);

        // Target: 100.5.
        // partition_point(|x| x < 100.5): 1.
        // Same slice. 100.5 is in 99..=198.
        let epoch = 100.5;
        let result = dataset.evaluate(epoch, &summary, false).unwrap();
        assert_eq!(result.0.x, 100.5);

        // Target: 200.5
        // partition_point(|x| x < 200.5): 2.
        // dir_idx = 2.
        // start = 199.
        // Slice 199..=249.
        let epoch = 200.5;
        let result = dataset.evaluate(epoch, &summary, false).unwrap();
        assert_eq!(result.0.x, 200.5);
    }

    #[test]
    fn type8_far_first_epoch_does_not_underflow() {
        // A crafted Type 8 (equal-step Lagrange) segment whose footer places the first state
        // epoch enormously far from the query epoch. from_f64_slice only checks that epoch for
        // finiteness, so the record ratio (epoch - first_state_epoch) / step_size floors to a
        // saturated isize::MIN, and centring the interpolation window subtracted from it and
        // underflowed (panicking under overflow checks) before the clamps ran. Unlike its
        // sibling datatypes, Type 8 evaluate performs no epoch-in-domain check either.
        let num_records = 4;
        let mut slice = vec![0.0_f64; num_records * 6 + 4];
        let n = slice.len();
        slice[n - 4] = 1e13; // first state epoch, far ahead of the query
        slice[n - 3] = 1e-9; // step size: nonzero and above EPSILON, but tiny enough to amplify
        slice[n - 2] = 2.0; // degree => window size 3
        slice[n - 1] = num_records as f64;

        let dataset = LagrangeSetType8::from_f64_slice(&slice).unwrap();
        let summary = SPKSummaryRecord {
            start_epoch_et_s: 0.0,
            end_epoch_et_s: 100.0,
            ..Default::default()
        };
        // (0 - 1e13) / 1e-9 floors to a value below isize::MIN, so the cast saturates and the
        // window-centring subtraction underflowed. Must not panic; the window clamps to the start.
        let _ = dataset.evaluate(0.0, &summary, true);
    }

    #[test]
    fn non_finite_epoch_data_is_rejected() {
        // A crafted Type 9 segment whose epoch directory holds a NaN reaches the binary search
        // with a non-finite comparand. check_integrity would catch it, but it is not run on the
        // query path, so the comparator used to panic on the failed partial_cmp.
        let state_data = [0.0_f64; 6];
        let epoch_data = [f64::NAN];
        let dataset = LagrangeSetType9 {
            degree: 0,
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
    fn type9_odd_window_at_segment_end() {
        // An odd window (even degree) was one record short at the end of the segment.
        let epoch_data = [100.0, 110.0, 120.0, 130.0];
        let state_data: Vec<f64> = epoch_data
            .iter()
            .flat_map(|t| [t + 1000.0, 0.0, 0.0, 1.0, 0.0, 0.0])
            .collect();
        let dataset = LagrangeSetType9 {
            degree: 2,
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
        // The out-of-domain error is built from the first and last epochs, which hifitime
        // panics on when non-finite. Query outside the finite bound of each crafted segment.
        let state_data = [0.0_f64; 12];
        let summary = SPKSummaryRecord::default();
        for (epoch_data, query) in [
            ([f64::NAN, 10.0], 20.0),
            ([f64::NEG_INFINITY, 10.0], 20.0),
            ([10.0, f64::INFINITY], 0.0),
        ] {
            let dataset = LagrangeSetType9 {
                degree: 0,
                num_records: 2,
                state_data: &state_data,
                epoch_data: &epoch_data,
                epoch_registry: &[],
            };
            assert!(
                dataset.evaluate(query, &summary, false).is_err(),
                "a non-finite bounding epoch must error, not panic"
            );
        }
    }
}
