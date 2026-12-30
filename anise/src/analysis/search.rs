/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use crate::{
    almanac::Almanac,
    analysis::{
        AnalysisResult,
        event::{EventEdge, VisibilityArc},
        event_ops::find_arc_intersections,
        utils::{adaptive_step_scanner, brent_solver},
    },
    astro::AzElRange,
    errors::AlmanacError,
    frames::Frame,
};
use hifitime::{Duration, Epoch, TimeSeries};
use rayon::prelude::*;

use super::{AnalysisError, StateSpecTrait};
use crate::analysis::event::{Condition, Event, EventArc, EventDetails};

impl Almanac {
    /// Report all of the states when the provided event happens.
    /// This method may only be used for equality events, minimum, and maximum events. For spanned events (e.g. Less Than/Greater Than), use report_event_arcs.
    ///
    /// # Method
    /// The report event function starts by lineraly scanning the whole state spec from the start to the end epoch.
    /// This uses an adaptive step scan modeled on the Runge Kutta adaptive step integrator, but the objective is to ensure that the scalar expression
    /// of the event is evaluated at steps where it is linearly changing (to within 10% of linearity). This allows finding coarse brackets where
    /// the expression changes signs exactly once.
    /// Then, each bracket it sent in parallel to a Brent's method root finder to find the exact time of the event.
    ///
    /// # Limitation
    /// While this approach is both very robust and very fast, if you think the finder may be missing some events, you should _reduce_ the epoch precision
    /// of the event as a multiplicative factor of that precision is used to scan the trajectory linearly. Alternatively, you may export the scalars at
    /// a fixed interval using the report_scalars or report_scalars_flat function and manually analyze the results of the scalar expression.
    ///
    pub fn report_events<S: StateSpecTrait>(
        &self,
        state_spec: &S,
        event: &Event,
        start_epoch: Epoch,
        end_epoch: Epoch,
    ) -> Result<Vec<EventDetails>, AnalysisError> {
        if matches!(
            event.condition,
            Condition::Between(..) | Condition::LessThan(..) | Condition::GreaterThan(..)
        ) {
            return Err(AnalysisError::InvalidEventEval {
                err: format!(
                    "cannot report an individual event on an event like {:?}, use report_event_arcs",
                    event.condition
                ),
            });
        }

        match event.condition {
            Condition::Equals(_val) => {
                let f_eval = |epoch: Epoch| -> Result<f64, AnalysisError> {
                    event.eval_spec(state_spec, epoch, self)
                };

                // Find the zero crossings of the event itself
                let zero_crossings = adaptive_step_scanner(f_eval, event, start_epoch, end_epoch)?;
                // Find the exact events
                let mut events = zero_crossings
                    .par_iter()
                    .map(|(start_epoch, end_epoch)| -> AnalysisResult<Epoch> {
                        brent_solver(f_eval, event.epoch_precision, *start_epoch, *end_epoch)
                    })
                    .filter_map(|brent_rslt| brent_rslt.ok())
                    .map(|epoch: Epoch| -> AnalysisResult<EventDetails> {
                        let state = state_spec.evaluate(epoch, self)?;
                        let this_eval = event.eval_spec(state_spec, epoch, self)?;
                        let prev_val = event
                            .eval_spec(state_spec, epoch - event.epoch_precision, self)
                            .ok();
                        let next_val = event
                            .eval_spec(state_spec, epoch + event.epoch_precision, self)
                            .ok();

                        Ok(EventDetails::new(
                            state, this_eval, event, prev_val, next_val,
                        ))
                    })
                    .filter_map(|details_rslt| match details_rslt {
                        Ok(deets) => Some(deets),
                        Err(e) => {
                            eprintln!("{e} when building event details -- please file a bug");
                            None
                        }
                    })
                    .collect::<Vec<EventDetails>>();

                // Sort them using a _stable_ sort, which is faster than the unstable sort when trying are partially sorted (it's the case here).
                events.sort_by(|event_detail1, event_detail2| {
                    event_detail1.orbit.epoch.cmp(&event_detail2.orbit.epoch)
                });

                Ok(events)
            }
            Condition::Minimum() | Condition::Maximum() => {
                // Rebuild the event as an Equals, and therefore rebuild the closure.
                let boundary = Event {
                    scalar: event.scalar.clone(),
                    condition: Condition::Equals(0.0),
                    epoch_precision: event.epoch_precision,
                    ab_corr: event.ab_corr,
                };
                let f_eval = |epoch: Epoch| -> Result<f64, AnalysisError> {
                    boundary.eval_spec(state_spec, epoch, self)
                };
                let h_tiny = event.epoch_precision * 10.0;
                let f_deriv = |epoch: Epoch| -> Result<f64, AnalysisError> {
                    // Use central difference, handling boundary errors
                    let (y_next, y_prev) = match (f_eval(epoch + h_tiny), f_eval(epoch - h_tiny)) {
                        (Ok(next), Ok(prev)) => (next, prev),
                        // If one fails (e.g., at boundary), use forward/backward diff
                        (Ok(next), Err(_)) => (next, f_eval(epoch)?),
                        (Err(_), Ok(prev)) => (f_eval(epoch)?, prev),
                        (Err(_), Err(_)) => (0.0, 0.0), // Can't evaluate, assume no change
                    };
                    let h_sec = h_tiny.to_seconds() * 2.0;
                    if h_sec.abs() < 1e-12 {
                        return Ok(0.0); // Avoid div by zero
                    }
                    Ok((y_next - y_prev) / h_sec)
                };

                // Find the extremas, i.e. when the derivative is a zero crossing.
                let extremas = adaptive_step_scanner(f_deriv, &boundary, start_epoch, end_epoch)?;

                // Find the exact events by running the Brent solver on the derivative.
                let mut events = extremas
                    .par_iter()
                    .map(|(start_epoch, end_epoch)| -> AnalysisResult<Epoch> {
                        brent_solver(f_deriv, boundary.epoch_precision, *start_epoch, *end_epoch)
                    })
                    .filter_map(|brent_rslt| brent_rslt.ok())
                    .map(|epoch: Epoch| -> AnalysisResult<EventDetails> {
                        // Find the actual event extrema at this time by evaluating the event
                        // (not its derivative like we have been).
                        let state = state_spec.evaluate(epoch, self)?;
                        let this_eval = boundary.eval_spec(state_spec, epoch, self)?;
                        let prev_val = boundary
                            .eval_spec(state_spec, epoch - event.epoch_precision, self)
                            .ok();
                        let next_val = boundary
                            .eval_spec(state_spec, epoch + event.epoch_precision, self)
                            .ok();

                        Ok(EventDetails::new(
                            state, this_eval, &boundary, prev_val, next_val,
                        ))
                    })
                    .filter_map(|details_rslt| match details_rslt {
                        Ok(deets) => Some(deets),
                        Err(e) => {
                            eprintln!("{e} when building event details -- please file a bug");
                            None
                        }
                    })
                    .filter(|details| match event.condition {
                        // An extremum at the boundary of the search interval might be classified as
                        // Rising/Falling instead of LocalMin/LocalMax by `EventDetails::new` because
                        // one of the neighbors is missing. We include them here to catch those cases.
                        Condition::Minimum() => {
                            matches!(details.edge, EventEdge::LocalMin | EventEdge::Rising)
                        }
                        Condition::Maximum() => {
                            matches!(details.edge, EventEdge::LocalMax | EventEdge::Falling)
                        }
                        _ => unreachable!(),
                    })
                    .collect::<Vec<EventDetails>>();

                // Sort them using a _stable_ sort, which is faster than the unstable sort when trying are partially sorted (it's the case here).
                events.sort_by(|event_detail1, event_detail2| {
                    event_detail1.orbit.epoch.cmp(&event_detail2.orbit.epoch)
                });

                Ok(events)
            }
            Condition::Between(..) | Condition::LessThan(..) | Condition::GreaterThan(..) => {
                unreachable!()
            }
        }
    }

    /// Report the rising and falling edges/states where the event arc happens.
    ///
    /// For example, for a scalar expression less than X, this will report all of the times when the expression falls below X and rises above X.
    /// This method uses the report_events function under the hood.
    ///
    pub fn report_event_arcs<S: StateSpecTrait>(
        &self,
        state_spec: &S,
        event: &Event,
        start_epoch: Epoch,
        end_epoch: Epoch,
    ) -> Result<Vec<EventArc>, AnalysisError> {
        if matches!(
            event.condition,
            Condition::Equals(..) | Condition::Minimum() | Condition::Maximum()
        ) {
            return Err(AnalysisError::InvalidEventEval {
                err: format!(
                    "cannot report event arcs on an individual event like {:?}, use report_events",
                    event.condition
                ),
            });
        }

        match event.condition {
            Condition::Between(min_val, max_val) => {
                let lt_event = Event {
                    scalar: event.scalar.clone(),
                    condition: Condition::LessThan(max_val),
                    epoch_precision: event.epoch_precision,
                    ab_corr: event.ab_corr,
                };

                let gt_event = Event {
                    scalar: event.scalar.clone(),
                    condition: Condition::GreaterThan(min_val),
                    epoch_precision: event.epoch_precision,
                    ab_corr: event.ab_corr,
                };

                let min_boundary_event = Event {
                    scalar: event.scalar.clone(),
                    condition: Condition::Equals(min_val),
                    epoch_precision: event.epoch_precision,
                    ab_corr: event.ab_corr,
                };

                let max_boundary_event = Event {
                    scalar: event.scalar.clone(),
                    condition: Condition::Equals(max_val),
                    epoch_precision: event.epoch_precision,
                    ab_corr: event.ab_corr,
                };

                // We could probably run these in parallel but the overhead to spin up a thread
                // is likely greater than just running both calls sequentially.
                let lt_events =
                    self.report_event_arcs(state_spec, &lt_event, start_epoch, end_epoch)?;

                let gt_events =
                    self.report_event_arcs(state_spec, &gt_event, start_epoch, end_epoch)?;

                // Compute the start and stop times when both conditions are true, i.e. the event is greater
                // than the min value and less than the max value
                let intersection = find_arc_intersections(vec![lt_events, gt_events]);
                let mut arcs = Vec::with_capacity(intersection.len());
                // Rebuild the EventDetails and EventArcs for each.
                for (intersect_start, intersect_end) in intersection {
                    let start_orbit = state_spec.evaluate(intersect_start, self)?;
                    let end_orbit = state_spec.evaluate(intersect_end, self)?;

                    let start_eval =
                        min_boundary_event.eval_spec(state_spec, intersect_start, self)?;
                    let end_eval = max_boundary_event.eval_spec(state_spec, intersect_end, self)?;

                    // We don't need the prev/next evaluations because we know that the event is rising and falling
                    // via the intersection call.
                    arcs.push(EventArc {
                        rise: EventDetails {
                            orbit: start_orbit,
                            edge: EventEdge::Rising,
                            value: start_eval,
                            prev_value: None,
                            next_value: None,
                            pm_duration: event.epoch_precision,
                            repr: min_boundary_event.format_eval(start_orbit.epoch, start_eval),
                        },
                        fall: EventDetails {
                            orbit: end_orbit,
                            edge: EventEdge::Falling,
                            value: end_eval,
                            prev_value: None,
                            next_value: None,
                            pm_duration: event.epoch_precision,
                            repr: max_boundary_event.format_eval(end_orbit.epoch, end_eval),
                        },
                    })
                }

                Ok(arcs)
            }
            Condition::LessThan(val) | Condition::GreaterThan(val) => {
                let boundary_event = Event {
                    scalar: event.scalar.clone(),
                    condition: Condition::Equals(val),
                    epoch_precision: event.epoch_precision,
                    ab_corr: event.ab_corr,
                };

                let crossings =
                    self.report_events(state_spec, &boundary_event, start_epoch, end_epoch)?;

                if crossings.is_empty() {
                    // We never cross the boundary, so check if we're in the boundary at the start or not.
                    let start_orbit = state_spec.evaluate(start_epoch, self)?;
                    // Here we must use the event itself, NOT the boundary event, to check if we are inside.
                    let start_eval = event.eval_spec(state_spec, start_epoch, self)?;
                    let end_orbit = state_spec.evaluate(end_epoch, self)?;
                    let end_eval = event.eval_spec(state_spec, end_epoch, self)?;

                    if start_eval >= 0.0 {
                        // The condition is met for the entire duration.
                        let rise =
                            EventDetails::new(start_orbit, start_eval, event, None, Some(end_eval));
                        let fall =
                            EventDetails::new(end_orbit, end_eval, event, Some(start_eval), None);
                        return Ok(vec![EventArc { rise, fall }]);
                    } else {
                        // The condition is never met.
                        return Ok(Vec::new());
                    }
                }

                // We have at least one crossing at this point.
                let start_eval = boundary_event.eval_spec(state_spec, start_epoch, self)?;

                // So we can employ the same logic, we're using signum checks directly.
                let desired_sign = if matches!(event.condition, Condition::LessThan(..)) {
                    -1.0
                } else {
                    1.0
                };

                let mut is_inside_arc = start_eval.signum() == desired_sign;

                let mut arcs = Vec::new();

                let mut rise: Option<EventDetails> = None;

                // If we start *inside* the arc, create a "rise" event for the start.
                if is_inside_arc {
                    let start_orbit = state_spec.evaluate(start_epoch, self)?;
                    let next_eval = boundary_event
                        .eval_spec(state_spec, start_epoch + event.epoch_precision, self)
                        .ok();
                    let start_details = EventDetails::new(
                        start_orbit,
                        start_eval,
                        &boundary_event,
                        None,
                        next_eval,
                    );
                    rise = Some(start_details);
                }

                // Loop over *all* crossings. Each crossing is a state flip.
                for crossing in crossings {
                    if is_inside_arc {
                        // We were IN an arc, this crossing is the FALL.
                        // Close the arc.
                        arcs.push(EventArc {
                            rise: rise.take().expect("rise must be set when closing an arc"),
                            fall: crossing,
                        });
                        is_inside_arc = false;
                    } else {
                        // We were OUT of an arc, this crossing is the RISE.
                        // Start a new arc.
                        rise = Some(crossing);
                        is_inside_arc = true;
                    }
                }
                // After the loop, if we are *still* in an arc, it must continue until `end_epoch`.
                if is_inside_arc && let Some(rise) = rise.take() {
                    let end_orbit = state_spec.evaluate(end_epoch, self)?;
                    let end_eval = boundary_event.eval_spec(state_spec, end_epoch, self)?;
                    let prev_eval = boundary_event
                        .eval_spec(state_spec, end_epoch - event.epoch_precision, self)
                        .ok();

                    let fall_details =
                        EventDetails::new(end_orbit, end_eval, &boundary_event, prev_eval, None);

                    arcs.push(EventArc {
                        rise,
                        fall: fall_details,
                    });
                }
                Ok(arcs)
            }
            Condition::Equals(..) | Condition::Minimum() | Condition::Maximum() => unreachable!(),
        }
    }

    /// Report the list of visibility arcs for the desired location ID.
    pub fn report_visibility_arcs<S: StateSpecTrait>(
        &self,
        state_spec: &S,
        location_id: i32,
        start_epoch: Epoch,
        end_epoch: Epoch,
        sample_rate: Duration,
        obstructing_body: Option<Frame>,
    ) -> Result<Vec<VisibilityArc>, AnalysisError> {
        // Find the event arcs first to ensure that the location is valid so we can unwrap safely after the loop.
        let event =
            Event::visible_from_location_id(location_id, obstructing_body, state_spec.ab_corr());
        let event_arcs = self.report_event_arcs(state_spec, &event, start_epoch, end_epoch)?;

        // Find the location info
        let mut location_ref = None;
        let mut location = None;
        'outer: for location_data in self.location_data.values().rev() {
            for (idx, (opt_id, opt_name)) in location_data.lut.entries() {
                if let Some(id) = opt_id
                    && id == location_id
                {
                    // The stored index comes from the loaded dataset's lookup table and is not
                    // cross-checked against the data length when decoding, so indexing directly
                    // panics on a dataset whose entry points past `data`. Match location_from_id
                    // and skip this hit so a later dataset holding the id at a valid index still
                    // resolves.
                    if let Some(datum) = location_data.data.get(idx as usize) {
                        match opt_name {
                            Some(name) => location_ref = Some(format!("{name} (#{id})")),
                            None => location_ref = Some(format!("#{id}")),
                        };
                        location = Some(datum.clone());
                        break 'outer;
                    }
                }
            }
        }

        // Build the AER data
        let mut arcs = Vec::with_capacity(event_arcs.len());
        let location_ref = location_ref.ok_or(AnalysisError::GenericAnalysisError {
            err: format!("location reference not found for location ID {location_id}"),
        })?;
        let location = location.ok_or(AnalysisError::GenericAnalysisError {
            err: format!("location data not found for location ID {location_id}"),
        })?;

        for comm in event_arcs {
            let ts = TimeSeries::exclusive(comm.start_epoch(), comm.end_epoch(), sample_rate);
            let mut aer_data = ts
                .par_bridge()
                .map(|epoch| {
                    self.azimuth_elevation_range_sez_from_location_picard(
                        epoch,
                        |epoch_eval| {
                            state_spec
                                .evaluate_geometric(epoch_eval, self)
                                .map_err(|e| AlmanacError::GenericError {
                                    err: format!("{e}"),
                                })
                        },
                        &location,
                        obstructing_body,
                        event.ab_corr,
                    )
                    .map_err(|source| AnalysisError::GenericAnalysisError {
                        err: format!("computing AER at {epoch}: {source}"),
                    })
                })
                .collect::<Result<Vec<AzElRange>, AnalysisError>>()?;
            aer_data.sort_unstable_by_key(|aer| aer.epoch);

            arcs.push(VisibilityArc {
                rise: comm.rise,
                fall: comm.fall,
                location_ref: location_ref.clone(),
                aer_data,
                sample_rate,
                location: location.clone(),
            });
        }

        Ok(arcs)
    }
}
