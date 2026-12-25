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

use super::EphemerisError;
use super::EphemerisPhysicsSnafu;
use crate::NaifId;
use crate::almanac::Almanac;
use crate::astro::Aberration;
use crate::astro::aberration::stellar_aberration;
use crate::constants::SPEED_OF_LIGHT_KM_S;
use crate::constants::frames::SSB_ICRS;
use crate::constants::orientations::ICRS;
use crate::ephemerides::TranslationMixedOrientationSnafu;
use crate::frames::FrameUid;
use crate::hifitime::Epoch;
use crate::math::Vector3;
use crate::math::cartesian::CartesianState;
use crate::math::units::*;
use crate::naif::daf::DAFError;
use crate::naif::spk::summary::SPKSummaryRecord;
use crate::prelude::Frame;

/// **Limitation:** no translation or rotation may have more than 8 nodes.
pub const MAX_TREE_DEPTH: usize = 8;

type SpkHop<'a> = (&'a SPKSummaryRecord, usize, usize);

impl Almanac {
    /// Returns the Cartesian state (or position only if compute_velocity=false) of the target frame as seen from the observer frame at the provided epoch, and optionally given the aberration correction.
    ///
    /// # SPICE Compatibility
    /// This function is the SPICE equivalent of spkezr: `spkezr(TARGET_ID, EPOCH_TDB_S, ORIENTATION_ID, ABERRATION, OBSERVER_ID)`
    /// In ANISE, the TARGET_ID and ORIENTATION are provided in the first argument (TARGET_FRAME), as that frame includes BOTH
    /// the target ID and the orientation of that target. The EPOCH_TDB_S is the epoch in the TDB time system, which is computed
    /// in ANISE using Hifitime. THe ABERRATION is computed by providing the optional Aberration flag. Finally, the OBSERVER
    /// argument is replaced by OBSERVER_FRAME: if the OBSERVER_FRAME argument has the same orientation as the TARGET_FRAME, then this call
    /// will return exactly the same data as the spkerz SPICE call.
    ///
    /// # Warning
    /// This function only performs the translation and no rotation whatsoever. Use the `transform` function instead to include rotations.
    ///
    /// # Note
    /// This function performs a recursion of no more than twice the [MAX_TREE_DEPTH].
    ///
    /// # Algorithm
    /// 1.  Walk backward up the ephemeris tree from both the target and observer frames in lockstep until their branches meet at a common ancestor,
    ///     stopping at the pre-computed ephemeris root and recording each resolved SPK summary hop along the way.
    /// 2.  Accumulate the state vectors along the forward (observer to common ancestor) and backward (target to common ancestor) hops using `evaluate_spk_summary`,
    ///     rotating the accumulated state "up" whenever a parent hop has a different orientation.
    /// 3.  If aberration corrections are requested, calculate the one-way light time and apply the correction to the target's position.
    /// 4.  The final state is the difference between the backward and forward state vectors.
    pub(crate) fn translate(
        &self,
        target_id: NaifId,
        mut observer_frame: Frame,
        epoch: Epoch,
        compute_velocity: bool,
        ab_corr: Option<Aberration>,
    ) -> Result<CartesianState, EphemerisError> {
        if observer_frame.ephem_origin_id_match(target_id) {
            // Both frames match, return zero state
            return Ok(CartesianState::zero_at_epoch(epoch, observer_frame));
        }

        // If there is no frame info, the user hasn't loaded this frame, but might still want to compute a translation.
        if !observer_frame.is_geodetic()
            && let Ok(obs_frame_info) = self.frame_info(observer_frame)
        {
            // User has loaded the planetary data for this frame, so let's use that as the observer frame.
            observer_frame = obs_frame_info;
        }

        let observer_id = observer_frame.ephemeris_id;

        match ab_corr {
            None => {
                // Geometric case (no aberration correction).
                let epoch_et_s = epoch.to_et_seconds();
                // Walk backward up the ephemeris tree from both the target and observer in lockstep
                // until their branches meet at their lowest common ancestor. Caching the root lets
                // us stop at the top of the tree, and recording each resolved SPK summary lets us
                // evaluate every hop directly without searching the SPK index a second time.
                let root = self.try_find_ephemeris_root()?;

                // Forward branch: observer -> ... -> common ancestor.
                // `fwd_nodes[i]` is the ephemeris ID after `i` hops; `fwd_hops[i]` transitions `fwd_nodes[i] -> fwd_nodes[i + 1]`.
                let mut fwd_nodes = [0_i32; MAX_TREE_DEPTH + 1];
                let mut fwd_hops: [Option<SpkHop<'_>>; MAX_TREE_DEPTH] = [None; MAX_TREE_DEPTH];
                fwd_nodes[0] = observer_id;
                let mut fwd_len = 0_usize;

                // Backward branch: target -> ... -> common ancestor.
                // `bwd_nodes[i]` is the ephemeris ID after `i` hops; `bwd_hops[i]` transitions `bwd_nodes[i] -> bwd_nodes[i + 1]`.
                let mut bwd_nodes = [0_i32; MAX_TREE_DEPTH + 1];
                let mut bwd_hops: [Option<SpkHop<'_>>; MAX_TREE_DEPTH] = [None; MAX_TREE_DEPTH];
                bwd_nodes[0] = target_id;
                let mut bwd_len = 0_usize;

                // A body may only ever be the center of loaded segments, e.g. body 1000000000 of the TT-TDB
                // segment in de442t.bsp. There is no summary for it, so its branch ends there. The other branch
                // may still reach it, so this error is only returned if the branches do not meet.
                let mut branch_end_err: Option<EphemerisError> = None;
                let mut bwd_ended = false;
                let mut fwd_ended = false;

                // Advance each branch one parent hop per iteration and stop as soon as either branch
                // hits a node already visited by the other (e.g., Earth and Moon both meet at EMB
                // in a single step without ever climbing to SSB).
                let (matched_fwd_len, matched_bwd_len) = 'search: {
                    for _ in 0..MAX_TREE_DEPTH {
                        let cur_bwd = bwd_nodes[bwd_len];
                        let cur_fwd = fwd_nodes[fwd_len];

                        // Step the target (backward) branch up to its parent, unless already at the root.
                        if !bwd_ended && cur_bwd != root {
                            match self.spk_summary_at_epoch(cur_bwd, epoch_et_s) {
                                Ok((summary, spk_no, _daf_idx, idx_in_spk)) => {
                                    let next_bwd = summary.center_id;
                                    bwd_hops[bwd_len] = Some((summary, spk_no, idx_in_spk));
                                    bwd_len += 1;
                                    bwd_nodes[bwd_len] = next_bwd;

                                    // If this parent is already on the observer's visited branch, we've found the common ancestor.
                                    if let Some(pos) =
                                        fwd_nodes[..=fwd_len].iter().position(|&id| id == next_bwd)
                                    {
                                        break 'search (pos, bwd_len);
                                    }
                                }
                                Err(e) => {
                                    bwd_ended = true;
                                    branch_end_err.get_or_insert(e);
                                }
                            }
                        }

                        // Step the observer (forward) branch up to its parent, unless already at the root.
                        if !fwd_ended && cur_fwd != root {
                            match self.spk_summary_at_epoch(cur_fwd, epoch_et_s) {
                                Ok((summary, spk_no, _daf_idx, idx_in_spk)) => {
                                    let next_fwd = summary.center_id;
                                    fwd_hops[fwd_len] = Some((summary, spk_no, idx_in_spk));
                                    fwd_len += 1;
                                    fwd_nodes[fwd_len] = next_fwd;

                                    // If this parent is already on the target's visited branch, we've found the common ancestor.
                                    if let Some(pos) =
                                        bwd_nodes[..=bwd_len].iter().position(|&id| id == next_fwd)
                                    {
                                        break 'search (fwd_len, pos);
                                    }
                                }
                                Err(e) => {
                                    fwd_ended = true;
                                    branch_end_err.get_or_insert(e);
                                }
                            }
                        }

                        // Both branches ended without intersecting: disjoint trees.
                        if (bwd_ended || bwd_nodes[bwd_len] == root)
                            && (fwd_ended || fwd_nodes[fwd_len] == root)
                        {
                            if let Some(err) = branch_end_err {
                                return Err(err);
                            }
                            return Err(EphemerisError::TranslationOrigin {
                                from: Frame::from_ephem_icrs(observer_id).into(),
                                to: Frame::from_ephem_icrs(target_id).into(),
                                epoch,
                            });
                        }
                    }

                    return Err(EphemerisError::SPK {
                        action: "computing common path between frames",
                        source: Box::new(DAFError::MaxRecursionDepth),
                    });
                };

                // The `fwrd` variables accumulate the state of the observer frame relative to the common ancestor.
                // If `matched_fwd_len == 0`, the observer itself is the common ancestor, so its state stays zero.
                let mut pos_fwrd = Vector3::zeros();
                let mut vel_fwrd = Vector3::zeros();
                let mut orient_fwrd = observer_frame.orientation_id;
                let mut ephem_fwrd = observer_id;

                for (step, hop) in fwd_hops[..matched_fwd_len].iter().enumerate() {
                    let (summary, spk_no, idx_in_spk) =
                        hop.expect("hop within matched_fwd_len must be Some");

                    // Evaluate this hop's translation from the current forward frame to its parent.
                    let (cur_pos, cur_vel) = self.evaluate_spk_summary(
                        summary,
                        spk_no,
                        idx_in_spk,
                        epoch_et_s,
                        compute_velocity,
                    )?;

                    // Frame check on the translation in case one of the loaded SPK files has a different orientation.
                    // On `step == 0` there is no prior accumulated state to rotate; from `step >= 1` onward,
                    // if the parent hop uses a different orientation than what we accumulated so far, rotate the
                    // previously accumulated state "up" into the parent's orientation before adding this hop.
                    // Rotating "up" reduces the number of rotations because the leaves _might_ be in non-ICRS
                    // (e.g. a spacecraft SPK) whereas the DE planetary files higher up the tree always are.
                    if step > 0 && summary.frame_id != orient_fwrd {
                        let from_frame = Frame::new(ephem_fwrd, orient_fwrd);
                        let to_frame = Frame::from(summary.center_frame_uid());
                        let prev_state = self
                            .rotate_state_to(pos_fwrd, vel_fwrd, from_frame, to_frame, epoch)
                            .context(TranslationMixedOrientationSnafu {
                                from: FrameUid::from(from_frame),
                                to: FrameUid::from(to_frame),
                                epoch,
                            })?;
                        pos_fwrd = prev_state.radius_km;
                        vel_fwrd = prev_state.velocity_km_s;
                    }

                    pos_fwrd += cur_pos;
                    vel_fwrd += cur_vel;
                    orient_fwrd = summary.frame_id;
                    ephem_fwrd = summary.center_id;
                }

                // The `bwrd` variables accumulate the state of the target frame relative to the common ancestor.
                // If `matched_bwd_len == 0`, the target itself is the common ancestor, so its state stays zero.
                let mut pos_bwrd = Vector3::zeros();
                let mut vel_bwrd = Vector3::zeros();
                let mut orient_bwrd = observer_frame.orientation_id;
                let mut ephem_bwrd = target_id;
                for (step, hop) in bwd_hops[..matched_bwd_len].iter().enumerate() {
                    let (summary, spk_no, idx_in_spk) =
                        hop.expect("hop within matched_bwd_len must be Some");

                    // Evaluate this hop's translation from the current backward frame to its parent.
                    let (cur_pos, cur_vel) = self.evaluate_spk_summary(
                        summary,
                        spk_no,
                        idx_in_spk,
                        epoch_et_s,
                        compute_velocity,
                    )?;

                    // Same as on the forward branch: if we have already accumulated state in a different orientation,
                    // rotate the previously accumulated state "up" to match this parent hop's orientation before adding.
                    if step > 0 && summary.frame_id != orient_bwrd {
                        let from_frame = Frame::new(ephem_bwrd, orient_bwrd);
                        let to_frame = Frame::from(summary.center_frame_uid());
                        let prev_state = self
                            .rotate_state_to(pos_bwrd, vel_bwrd, from_frame, to_frame, epoch)
                            .context(TranslationMixedOrientationSnafu {
                                from: FrameUid::from(from_frame),
                                to: FrameUid::from(to_frame),
                                epoch,
                            })?;
                        pos_bwrd = prev_state.radius_km;
                        vel_bwrd = prev_state.velocity_km_s;
                    }

                    pos_bwrd += cur_pos;
                    vel_bwrd += cur_vel;
                    orient_bwrd = summary.frame_id;
                    ephem_bwrd = summary.center_id;
                }

                // The resulting state is expressed in the orientation of the common-ancestor hop:
                // if the target was already the common ancestor (no backward hops), use the forward branch's orientation.
                let orient_id = if matched_bwd_len == 0 {
                    orient_fwrd
                } else {
                    orient_bwrd
                };

                // The final state is the difference between the state of the target and the observer, both relative to the common ancestor.
                Ok(CartesianState {
                    radius_km: pos_bwrd - pos_fwrd,
                    velocity_km_s: vel_bwrd - vel_fwrd,
                    epoch,
                    frame: observer_frame.with_orient(orient_id),
                })
            }
            Some(ab_corr) => {
                // Aberration correction case. This is a rewrite of NAIF SPICE's `spkapo`.

                // Find the geometric position of the observer body with respect to the solar system barycenter (SSB).
                let obs_ssb = self.translate(
                    observer_id,
                    SSB_ICRS,
                    epoch,
                    compute_velocity || ab_corr.stellar,
                    None,
                )?;
                let obs_ssb_pos_km = obs_ssb.radius_km;
                let obs_ssb_vel_km_s = obs_ssb.velocity_km_s;

                // Find the geometric position of the target body with respect to the SSB at the same epoch.
                let tgt_ssb = self.translate(target_id, SSB_ICRS, epoch, compute_velocity, None)?;
                let tgt_ssb_pos_km = tgt_ssb.radius_km;
                let tgt_ssb_vel_km_s = tgt_ssb.velocity_km_s;

                // Calculate the initial relative position and velocity.
                let mut rel_pos_km = tgt_ssb_pos_km - obs_ssb_pos_km;
                let mut rel_vel_km_s = tgt_ssb_vel_km_s - obs_ssb_vel_km_s;

                // Compute the initial one-way light time.
                let mut one_way_lt_s = rel_pos_km.norm() / SPEED_OF_LIGHT_KM_S;

                // Iteratively correct for the one-way light time.
                // The number of iterations depends on whether a converged solution is requested.
                let num_it = if ab_corr.converged { 3 } else { 1 };
                let lt_sign = if ab_corr.transmit_mode { 1.0 } else { -1.0 };

                for _ in 0..num_it {
                    // Calculate the light-time corrected epoch.
                    let epoch_lt = epoch + lt_sign * one_way_lt_s * TimeUnit::Second;
                    // Find the position of the target at the corrected epoch.
                    let tgt_ssb = self
                        .translate(
                            target_id,
                            SSB_ICRS,
                            epoch_lt,
                            compute_velocity || ab_corr.stellar,
                            None,
                        )
                        .map_err(|e| EphemerisError::LightTimeCorrection {
                            epoch,
                            epoch_lt,
                            ab_corr,
                            source: Box::new(e),
                        })?;
                    let tgt_ssb_pos_km = tgt_ssb.radius_km;
                    let tgt_ssb_vel_km_s = tgt_ssb.velocity_km_s;
                    // Update the relative position.
                    rel_pos_km = tgt_ssb_pos_km - obs_ssb_pos_km;
                    let r_norm = rel_pos_km.norm();
                    // Update the light-time corrected relative velocity.
                    let geometric_rel_vel = tgt_ssb_vel_km_s - obs_ssb_vel_km_s;
                    if r_norm > 0.0 {
                        let inv_c_r = 1.0 / (SPEED_OF_LIGHT_KM_S * r_norm);
                        let r_dot_v_rel = rel_pos_km.dot(&geometric_rel_vel);
                        let r_dot_v_tgt = rel_pos_km.dot(&tgt_ssb_vel_km_s);
                        // The rate of change of light time.
                        let dlt = (inv_c_r * r_dot_v_rel) / (1.0 - lt_sign * r_dot_v_tgt * inv_c_r);
                        rel_vel_km_s = tgt_ssb_vel_km_s * (1.0 + lt_sign * dlt) - obs_ssb_vel_km_s;
                    } else {
                        rel_vel_km_s = geometric_rel_vel;
                    }
                    // Update the one-way light time for the next iteration.
                    one_way_lt_s = r_norm / SPEED_OF_LIGHT_KM_S;
                }

                // If stellar aberration correction is requested, apply it now.
                if ab_corr.stellar {
                    rel_pos_km = stellar_aberration(rel_pos_km, obs_ssb_vel_km_s, ab_corr)
                        .context(EphemerisPhysicsSnafu {
                            action: "computing stellar aberration",
                        })?;
                }

                Ok(CartesianState {
                    radius_km: rel_pos_km,
                    velocity_km_s: rel_vel_km_s,
                    epoch,
                    frame: observer_frame.with_orient(ICRS),
                })
            }
        }
    }

    /// Translates the provided Cartesian state into the requested observer frame
    ///
    /// **WARNING:** This function only performs the translation and no rotation _whatsoever_. Use the `transform_to` function instead to include rotations.
    pub(crate) fn translate_to(
        &self,
        state: CartesianState,
        mut observer_frame: Frame,
        ab_corr: Option<Aberration>,
    ) -> Result<CartesianState, EphemerisError> {
        let frame_state = self.translate(
            state.frame.ephemeris_id,
            observer_frame,
            state.epoch,
            true,
            ab_corr,
        )?;

        // Unchecked add because the state param is still in the original frame, but the frame_state is in the observer frame.
        let mut new_state = state.add_unchecked(&frame_state);

        // If there is no frame info, the user hasn't loaded this frame, but might still want to compute a translation.
        if let Ok(obs_frame_info) = self.frame_info(observer_frame) {
            // User has loaded the planetary data for this frame, so let's use that as the to_frame.
            observer_frame = obs_frame_info;
        }
        new_state.frame = observer_frame.with_orient(state.frame.orientation_id);
        Ok(new_state)
    }
}

#[cfg(test)]
mod translation_ut {
    use crate::naif::daf::{FileRecord, SummaryRecord};
    use crate::naif::spk::summary::SPKSummaryRecord;
    use crate::prelude::*;
    use zerocopy::IntoBytes;

    /// Builds an SPK of Type 2 segments from (target, center, constant X position in km).
    fn spk_with_constant_segments(segments: &[(i32, i32, f64)]) -> SPK {
        const HALF_SPAN_S: f64 = 1e9;
        // The file record, the summaries and the names take one record of 128 doubles each.
        const FIRST_DATA_IDX: usize = 3 * 128 + 1;

        let mut file_record = FileRecord::spk("CONST");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let header = SummaryRecord {
            next_record: 0.0,
            prev_record: 0.0,
            num_summaries: segments.len() as f64,
        };
        let mut summaries = header.as_bytes().to_vec();
        let mut data: Vec<f64> = Vec::new();
        for (target_id, center_id, x_km) in segments.iter().copied() {
            let start_idx = FIRST_DATA_IDX + data.len();
            // One Chebyshev record: midpoint, radius, and two coefficients for each of X, Y and Z.
            data.extend([0.0, HALF_SPAN_S, x_km, 0.0, 0.0, 0.0, 0.0, 0.0]);
            // Segment trailer: start epoch, interval length, record size, number of records.
            data.extend([-HALF_SPAN_S, 2.0 * HALF_SPAN_S, 8.0, 1.0]);
            let summary = SPKSummaryRecord {
                start_epoch_et_s: -HALF_SPAN_S,
                end_epoch_et_s: HALF_SPAN_S,
                target_id,
                center_id,
                frame_id: 1,
                data_type_i: 2,
                start_idx: start_idx as i32,
                end_idx: (FIRST_DATA_IDX + data.len() - 1) as i32,
            };
            summaries.extend_from_slice(summary.as_bytes());
        }

        let mut bytes = file_record.as_bytes().to_vec();
        bytes.resize(1024, 0);
        bytes.extend(summaries);
        bytes.resize(3 * 1024, 0);
        bytes.extend_from_slice(data.as_bytes());

        SPK::parse(bytes.into()).unwrap()
    }

    #[test]
    fn translate_body_that_is_only_a_center() {
        // As in de442t.bsp, body 1000000000 is the center of a segment but never a target,
        // and it is not connected to the planetary ephemerides.
        const CENTER: i32 = 1_000_000_000;
        const BODY: i32 = 1_000_000_001;
        const CHILD: i32 = 1_000_000_002;
        let almanac = Almanac::from_spk(spk_with_constant_segments(&[
            (3, 0, 5.0),
            (BODY, CENTER, 10.0),
            (CHILD, BODY, 2.0),
        ]));
        let epoch = Epoch::from_et_seconds(0.0);

        for (target, observer, x_km) in [
            (BODY, CENTER, 10.0),
            (CENTER, BODY, -10.0),
            (CHILD, CENTER, 12.0),
            (CENTER, CHILD, -12.0),
        ] {
            let state = almanac
                .translate(target, Frame::from_ephem_j2000(observer), epoch, true, None)
                .unwrap_or_else(|e| panic!("{target} from {observer}: {e}"));
            assert_eq!(state.radius_km.x, x_km, "{target} from {observer}");
        }

        // The Earth-Moon barycenter is in another tree: still an error, which names the missing body.
        for (target, observer) in [(3, BODY), (BODY, 3)] {
            let err = almanac
                .translate(target, Frame::from_ephem_j2000(observer), epoch, true, None)
                .unwrap_err();
            assert!(err.to_string().contains("1000000000"), "{err}");
        }
    }
}
