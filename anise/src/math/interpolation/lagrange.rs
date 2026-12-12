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

/// Evaluates the Lagrange interpolating polynomials for interleaved `[x, y, z, vx, vy, vz]`
/// state records in a single Neville pass, sharing abscissa differences across all components.
/// When `COMPUTE_DERIV` is true, the velocity components (`vx, vy, vz`) are interpolated alongside
/// position (`x, y, z`) using the same abscissas (matching NAIF SPK Types 8 and 9).
pub(crate) fn lagrange_eval_state<const COMPUTE_DERIV: bool>(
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

    let mut work_pos = [Vector3::zeros(); MAX_SAMPLES];
    let mut work_vel = [Vector3::zeros(); MAX_SAMPLES];
    // Counter-intuitively, this allows the LLVM to bypass the bound checking during indexing in the loop.
    let work_pos = &mut work_pos[..n];
    let work_vel = &mut work_vel[..n];

    for k in 0..n {
        let s = &states[6 * k..6 * k + 6];
        work_pos[k] = Vector3::new(s[0], s[1], s[2]);
        if COMPUTE_DERIV {
            work_vel[k] = Vector3::new(s[3], s[4], s[5]);
        }
    }

    for j in 1..n {
        for i in 0..(n - j) {
            let xi = xs[i];
            let xij = xs[i + j];

            let denom = xi - xij;
            if denom.abs() < f64::EPSILON {
                return Err(InterpolationError::InterpMath {
                    source: MathError::DivisionByZero {
                        action: "lagrange data contains duplicate states",
                    },
                });
            }

            let c1 = x_eval - xij;
            let c2 = xi - x_eval;

            work_pos[i] = (c1 * work_pos[i] + c2 * work_pos[i + 1]) / denom;

            if COMPUTE_DERIV {
                work_vel[i] = (c1 * work_vel[i] + c2 * work_vel[i + 1]) / denom;
            }
        }
    }

    Ok((work_pos[0], work_vel[0]))
}
