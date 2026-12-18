/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use hifitime::{Epoch, Unit as TimeUnit};
use snafu::ResultExt;

use crate::{
    NaifId,
    constants::{celestial_objects::SUN, frames::EARTH_ICRS, orientations::ICRS},
    errors::{AlmanacError, AlmanacResult, EphemerisSnafu, OrientationSnafu, PhysicsError},
    math::{Vector3, cartesian::CartesianState, rotation::DCM, units::LengthUnit},
    orientations::OrientationPhysicsSnafu,
    prelude::{Aberration, Frame},
};

use super::Almanac;

impl Almanac {
    /// Returns the Cartesian state needed to transform the `target_frame` to the `observer_frame`.
    ///
    /// # SPICE Compatibility
    /// This function is the SPICE equivalent of spkezr: `spkezr(TARGET_ID, EPOCH_TDB_S, ORIENTATION_ID, ABERRATION, OBSERVER_ID)`
    /// In ANISE, the TARGET_ID and ORIENTATION are provided in the first argument (TARGET_FRAME), as that frame includes BOTH
    /// the target ID and the orientation of that target. The EPOCH_TDB_S is the epoch in the TDB time system, which is computed
    /// in ANISE using Hifitime. THe ABERRATION is computed by providing the optional Aberration flag. Finally, the OBSERVER
    /// argument is replaced by OBSERVER_FRAME: if the OBSERVER_FRAME argument has the same orientation as the TARGET_FRAME, then this call
    /// will return exactly the same data as the spkerz SPICE call.
    ///
    /// # Note
    /// The units will be those of the underlying ephemeris data (typically km and km/s)
    #[deprecated(since = "1.0.0", note = "use state_of instead")]
    pub fn transform(
        &self,
        target_frame: Frame,
        observer_frame: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        self.state_of(target_frame.ephemeris_id, observer_frame, epoch, ab_corr)
    }

    /// Returns the provided state as seen from the observer frame, given the aberration.
    pub fn transform_to(
        &self,
        mut state: CartesianState,
        observer_frame: Frame,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        // If the input and final rotations differ, rotate into ICRS first
        state = if state.frame.orient_origin_match(observer_frame) {
            state
        } else {
            self.rotate_to(state, state.frame.with_orient(ICRS))
                .context(OrientationSnafu {
                    action: "transform state dcm",
                })?
        };

        // Transform in the base frame or the common frame
        state = self
            .translate_to(state, observer_frame, ab_corr)
            .context(EphemerisSnafu {
                action: "transform state",
            })?;

        // Rotate into the observer frame
        self.rotate_to(state, observer_frame)
            .context(OrientationSnafu {
                action: "transform state",
            })
    }

    // Mirror rotate's identity case only when no frame metadata can be loaded.
    // For signed zero or nonfinite values keep the full matrix multiplication
    // so its IEEE-754 behavior remains unchanged.
    #[inline]
    fn can_skip_rotation(&self, state: &CartesianState, observer: Frame) -> bool {
        self.planetary_data.is_empty()
            && state.frame.frame_match(observer)
            && state
                .radius_km
                .iter()
                .chain(state.velocity_km_s.iter())
                .all(|v| v.is_normal() || v.to_bits() == 0)
    }

    /// Returns the Cartesian state of the object as seen from the provided observer frame (essentially `spkezr`).
    ///
    /// # Note
    /// The units will be those of the underlying ephemeris data (typically km and km/s)
    pub fn state_of(
        &self,
        target_id: NaifId,
        observer: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        // Translate
        let state = self
            .translate(target_id, observer, epoch, true, ab_corr)
            .context(EphemerisSnafu { action: "state of" })?;

        if self.can_skip_rotation(&state, observer) {
            return Ok(state);
        }

        // Translation already resolved the observer metadata. Restore only its requested orientation.
        let dcm = self
            .rotate(
                state.frame,
                state.frame.with_orient(observer.orientation_id),
                epoch,
            )
            .context(OrientationSnafu { action: "state of" })?;

        (dcm * state)
            .context(OrientationPhysicsSnafu {})
            .context(OrientationSnafu { action: "state of" })
    }

    /// Equivalent to [Self::state_of] for several targets at one epoch and observer.
    ///
    /// Preserves input order and duplicates, returning the first error in that order.
    /// An empty list requires no ephemeris or orientation data.
    pub fn states_of(
        &self,
        targets: &[NaifId],
        observer: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<Vec<CartesianState>> {
        if let [target] = targets {
            return self
                .state_of(*target, observer, epoch, ab_corr)
                .map(|state| vec![state]);
        }
        let mut states = Vec::with_capacity(targets.len());
        let mut observer_ssb = None;
        let mut rotation: Option<(Frame, DCM)> = None;
        for &target_id in targets {
            let state = self
                .translate_with_observer(
                    target_id,
                    observer,
                    epoch,
                    true,
                    ab_corr,
                    Some(&mut observer_ssb),
                )
                .context(EphemerisSnafu { action: "state of" })?;
            if self.can_skip_rotation(&state, observer) {
                states.push(state);
                continue;
            }
            let dcm = match rotation {
                Some((from, dcm)) if from.frame_match(state.frame) => dcm,
                _ => {
                    let dcm = self
                        .rotate(
                            state.frame,
                            state.frame.with_orient(observer.orientation_id),
                            epoch,
                        )
                        .context(OrientationSnafu { action: "state of" })?;
                    rotation = Some((state.frame, dcm));
                    dcm
                }
            };
            states.push(
                (dcm * state)
                    .context(OrientationPhysicsSnafu {})
                    .context(OrientationSnafu { action: "state of" })?,
            );
        }
        Ok(states)
    }

    /// Returns the Cartesian state with velocity set to ZERO of the object as seen from the provided observer frame.
    ///
    /// # Note
    /// The units will be those of the underlying ephemeris data (typically km and km/s)
    pub fn position_of(
        &self,
        target_id: NaifId,
        observer: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        // Translate
        let state = self
            .translate(target_id, observer, epoch, false, ab_corr)
            .context(EphemerisSnafu {
                action: "position of",
            })?;

        if self.can_skip_rotation(&state, observer) {
            return Ok(state);
        }

        // Translation already resolved the observer metadata. Restore only its requested orientation.
        let dcm = self
            .rotate(
                state.frame,
                state.frame.with_orient(observer.orientation_id),
                epoch,
            )
            .context(OrientationSnafu {
                action: "position of",
            })?;

        (dcm * state)
            .context(OrientationPhysicsSnafu {})
            .context(OrientationSnafu {
                action: "position of",
            })
    }

    /// Alias fo SPICE's `spkezr` where the inputs must be the NAIF IDs of the objects and frames with the caveat that the aberration is moved to the last positional argument.
    pub fn spk_ezr(
        &self,
        target: NaifId,
        epoch: Epoch,
        frame: NaifId,
        observer: NaifId,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        self.state_of(target, Frame::new(observer, frame), epoch, ab_corr)
    }

    /// Builds a state from the supplied position, velocity and input units, then
    /// transforms it from `from_frame` to `to_frame`, including frame rotations.
    #[allow(clippy::too_many_arguments)]
    pub fn transform_state_to(
        &self,
        position: Vector3,
        velocity: Vector3,
        from_frame: Frame,
        to_frame: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
        distance_unit: LengthUnit,
        time_unit: TimeUnit,
    ) -> AlmanacResult<CartesianState> {
        let distance_factor = distance_unit.to_meters() * LengthUnit::Kilometer.from_meters();
        let state = CartesianState {
            radius_km: position * distance_factor,
            velocity_km_s: velocity * distance_factor / time_unit.in_seconds(),
            epoch,
            frame: from_frame,
        };

        // transform_to resolves the source orientation before adding the
        // ephemeris translation, so components are never mixed across bases.
        self.transform_to(state, to_frame, ab_corr)
    }

    /// Returns the unitary 3D vector between two [Frame]s (solid bodies) at desired [Epoch]
    pub fn unit_vector(
        &self,
        target_id: NaifId,
        observer: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<Vector3> {
        let state = self.position_of(target_id, observer, epoch, ab_corr)?;
        if state.rmag_km() > 0.0 {
            Ok(state.radius_km / state.rmag_km())
        } else {
            Err(AlmanacError::AlmanacPhysics {
                action: "computing unit vector",
                source: Box::new(PhysicsError::AppliedMath {
                    source: crate::errors::MathError::DivisionByZero {
                        action: "requested unit vector of zero magnitude",
                    },
                }),
            })
        }
    }

    /// Returns the unitary 3D vector between desired [Frame] (solid body) and the Sun at desired [Epoch]
    pub fn sun_unit_vector(
        &self,
        epoch: Epoch,
        observer_frame: Frame,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<Vector3> {
        self.unit_vector(SUN, observer_frame, epoch, ab_corr)
    }

    /// Returns the unitary 3D vector between Earth and Sun at desired [Epoch].
    pub fn earth_sun_unit_vector(
        &self,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<Vector3> {
        self.unit_vector(SUN, EARTH_ICRS, epoch, ab_corr)
    }
}
