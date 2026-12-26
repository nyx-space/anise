/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use anise::constants::orientations::{ECLIPJ2000, ITRF20, J2000_TO_ECLIPJ2000_ANGLE_RAD};
use anise::math::interpolation::{chebyshev_eval, chebyshev_eval_no_deriv};
use anise::math::rotation::{DCM, Quaternion, r1, r1_dot, r3, r3_dot};
use anise::naif::BPC;
use anise::naif::daf::NAIFDataSet;
use anise::naif::daf::datatypes::Type2ChebyshevSet;
use hifitime::Epoch;
use log::info;
use rayon::prelude::*;
use snafu::ResultExt;

use crate::bpc::celestial_to_terrestrial;
use crate::eop::{BpcBuildSnafu, EopError, EopSeries};

/// Default number of uniformly spaced out-of-sample points per Chebyshev record (including both
/// interval endpoints) evaluated during BPC fit validation.
///
/// 37 is prime (avoiding harmonic aliasing with the degree-15 `T_16` error lobes), evaluates every
/// 40 minutes including the exact midpoint on a 1-day interval, and nods to the 37 s TAI-UTC
/// leap-second offset.
pub const DEFAULT_VALIDATION_SAMPLES_PER_RECORD: usize = 37;
/// Reference model string recorded in validation reports.
pub const VALIDATION_REFERENCE_MODEL: &str = "SOFA IAU 2006/2000A CIO (direct)";
/// WGS84 / IERS 2010 Earth equatorial radius in meters (6,378.137 km) used to express
/// angular fitting residuals as equivalent equatorial surface displacement.
const EARTH_EQUATORIAL_RADIUS_M: f64 = 6_378_137.0;

/// Out-of-sample fitting accuracy and boundary-continuity statistics for a generated Earth BPC.
#[derive(Clone, Debug, PartialEq)]
pub struct BpcValidationReport {
    /// Reference transformation model evaluated at each validation sample.
    pub reference_model: &'static str,
    /// Number of Type 2 Chebyshev records in the BPC segment.
    pub num_records: usize,
    /// Number of uniformly spaced evaluation points per record (including endpoints).
    pub samples_per_record: usize,
    /// Total number of orientation error samples (`num_records * samples_per_record`).
    pub total_samples: usize,
    /// Root-mean-square 3D geodesic orientation fitting error in degrees.
    pub rms_error_deg: f64,
    /// 95th percentile 3D geodesic orientation fitting error in degrees.
    pub p95_error_deg: f64,
    /// Maximum 3D geodesic orientation fitting error in degrees.
    pub max_error_deg: f64,
    /// Epoch at which `max_error_deg` occurred.
    pub max_error_epoch: Epoch,
    /// Equivalent equatorial surface displacement of `max_error_deg` in meters
    /// (`max_error_deg.to_radians() * 6_378_137.0`).
    pub max_surface_error_m: f64,
    /// Maximum 3D geodesic angular jump between adjacent Chebyshev records at shared boundaries
    /// (`record[i](tau=+1)` vs `record[i+1](tau=-1)`) in degrees. Zero if `num_records < 2`.
    pub max_boundary_discontinuity_deg: f64,
    /// Boundary epoch at which `max_boundary_discontinuity_deg` occurred (`None` if `num_records < 2`).
    pub max_boundary_discontinuity_epoch: Option<Epoch>,
    /// Maximum inertial angular-velocity discontinuity across adjacent Chebyshev records at shared
    /// boundaries in deg/s. Zero if `num_records < 2`.
    pub max_boundary_rate_discontinuity_deg_s: f64,
}

/// Validates a generated `ITRF20` Earth BPC against direct SOFA IAU 2006/2000A evaluation using
/// `samples_per_record` uniformly spaced points per Chebyshev record (including both endpoints
/// `tau = -1` and `tau = +1`), and measures orientation and angular-velocity continuity across
/// every internal record boundary.
pub fn validate_earth_bpc(
    bpc: &BPC,
    eop: &EopSeries,
    samples_per_record: usize,
) -> Result<BpcValidationReport, EopError> {
    if samples_per_record < 2 {
        return Err(EopError::InvalidConfig {
            details: format!(
                "validation samples_per_record must be at least 2 (got {samples_per_record})"
            ),
        });
    }

    let (_summary, daf_idx, idx_in_bpc) = bpc.summary_from_id(ITRF20).context(BpcBuildSnafu)?;
    let dataset = bpc
        .nth_data::<Type2ChebyshevSet>(daf_idx, idx_in_bpc)
        .context(BpcBuildSnafu)?;

    let num_records = dataset.num_records;
    let degree = dataset.degree();
    let r1_neg_eps0 = r1(-J2000_TO_ECLIPJ2000_ANGLE_RAD);

    let taus: Vec<f64> = (0..samples_per_record)
        .map(|k| -1.0 + 2.0 * (k as f64) / ((samples_per_record - 1) as f64))
        .collect();

    struct RecordValidation {
        errors_deg: Vec<f64>,
        sum_sq: f64,
        max_err_deg: f64,
        max_err_epoch: Epoch,
        left_dcm: DCM,
        right_dcm: DCM,
        right_epoch: Epoch,
    }

    info!(
        "Validating {num_records} Chebyshev records ({samples_per_record} samples/record) against {VALIDATION_REFERENCE_MODEL}..."
    );

    let per_record: Vec<RecordValidation> = (0..num_records)
        .into_par_iter()
        .map(|rec_idx| {
            let rec = dataset
                .nth_record(rec_idx)
                .map_err(|source| EopError::InvalidConfig {
                    details: format!("failed to decode Chebyshev record {rec_idx}: {source}"),
                })?;
            let radius_s = rec.radius.to_seconds();
            let midpoint_et_s = rec.midpoint_et_s;

            let mut errors_deg = Vec::with_capacity(samples_per_record);
            let mut sum_sq = 0.0_f64;
            let mut max_err_deg = -1.0_f64;
            let mut max_err_epoch = Epoch::from_et_seconds(midpoint_et_s);
            let mut left_dcm = DCM::identity(ECLIPJ2000, ITRF20);
            let mut right_dcm = DCM::identity(ECLIPJ2000, ITRF20);
            let mut right_epoch = Epoch::from_et_seconds(midpoint_et_s + radius_s);

            for (k, &tau) in taus.iter().enumerate() {
                let epoch_et_s = midpoint_et_s + radius_s * tau;
                let epoch = Epoch::from_et_seconds(epoch_et_s);
                let is_left = k == 0;
                let is_right = k == samples_per_record - 1;

                let fit_dcm = if is_left || is_right {
                    let (angles, rates) = chebyshev_eval(
                        tau,
                        rec.x_coeffs,
                        rec.y_coeffs,
                        rec.z_coeffs,
                        radius_s,
                        epoch_et_s,
                        degree,
                    )
                    .map_err(|source| EopError::InvalidConfig {
                        details: format!(
                            "Chebyshev evaluation failed on record {rec_idx} at tau={tau}: {source}"
                        ),
                    })?;

                    let ra = angles[0];
                    let dec = angles[1];
                    let twist = angles[2];
                    let r3_twist = r3(twist);
                    let r1_dec = r1(dec);
                    let r3_ra = r3(ra);
                    let rot_mat = r3_twist * r1_dec * r3_ra;
                    let rot_mat_dt = rates[2] * r3_dot(twist) * r1_dec * r3_ra
                        + rates[1] * r3_twist * r1_dot(dec) * r3_ra
                        + rates[0] * r3_twist * r1_dec * r3_dot(ra);

                    let dcm = DCM {
                        rot_mat,
                        rot_mat_dt: Some(rot_mat_dt),
                        from: ECLIPJ2000,
                        to: ITRF20,
                    };
                    if is_left {
                        left_dcm = dcm;
                    }
                    if is_right {
                        right_dcm = dcm;
                        right_epoch = epoch;
                    }
                    dcm
                } else {
                    let angles = chebyshev_eval_no_deriv(
                        tau,
                        rec.x_coeffs,
                        rec.y_coeffs,
                        rec.z_coeffs,
                        radius_s,
                        epoch_et_s,
                        degree,
                    )
                    .map_err(|source| EopError::InvalidConfig {
                        details: format!(
                            "Chebyshev evaluation failed on record {rec_idx} at tau={tau}: {source}"
                        ),
                    })?;
                    DCM {
                        rot_mat: r3(angles[2]) * r1(angles[1]) * r3(angles[0]),
                        rot_mat_dt: None,
                        from: ECLIPJ2000,
                        to: ITRF20,
                    }
                };

                let ref_dcm = DCM {
                    rot_mat: celestial_to_terrestrial(epoch, eop) * r1_neg_eps0,
                    rot_mat_dt: None,
                    from: ECLIPJ2000,
                    to: ITRF20,
                };
                let rel_dcm = (fit_dcm * ref_dcm.transpose()).unwrap();
                let (_, err_rad) = Quaternion::from(rel_dcm).short().uvec_angle_rad();
                let err_deg = err_rad.to_degrees();

                errors_deg.push(err_deg);
                sum_sq += err_deg * err_deg;
                if err_deg > max_err_deg {
                    max_err_deg = err_deg;
                    max_err_epoch = epoch;
                }
            }

            Ok(RecordValidation {
                errors_deg,
                sum_sq,
                max_err_deg,
                max_err_epoch,
                left_dcm,
                right_dcm,
                right_epoch,
            })
        })
        .collect::<Result<Vec<_>, EopError>>()?;

    let total_samples = num_records * samples_per_record;
    let mut all_errors_deg = Vec::with_capacity(total_samples);
    let mut total_sum_sq = 0.0_f64;
    let mut max_error_deg = -1.0_f64;
    let mut max_error_epoch = Epoch::from_et_seconds(0.0);

    for rec in &per_record {
        all_errors_deg.extend_from_slice(&rec.errors_deg);
        total_sum_sq += rec.sum_sq;
        if rec.max_err_deg > max_error_deg {
            max_error_deg = rec.max_err_deg;
            max_error_epoch = rec.max_err_epoch;
        }
    }

    all_errors_deg.sort_unstable_by(f64::total_cmp);
    let pos = 0.95 * ((total_samples - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - (lo as f64);
    let p95_error_deg = all_errors_deg[lo] + frac * (all_errors_deg[hi] - all_errors_deg[lo]);
    let rms_error_deg = (total_sum_sq / (total_samples as f64)).sqrt();
    let max_surface_error_m = max_error_deg.to_radians() * EARTH_EQUATORIAL_RADIUS_M;

    let mut max_boundary_discontinuity_deg = 0.0_f64;
    let mut max_boundary_discontinuity_epoch = None;
    let mut max_boundary_rate_discontinuity_deg_s = 0.0_f64;

    for i in 0..num_records.saturating_sub(1) {
        let right_dcm = per_record[i].right_dcm;
        let left_dcm = per_record[i + 1].left_dcm;

        let rel_dcm = (right_dcm * left_dcm.transpose()).unwrap();
        let (_, disc_rad) = Quaternion::from(rel_dcm).short().uvec_angle_rad();
        let disc_deg = disc_rad.to_degrees();
        if max_boundary_discontinuity_epoch.is_none() || disc_deg > max_boundary_discontinuity_deg {
            max_boundary_discontinuity_deg = disc_deg;
            max_boundary_discontinuity_epoch = Some(per_record[i].right_epoch);
        }

        // Express angular velocities in the common inertial base frame (ECLIPJ2000) so boundary
        // rate comparisons are decoupled from tiny orientation differences.
        let right_omega_inert =
            right_dcm.rot_mat.transpose() * right_dcm.angular_velocity_deg_s().unwrap();
        let left_omega_inert =
            left_dcm.rot_mat.transpose() * left_dcm.angular_velocity_deg_s().unwrap();
        let rate_disc_deg_s = (right_omega_inert - left_omega_inert).norm();
        if rate_disc_deg_s > max_boundary_rate_discontinuity_deg_s {
            max_boundary_rate_discontinuity_deg_s = rate_disc_deg_s;
        }
    }

    info!(
        "Validation complete ({total_samples} samples): RMS {rms_error_deg:.3e} deg, P95 {p95_error_deg:.3e} deg, max {max_error_deg:.3e} deg ({max_surface_error_m:.3e} m at {max_error_epoch}), max boundary jump {max_boundary_discontinuity_deg:.3e} deg / {max_boundary_rate_discontinuity_deg_s:.3e} deg/s",
    );

    Ok(BpcValidationReport {
        reference_model: VALIDATION_REFERENCE_MODEL,
        num_records,
        samples_per_record,
        total_samples,
        rms_error_deg,
        p95_error_deg,
        max_error_deg,
        max_error_epoch,
        max_surface_error_m,
        max_boundary_discontinuity_deg,
        max_boundary_discontinuity_epoch,
        max_boundary_rate_discontinuity_deg_s,
    })
}
