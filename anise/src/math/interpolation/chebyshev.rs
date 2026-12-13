/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use crate::errors::MathError;

use hifitime::Epoch;
use nalgebra::{Vector3, Vector4};

use super::InterpolationError;

/// Attempts to evaluate a Chebyshev polynomial given the coefficients, returning the value and its derivative
///
/// # Notes
/// 1. At this point, the splines are expected to be in Chebyshev format and no verification is done.
pub fn chebyshev_eval(
    normalized_time: f64,
    spline_coeffs_x: &[f64],
    spline_coeffs_y: &[f64],
    spline_coeffs_z: &[f64],
    spline_radius_s: f64,
    eval_epoch_et_s: f64,
    degree: usize,
) -> Result<(Vector3<f64>, Vector3<f64>), InterpolationError> {
    chebyshev_eval_inner::<true>(
        normalized_time,
        spline_coeffs_x,
        spline_coeffs_y,
        spline_coeffs_z,
        spline_radius_s,
        eval_epoch_et_s,
        degree,
    )
}

/// Attempts to evaluate a Chebyshev polynomial given the coefficients, returning the value
///
/// # Notes
/// 1. At this point, the splines are expected to be in Chebyshev format and no verification is done.
pub fn chebyshev_eval_no_deriv(
    normalized_time: f64,
    spline_coeffs_x: &[f64],
    spline_coeffs_y: &[f64],
    spline_coeffs_z: &[f64],
    spline_radius_s: f64,
    eval_epoch_et_s: f64,
    degree: usize,
) -> Result<Vector3<f64>, InterpolationError> {
    chebyshev_eval_inner::<false>(
        normalized_time,
        spline_coeffs_x,
        spline_coeffs_y,
        spline_coeffs_z,
        spline_radius_s,
        eval_epoch_et_s,
        degree,
    )
    .map(|(f, _df)| f)
}

#[inline(always)]
fn chebyshev_eval_inner<const COMPUTE_DERIV: bool>(
    normalized_time: f64,
    spline_coeffs_x: &[f64],
    spline_coeffs_y: &[f64],
    spline_coeffs_z: &[f64],
    spline_radius_s: f64,
    eval_epoch_et_s: f64,
    degree: usize,
) -> Result<(Vector3<f64>, Vector3<f64>), InterpolationError> {
    if spline_radius_s.abs() < f64::EPSILON {
        return Err(InterpolationError::InterpMath {
            source: MathError::DivisionByZero {
                action: "spline radius in Chebyshev eval is zero",
            },
        });
    }

    if spline_coeffs_x.len() <= degree
        || spline_coeffs_y.len() <= degree
        || spline_coeffs_z.len() <= degree
    {
        return Err(InterpolationError::MissingInterpolationData {
            epoch: Epoch::from_et_seconds(eval_epoch_et_s),
        });
    }

    let n = degree + 1;
    // Direct indexing will work because we checked the lengths just above
    let xs = &spline_coeffs_x[..n];
    let ys = &spline_coeffs_y[..n];
    let zs = &spline_coeffs_z[..n];

    // Workspace arrays, all in Vector4 to force SIMD where possible.
    let mut w = [Vector4::zeros(); 3];
    let mut dw = [Vector4::zeros(); 3];
    let two_t = 2.0 * normalized_time;

    for j in (1..n).rev() {
        w[2] = w[1];
        w[1] = w[0];

        let c = Vector4::new(xs[j], ys[j], zs[j], 0.0);

        w[0] = c + (two_t * w[1] - w[2]);

        if COMPUTE_DERIV {
            dw[2] = dw[1];
            dw[1] = dw[0];
            dw[0] = w[1] * 2.0 + dw[1] * two_t - dw[2];
        }
    }

    let c0 = Vector4::new(xs[0], ys[0], zs[0], 0.0);

    let val4 = c0 + (normalized_time * w[0] - w[1]);
    let val = Vector3::new(val4[0], val4[1], val4[2]);

    let deriv = if COMPUTE_DERIV {
        let deriv4 = (w[0] + normalized_time * dw[0] - dw[1]) / spline_radius_s;
        Vector3::new(deriv4[0], deriv4[1], deriv4[2])
    } else {
        Vector3::zeros()
    };
    Ok((val, deriv))
}
