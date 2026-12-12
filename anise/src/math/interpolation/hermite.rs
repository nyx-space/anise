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
use crate::math::Vector3;

use super::{InterpolationError, MAX_SAMPLES};

/// Evaluates the 3D Hermite interpolating polynomial for interleaved `[x, y, z, vx, vy, vz]`
/// state records in a single Neville pass, sharing abscissa differences across all three axes.
pub(crate) fn hermite_eval_state<const COMPUTE_DERIV: bool>(
    xs: &[f64],
    states: &[f64],
    x_eval: f64,
) -> Result<(Vector3, Vector3), InterpolationError> {
    let n = xs.len();
    if states.len() != 6 * n {
        return Err(InterpolationError::CorruptedData {
            what: "lengths of abscissas (xs) and state records differ",
        });
    } else if n == 0 {
        return Err(InterpolationError::CorruptedData {
            what: "list of abscissas (xs) is empty",
        });
    } else if n > MAX_SAMPLES {
        return Err(InterpolationError::CorruptedData {
            what: "list of abscissas (xs) contains more items than MAX_SAMPLES (32)",
        });
    }

    let mut work_f = [Vector3::zeros(); 2 * MAX_SAMPLES];
    let mut work_df = [Vector3::zeros(); 2 * MAX_SAMPLES];
    // Counter-intuitively, this allows the LLVM to bypass the bound checking during indexing in the loop.
    let work_f = &mut work_f[..2 * n];
    let work_df = &mut work_df[..2 * n];

    // Pass 1: Degree-1 Taylor (even) and secant (odd) interpolants for all three axes at once.
    for k in 0..(n - 1) {
        let c1 = xs[k + 1] - x_eval;
        let c2 = x_eval - xs[k];
        let denom = xs[k + 1] - xs[k];
        if denom.abs() < f64::EPSILON {
            return Err(InterpolationError::InterpMath {
                source: MathError::DivisionByZero {
                    action: "hermite data contains likely duplicate abcissa, remove duplicate states",
                },
            });
        }

        let s0 = &states[6 * k..6 * k + 6];
        let s1 = &states[6 * (k + 1)..6 * (k + 1) + 3];
        let y_k = Vector3::new(s0[0], s0[1], s0[2]);
        let dy_k = Vector3::new(s0[3], s0[4], s0[5]);
        let y_next = Vector3::new(s1[0], s1[1], s1[2]);

        if COMPUTE_DERIV {
            work_df[2 * k] = dy_k;
            work_df[2 * k + 1] = (y_next - y_k) / denom;
        }

        work_f[2 * k] = dy_k * c2 + y_k;
        work_f[2 * k + 1] = (c1 * y_k + c2 * y_next) / denom;
    }

    // Final even slot `2*(n - 1)`: Taylor line at the last sample.
    let s_last = &states[6 * (n - 1)..6 * n];
    let y_last = Vector3::new(s_last[0], s_last[1], s_last[2]);
    let dy_last = Vector3::new(s_last[3], s_last[4], s_last[5]);
    if COMPUTE_DERIV {
        work_df[2 * (n - 1)] = dy_last;
    }
    work_f[2 * (n - 1)] = y_last + dy_last * (x_eval - xs[n - 1]);

    // Pass 2: Degrees j = 2 ..= (2n - 1) via Neville's recurrence across X, Y, Z together.
    for j in 2..(2 * n) {
        for i in 0..(2 * n - j) {
            let x_left = xs[i / 2];
            let x_right = xs[(i + j) / 2];
            let c1 = x_right - x_eval;
            let c2 = x_eval - x_left;
            let denom = x_right - x_left;

            if denom.abs() < f64::EPSILON {
                return Err(InterpolationError::InterpMath {
                    source: MathError::DivisionByZero {
                        action: "hermite data contains duplicate states",
                    },
                });
            }

            if COMPUTE_DERIV {
                work_df[i] =
                    (c1 * work_df[i] + c2 * work_df[i + 1] + (work_f[i + 1] - work_f[i])) / denom;
            }

            work_f[i] = (c1 * work_f[i] + c2 * work_f[i + 1]) / denom;
        }
    }

    // work_df is Vector3::zero() if COMPUTE_DERIV is false
    Ok((work_f[0], work_df[0]))
}
