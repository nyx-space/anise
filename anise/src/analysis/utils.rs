/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use super::{AnalysisError, Event};
use hifitime::{Duration, Epoch, Unit};

/// A Brent method's root finder to find where, within the provided start/stop epoch brackets, the evaluator function evaluates to zero.
/// The provided epoch precision is used for convergence.
/// This method finds at most one zero crossing, so ensure that only one such event happens in the provided bracket.
/// This method will error immediately if the evaluator evaluates to the same sign on both sides of the bracket.
pub fn brent_solver<F>(
    evaluator: F,
    epoch_precision: Duration,
    start_epoch: Epoch,
    end_epoch: Epoch,
) -> Result<Epoch, AnalysisError>
where
    F: Fn(Epoch) -> Result<f64, AnalysisError>,
{
    let max_iter = 50;

    // Convergence criteria is strictly on the epoch bracketing.
    let has_converged = |xa: f64, xb: f64| (xa - xb).abs() <= epoch_precision.to_seconds();

    let xa_e = start_epoch;
    let xb_e = end_epoch;

    // Search in seconds (convert to epoch just in time)
    let mut xa = 0.0;
    let mut xb = (xb_e - xa_e).to_seconds();

    // Evaluate the event at both bounds
    let mut ya = evaluator(xa_e)?;
    if ya.abs() <= f64::EPSILON {
        return Ok(xa_e);
    }
    let mut yb = evaluator(xb_e)?;
    if yb.abs() <= f64::EPSILON {
        return Ok(xb_e);
    }

    // If the root is not bracketed, there is no point in iterating, return an error.
    if ya * yb >= 0.0 {
        // The event isn't in the bracket
        return Err(AnalysisError::ZeroCrossingNotFound {
            start: start_epoch,
            end: end_epoch,
        });
    }

    let (mut xc, mut yc, mut xd) = (xa, ya, xa);
    let mut flag = true;

    for _ in 0..max_iter {
        if has_converged(xa, xb) {
            return Ok(xa_e + xb * Unit::Second);
        }

        let mut s = if (ya - yc).abs() > f64::EPSILON && (yb - yc).abs() > f64::EPSILON {
            xa * yb * yc / ((ya - yb) * (ya - yc))
                + xb * ya * yc / ((yb - ya) * (yb - yc))
                + xc * ya * yb / ((yc - ya) * (yc - yb))
        } else {
            xb - yb * (xb - xa) / (yb - ya)
        };

        let cond1 = (s - xb) * (s - (3.0 * xa + xb) / 4.0) > 0.0;
        let cond2 = flag && (s - xb).abs() >= (xb - xc).abs() / 2.0;
        let cond3 = !flag && (s - xb).abs() >= (xc - xd).abs() / 2.0;
        let cond4 = flag && has_converged(xb, xc);
        let cond5 = !flag && has_converged(xc, xd);
        if cond1 || cond2 || cond3 || cond4 || cond5 {
            s = (xa + xb) / 2.0;
            flag = true;
        } else {
            flag = false;
        }

        if !s.is_finite() {
            return Err(AnalysisError::GenericAnalysisError {
                err: format!("s is not finite: {s}"),
            });
        }
        let ys = evaluator(xa_e + s * Unit::Second)?;
        if ys.abs() <= f64::EPSILON {
            return Ok(xa_e + s * Unit::Second);
        }

        xd = xc;
        xc = xb;
        yc = yb;

        if ya * ys < 0.0 {
            // Root is bracketed between xa and s
            xb = s;
            yb = ys;
        } else {
            // Root is bracketed between s and xb
            xa = s;
            ya = ys;
        }

        // The `arrange` part from your code is to ensure that `b` is always the best guess.
        // This is a common practice in Brent solvers.
        if ya.abs() < yb.abs() {
            // Swap a and b
            std::mem::swap(&mut xa, &mut xb);
            std::mem::swap(&mut ya, &mut yb);
        }
    }
    Err(AnalysisError::ZeroCrossingNotFound {
        start: start_epoch,
        end: end_epoch,
    })
}

/// Scans across an evaluator function using an adaptive step-size approach imspired from the error control steps of Runge Kutta integrator methods.
/// Returns the brackets where there is a sign change in the evaluator.
pub fn adaptive_step_scanner<F>(
    evaluator: F,
    event: &Event,
    start_epoch: Epoch,
    end_epoch: Epoch,
) -> Result<Vec<(Epoch, Epoch)>, AnalysisError>
where
    F: Fn(Epoch) -> Result<f64, AnalysisError>,
{
    let min_step = event.epoch_precision;
    // Max step is for example ~16 minutes for an epoch precision of 0.1 seconds
    let max_step = min_step * 10_000;
    let mut brackets = Vec::new();

    let mut y_prev = evaluator(start_epoch)?;
    let mut t = start_epoch;
    // Always start with the max step, and the adaptive step will reject and take a smaller step if needed.
    let mut step = max_step;

    while t < end_epoch {
        let remaining = end_epoch - t;
        // Ensure that we don't evaluate outside of the desired bound
        step = step.min(remaining);
        let y_next = match evaluator(t + step) {
            Ok(val) => val,
            Err(_) => {
                // Stop searching but don't throw away our work.
                break;
            }
        };

        // Ensure that we're scanning linearly.
        let delta = (y_next - y_prev).abs();

        // For angles, we smooth the evaluation with an atan2 function of the difference
        // between the desired and the event's evaluation angle.
        // This means we'll see two sign crossings: one for the event, and one for the
        // discontinuity. For the latter, the absolute difference (delta) will be nearly
        // 360.0 degrees. Let's be conservative: if we see a delta of half of that, consider
        // this normal, and accept the step, but don't consider it a valid event bracket.

        // Step for the next scan; left alone unless the adaptive branch updates it.
        let mut next_step = step;

        if event.scalar.is_periodic() {
            // Atan2 is a triangular signal so a bracket exists only if y_prev is negative and y_next is positive.
            // Anything else is a fluke, and we can quickly speed through the whole trajectory.
            if y_prev.signum() != y_next.signum() && delta < 180.0 {
                brackets.push((t, t + step));
            }
        } else {
            let mut delta_ratio = delta / step.to_seconds();
            if delta_ratio == 0.0 {
                // If the event eval returned the same value at the current step (i.e. y_next == y_prev)
                // do not modify modify the step it takes.
                delta_ratio = 1.0;
            }
            // Update the step to try to achieve linearity.
            let candidate_step_seconds = step.to_seconds() / delta_ratio;
            if !candidate_step_seconds.is_finite() {
                return Err(AnalysisError::GenericAnalysisError {
                    err: format!("next step is not finite: {candidate_step_seconds}"),
                });
            }
            let candidate_step = candidate_step_seconds * Unit::Second;
            if delta_ratio > 1.1 && step > min_step {
                // More than 10% faster than linear scan, reject advancement, use updated step.
                step = candidate_step.clamp(min_step, max_step);
                continue;
            }

            // Previous step accepted, check if there was a zero crossing.
            if y_prev * y_next < 0.0 {
                brackets.push((t, t + step));
            }
            next_step = candidate_step.clamp(min_step, max_step);
        }
        y_prev = y_next;
        // Advance by the step that was just evaluated: the updated step is for the next
        // scan only, so advancing by it here would move `t` past the epoch where `y_next`
        // was computed and any crossing in between would never be bracketed.
        t += step;
        step = next_step;
    }

    Ok(brackets)
}

#[cfg(test)]
mod ut_analysis_utils {
    use super::{adaptive_step_scanner, brent_solver};
    use crate::analysis::event::{Condition, Event};
    use crate::analysis::expr::ScalarExpr;
    use crate::analysis::prelude::OrbitalElement;
    use crate::constants::frames::EARTH_J2000;
    use crate::prelude::{Almanac, Orbit};
    use hifitime::{Epoch, Unit};

    #[test]
    fn modulo_event_wrap_is_not_a_crossing() {
        // Event::eval maps modulo and local time scalars onto the unit circle, so the
        // evaluation jumps by 360 degrees half a period away from the desired value.
        // That jump must not be reported as a zero crossing.
        let almanac = Almanac::default();
        let frame = EARTH_J2000.with_mu_km3_s2(398_600.435_436);
        let epoch = Epoch::from_gregorian_utc_at_midnight(2025, 1, 1);
        let orbit = Orbit::keplerian(7000.0, 0.01, 30.0, 0.0, 0.0, 0.0, epoch, frame);
        let period = orbit.period().unwrap();

        // Mean anomaly modulo 180 deg equals 30 deg at M = 30 and 210 deg.
        let event = Event {
            scalar: ScalarExpr::Modulo {
                v: Box::new(ScalarExpr::Element(OrbitalElement::MeanAnomaly)),
                m: Box::new(ScalarExpr::Constant(180.0)),
            },
            condition: Condition::Equals(30.0),
            epoch_precision: Unit::Millisecond * 100,
            ab_corr: None,
        };

        let f_eval = |epoch: Epoch| event.eval(orbit.at_epoch(epoch).unwrap(), &almanac);

        let brackets =
            adaptive_step_scanner(f_eval, &event, epoch + Unit::Second, epoch + period).unwrap();

        let roots = brackets
            .iter()
            .filter_map(|(start, end)| {
                brent_solver(f_eval, event.epoch_precision, *start, *end).ok()
            })
            .collect::<Vec<Epoch>>();

        for root in &roots {
            let value = f_eval(*root).unwrap();
            assert!(value.abs() < 1e-2, "spurious event at {root}: {value}");
        }
        assert_eq!(roots.len(), 2, "{roots:?}");
    }

    #[test]
    fn outbound_radius_crossing_is_bracketed() {
        // The radius of this orbit sweeps from 6,400 km at periapsis up to 9,600 km at
        // apoapsis, so it ascends through 9,280 km exactly once over the first half of the
        // orbit. Scanning from periapsis means the scanner shrinks its step through the
        // steep part of the curve and then grows it again as the curve flattens out, and
        // that crossing sits in the flat part, where the step grows the most. Advancing by
        // the updated step instead of the evaluated one overshoots there, so the bracket
        // ends up past the crossing and Brent rejects it.
        let almanac = Almanac::default();
        let frame = EARTH_J2000.with_mu_km3_s2(398_600.435_436);
        let epoch = Epoch::from_gregorian_utc_at_midnight(2025, 1, 1);
        let orbit = Orbit::keplerian(8000.0, 0.2, 30.0, 0.0, 0.0, 0.0, epoch, frame);
        let half_period = 0.5 * orbit.period().unwrap();

        let event = Event {
            scalar: ScalarExpr::Element(OrbitalElement::Rmag),
            condition: Condition::Equals(9280.0),
            epoch_precision: Unit::Millisecond * 100,
            ab_corr: None,
        };

        let f_eval = |epoch: Epoch| event.eval(orbit.at_epoch(epoch).unwrap(), &almanac);

        let brackets = adaptive_step_scanner(f_eval, &event, epoch, epoch + half_period).unwrap();

        let roots = brackets
            .iter()
            .filter_map(|(start, end)| {
                brent_solver(f_eval, event.epoch_precision, *start, *end).ok()
            })
            .collect::<Vec<Epoch>>();

        assert_eq!(roots.len(), 1, "{brackets:?} -> {roots:?}");
        let radius_km = orbit.at_epoch(roots[0]).unwrap().rmag_km();
        assert!((radius_km - 9280.0).abs() < 1.0, "{radius_km} km");
    }
}
