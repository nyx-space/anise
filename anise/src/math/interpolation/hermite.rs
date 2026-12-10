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

use super::{InterpolationError, MAX_SAMPLES};

/// From the abscissas (xs), the ordinates (ys), and the first derivatives (ydots), build the Hermite interpolation of the function and evaluate it at the requested abscissa (x).
///
/// # Runtime verifications
/// 1. Ensure that all provided arrays are of the same size.
/// 2. Ensure that there are no more than 32 items to interpolate.
/// 3. Ensure no division by zero errors (zero is set to f64::EPSILON, which is about 2e-16).
pub fn hermite_eval(
    xs: &[f64],
    ys: &[f64],
    ydots: &[f64],
    x_eval: f64,
) -> Result<(f64, f64), InterpolationError> {
    hermite_eval_inner::<true>(xs, ys, ydots, x_eval)
}

/// From the abscissas (xs), the ordinates (ys), and the first derivatives (ydots), build the Hermite interpolation of the function and evaluate it at the requested abscissa (x).
///
/// # Runtime verifications
/// 1. Ensure that all provided arrays are of the same size.
/// 2. Ensure that there are no more than 32 items to interpolate.
/// 3. Ensure no division by zero errors (zero is set to f64::EPSILON, which is about 2e-16).
pub fn hermite_eval_no_deriv(
    xs: &[f64],
    ys: &[f64],
    ydots: &[f64],
    x_eval: f64,
) -> Result<f64, InterpolationError> {
    hermite_eval_inner::<false>(xs, ys, ydots, x_eval).map(|(f, _df)| f)
}

/// Evaluates the degree-(2n - 1) Hermite interpolating polynomial at `x_eval`
/// using Neville's algorithm over the virtual doubled abscissa list:
///   z = [xs[0], xs[0], xs[1], xs[1], ..., xs[n-1], xs[n-1]]
/// so virtual index `k` maps to physical abscissa `xs[k / 2]`.
/// Request to always inline this function so the const param removes the whole work_df array creation
#[inline(always)]
fn hermite_eval_inner<const COMPUTE_DERIV: bool>(
    xs: &[f64],
    ys: &[f64],
    ydots: &[f64],
    x_eval: f64,
) -> Result<(f64, f64), InterpolationError> {
    if xs.len() != ys.len() || xs.len() != ydots.len() {
        return Err(InterpolationError::CorruptedData {
            what: "lengths of abscissas (xs), ordinates (ys), and first derivatives (ydots) differ",
        });
    } else if xs.is_empty() {
        return Err(InterpolationError::CorruptedData {
            what: "list of abscissas (xs) is empty",
        });
    } else if xs.len() > MAX_SAMPLES {
        return Err(InterpolationError::CorruptedData {
            what: "list of abscissas (xs) contains more items than MAX_SAMPLES (32)",
        });
    }

    let n = xs.len();

    // Rolling 1D workspace holding the current column of Neville's triangle.
    // After degree `j` finishes, `work_f[i]` holds P_{i .. i+j}(x_eval) for
    // i in 0..(2*n - j), and `work_df[i]` holds its x-derivative P'_{i .. i+j}(x_eval).
    // When COMPUTE_DERIV == false, LLVM dead-store-eliminates `work_df`.
    let mut work_f = [0.0; 2 * MAX_SAMPLES];
    let mut work_df = [0.0; 2 * MAX_SAMPLES];

    // -------------------------------------------------------------------------
    // Pass 1: Degree-1 interpolants (2n - 1 entries, spanning pairs (z[m], z[m+1]))
    // -------------------------------------------------------------------------
    // Each input node `k` produces two adjacent degree-1 polynomials:
    //   - Even slot `2*k`     spans (xs[k], xs[k])   -> duplicate abscissa, so use
    //                         the 1st-order Taylor line: y_k + y'_k * (x - x_k).
    //   - Odd slot  `2*k + 1` spans (xs[k], xs[k+1]) -> distinct abscissas, so use
    //                         the secant line between (xs[k], ys[k]) and (xs[k+1], ys[k+1]).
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

        if COMPUTE_DERIV {
            // Derivative of Taylor line is the input slope; derivative of secant is rise/run.
            work_df[2 * k] = ydots[k];
            work_df[2 * k + 1] = (ys[k + 1] - ys[k]) / denom;
        }

        work_f[2 * k] = ydots[k] * c2 + ys[k];
        work_f[2 * k + 1] = (c1 * ys[k] + c2 * ys[k + 1]) / denom;
    }

    // Final even slot `2*(n - 1)` spans (xs[n-1], xs[n-1]): Taylor line at the last sample.
    // (There is no xs[n], so no trailing odd secant slot exists. For n == 1 this is the whole result.)
    if COMPUTE_DERIV {
        work_df[2 * (n - 1)] = ydots[n - 1];
    }
    work_f[2 * (n - 1)] = ys[n - 1] + ydots[n - 1] * (x_eval - xs[n - 1]);

    // -------------------------------------------------------------------------
    // Pass 2: Degrees j = 2 ..= (2n - 1) via standard Neville recurrence
    // -------------------------------------------------------------------------
    // Because every abscissa has multiplicity 2, any span of j + 1 >= 3 virtual
    // nodes has distinct outer endpoints z[i] = xs[i / 2] and z[i + j] = xs[(i + j) / 2].
    // No further Taylor special cases are needed.
    for j in 2..(2 * n) {
        // Each degree shrinks the active triangle column by 1 entry.
        // Iterating left-to-right overwrites slot `i` using slots `i` and `i + 1`
        // from degree `j - 1`; slot `i` is never read again in this pass.
        for i in 0..(2 * n - j) {
            let x_left = xs[i / 2];
            let x_right = xs[(i + j) / 2];
            let c1 = x_right - x_eval;
            let c2 = x_eval - x_left;
            let denom = x_right - x_left;

            // Still required here because `xs` is not guaranteed sorted; a non-adjacent
            // duplicate (e.g. xs[0] == xs[2]) passes Pass 1 and is only paired once j >= 2.
            if denom.abs() < f64::EPSILON {
                return Err(InterpolationError::InterpMath {
                    source: MathError::DivisionByZero {
                        action: "hermite data contains duplicate states",
                    },
                });
            }

            if COMPUTE_DERIV {
                // Product rule applied to: P = (c1 * P_left + c2 * P_right) / denom
                // where dc1/dx = -1 and dc2/dx = +1:
                //   dP/dx = (c1 * dP_left + c2 * dP_right + (P_right - P_left)) / denom
                // Must run BEFORE `work_f[i]` is overwritten below.
                work_df[i] =
                    (c1 * work_df[i] + c2 * work_df[i + 1] + (work_f[i + 1] - work_f[i])) / denom;
            }

            // Neville blend of overlapping degree-(j - 1) interpolants:
            //   work_f[i]     = P_{i   .. i+j-1}(x_eval)  (missing z[i+j])
            //   work_f[i + 1] = P_{i+1 .. i+j  }(x_eval)  (missing z[i])
            // produces P_{i .. i+j}(x_eval).
            work_f[i] = (c1 * work_f[i] + c2 * work_f[i + 1]) / denom;
        }
    }

    // Slot 0 now spans all 2n virtual nodes: P_{0 .. 2n-1}(x_eval) and its derivative.
    Ok((work_f[0], if COMPUTE_DERIV { work_df[0] } else { 0.0 }))
}

#[test]
fn hermite_spice_docs_example() {
    let ts = [-1.0, 0.0, 3.0, 5.0];
    let yvals = [6.0, 5.0, 2210.0, 78180.0];
    let ydotvals = [3.0, 0.0, 5115.0, 109395.0];

    // Check that we can interpolate the values exactly.
    for (i, t) in ts.iter().enumerate() {
        let (eval, deriv) = hermite_eval(&ts, &yvals, &ydotvals, *t).unwrap();
        let eval_no_deriv = hermite_eval_no_deriv(&ts, &yvals, &ydotvals, *t).unwrap();
        let eval_err = (eval - yvals[i]).abs();
        assert!(eval_err < f64::EPSILON, "f(x) error is {eval_err:e}");
        assert!((eval - eval_no_deriv).abs() < f64::EPSILON);

        let deriv_err = (deriv - ydotvals[i]).abs();
        assert!(deriv_err < f64::EPSILON, "f'(x) error is {deriv_err:e}");
    }

    // Check the interpolation from the SPICE documentation
    let (x, vx) = hermite_eval(&ts, &yvals, &ydotvals, 2.0).unwrap();
    let x_no_deriv = hermite_eval_no_deriv(&ts, &yvals, &ydotvals, 2.0).unwrap();

    assert!((x - 141.0).abs() < f64::EPSILON, "X error");
    assert!((vx - 456.0).abs() < f64::EPSILON, "VX error");
    assert!((x_no_deriv - x).abs() < f64::EPSILON);
}
