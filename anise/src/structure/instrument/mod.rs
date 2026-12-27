/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use crate::astro::PhysicsResult;
use crate::errors::PhysicsError;
use crate::math::Vector3;
use crate::math::cartesian::CartesianState;
use crate::math::rotation::EulerParameter;
use crate::structure::dataset::DataSetT;
use core::f64::consts::TAU;
use core::fmt;

#[cfg(feature = "python")]
use pyo3::prelude::*;

#[cfg(feature = "python")]
mod python;

mod enc_dec;

#[derive(Copy, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "python", pyclass(from_py_object))]
#[cfg_attr(feature = "python", pyo3(module = "anise.instrument"))]
pub enum FovShape {
    /// Circular Field of View (e.g., simple antenna, laser)
    ///
    /// :type half_angle_deg: float
    Conical { half_angle_deg: f64 },
    /// Rectangular Field of View (e.g., camera sensors)
    ///
    /// **Convention:** Assumes the instrument frame is defined such that:
    /// * +Z is the Boresight
    /// * +X is the "Width" direction
    /// * +Y is the "Height" direction
    ///
    /// :type x_half_angle_deg: float
    /// :type y_half_angle_deg: float
    Rectangular {
        x_half_angle_deg: f64,
        y_half_angle_deg: f64,
    },
}

impl Default for FovShape {
    fn default() -> Self {
        Self::Conical {
            half_angle_deg: 0.0,
        }
    }
}

impl fmt::Display for FovShape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// Instrument is defined by a mounting Euler Parameter, a mounting translation ("level arm"), and a field of view of the instrument.
/// Notations: frame N is inertial; frame B is body; frame I is instrument.
///
/// :type q_to_i: Quaternion
/// :type offset: numpy.ndarray
/// :type fov: FovShape
#[cfg_attr(feature = "python", pyclass(from_py_object))]
#[cfg_attr(feature = "python", pyo3(module = "anise.instrument"))]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Instrument {
    /// The static rotation from the Parent Frame to the instrument Frame.
    /// (How the camera is bolted onto the bus).
    pub q_to_i: EulerParameter,

    /// The translation offset from the Parent Frame origin (CoM) to the instrument origin.
    /// (The "Lever Arm"), in km.
    pub offset_i_km: Vector3,

    /// The geometric definition of the field of view.
    pub fov: FovShape,
}

impl Instrument {
    /// Computes the state (orientation + Cartesian state) of the instrument
    /// at a specific instant, given the spacecraft's state.
    ///
    /// WARNING: Transport theorem is only applied if `omega_body_deg_s` is provided.
    /// It must be the angular velocity of the spacecraft body frame relative to the `sc_state` frame in body axes in deg/s.
    ///
    /// NOTE: If you have a [`DCM`](crate::math::rotation::DCM) with a time derivative, you can pass
    /// `dcm.angular_velocity_deg_s()` directly as `omega_body_deg_s`.
    ///
    /// NOTE: This call will return an error if the reference frames are not adequate.
    /// Example:
    /// - If the mounting quaternion (`q_to_i`) "from" frame does not match `q_sc_to_b` "to" frame ID.
    pub fn transform_state(
        &self,
        q_sc_to_b: EulerParameter,
        mut sc_state: CartesianState,
        omega_body_deg_s: Option<Vector3>,
    ) -> PhysicsResult<(EulerParameter, CartesianState)> {
        // Quaternion to rotate from the sc_state orientation to instrument.
        let q_n_to_i = (self.q_to_i * q_sc_to_b)?;

        // Lever arm rotated into the frame of the sc_state.
        let q_b_to_n = q_sc_to_b.conjugate();
        let offset_n_km = q_b_to_n * self.offset_i_km;

        // Usurp the sc_state as the position of the instrument in the inertial frame
        sc_state.radius_km += offset_n_km;

        // Apply the transport theorem for the rotating lever arm if angular velocity is provided.
        if let Some(omega_body_deg_s) = omega_body_deg_s {
            let omega_body_rad_s = omega_body_deg_s.map(f64::to_radians);
            let vel_offset_b_km_s = omega_body_rad_s.cross(&self.offset_i_km);
            sc_state.velocity_km_s += q_b_to_n * vel_offset_b_km_s;
        }

        Ok((q_n_to_i, sc_state))
    }
}

#[cfg_attr(feature = "python", pymethods)]
impl Instrument {
    /// Calculates the angular margin to the FOV boundary in degrees.
    ///
    /// # Arguments
    /// * sc_q_to_b: rotation from the sc_state frame to the body frame in which is expressed the instrument rotation.
    /// * sc_state: state of the spacecraft, typically in an inertial frame
    /// * target_state: state of the target object in the same frame as the sc_state, e.g. IAU Moon if sc_state is in IAU Moon
    ///
    /// This is a continuous function suitable for event detection (root finding).
    /// * `> 0.0`: Target is INSIDE.
    /// * `< 0.0`: Target is OUTSIDE.
    /// * `= 0.0`: Target is ON THE BOUNDARY.
    ///
    /// NOTE: This call will return an error if the reference frames are not adequate.
    /// Example:
    /// - If the mounting rotation "from" frame does not match in sc_attitude_to_body "to" frame IDs
    /// - If the target state frame ID is not identical to the instrument's inertial state given the sc_attitude Euler Parameter.
    ///
    ///
    /// :type sc_q_to_b: Quaternion
    /// :type sc_state: Orbit
    /// :type target_state: Orbit
    /// :rtype: float
    pub fn fov_margin_deg(
        &self,
        sc_q_to_b: EulerParameter,
        sc_state: CartesianState,
        target_state: CartesianState,
    ) -> PhysicsResult<f64> {
        // 1. Get the instrument Frame State
        let (q_i_to_s, instrument_state_s) = self.transform_state(sc_q_to_b, sc_state, None)?;

        // 2. Compute the vector to the target in the instrument Frame
        let r_rel_km = (target_state - instrument_state_s)?.radius_km;

        // Robustness: If target is coincident with instrument, margin is undefined (or handle gracefully)
        if r_rel_km.norm() < 1e-9 {
            return Ok(-1.0); // Fail-safe: consider "inside the camera" as obscured/invalid
        }

        // Relative state of instrument to target in the target orientation (claimed here to be inertial but does not need to be).
        let r_rel_n_km = q_i_to_s * r_rel_km;

        match self.fov {
            FovShape::Conical { half_angle_deg } => {
                let half_angle = half_angle_deg.to_radians();

                // Angle between the target vector and the defined boresight axis
                let angle_off_boresight = r_rel_n_km.angle(&Vector3::z());

                // Margin = Limit - Current
                Ok((half_angle - angle_off_boresight).to_degrees())
            }
            FovShape::Rectangular {
                x_half_angle_deg,
                y_half_angle_deg,
            } => {
                // Assumes instrument +Z is boresight.
                // Project into XZ and YZ planes.

                // Angle in the X-Z plane (Width)
                let angle_x = r_rel_n_km.x.atan2(r_rel_n_km.z).abs();

                // Angle in the Y-Z plane (Height)
                let angle_y = r_rel_n_km.y.atan2(r_rel_n_km.z).abs();

                let margin_x = x_half_angle_deg.to_radians() - angle_x;
                let margin_y = y_half_angle_deg.to_radians() - angle_y;

                // For the target to be "In FOV", BOTH margins must be positive.
                // Therefore, the smallest margin dictates the boundary crossing.
                Ok((margin_x.min(margin_y)).to_degrees())
            }
        }
    }

    /// Checks if a target is visible within the Field of View.
    ///
    /// :type sc_attitude_inertial_to_body: Quaternion
    /// :type sc_state: Orbit
    /// :type target_state: Orbit
    /// :rtype: bool
    pub fn is_target_in_fov(
        &self,
        sc_attitude_inertial_to_body: EulerParameter,
        sc_state: CartesianState,
        target_state: CartesianState,
    ) -> PhysicsResult<bool> {
        Ok(self.fov_margin_deg(sc_attitude_inertial_to_body, sc_state, target_state)? >= 0.0)
    }

    /// Computes the footprint (swath) of the instrument on a target body.
    ///
    /// This function projects the edges of the Field of View onto the provided target ellipsoid.
    ///
    /// # Arguments
    /// * `sc_q_n_to_b` - The orientation of the spacecraft body relative to Inertial.
    /// * `sc_state_target` - The inertial state (position/velocity) of the spacecraft.
    /// * `q_n_to_target` - The orientation of the target body frame relative to Inertial.
    /// * `resolution` - The number of points to generate along the FOV boundary.
    ///
    /// # Returns
    /// A vector of `Orbit` objects, each representing a point on the surface of the target
    /// expressed in the `target_frame` (Fixed).
    ///
    /// :type sc_q_n_to_b: Quaternion
    /// :type sc_state_target: Orbit
    /// :type q_n_to_target: Quaternion
    /// :type resolution: int
    /// :rtype: list[Orbit]
    pub fn footprint(
        &self,
        sc_q_n_to_b: EulerParameter,
        sc_state_target: CartesianState,
        q_n_to_target: EulerParameter,
        resolution: usize,
    ) -> PhysicsResult<Vec<CartesianState>> {
        let target_shape = sc_state_target
            .frame
            .shape
            .ok_or(PhysicsError::MissingFrameData {
                action: "retrieving ellipsoid shape",
                data: "shape",
                frame: sc_state_target.frame.into(),
            })?;

        let mut footprint = Vec::with_capacity(resolution);

        // Get Instrument State in Body Fixed frame (Position & Orientation)
        // q_n_to_i: Inertial -> Instrument
        let q_n_to_i = (self.q_to_i * sc_q_n_to_b)?;

        // Compute Relative Position in Target Body-Fixed Frame, which is just the radius because we're already in the fixed frame.
        let r_rel = sc_state_target.radius_km;

        // Transform to Target Body-Fixed Frame
        let pos_sensor_fixed = q_n_to_target * r_rel;

        // Compute Rotation from Instrument to Target Body-Fixed Frame
        // We rely on ANISE frame chaining checks, or manual composition if IDs differ.
        let q_i_to_target = (q_n_to_target * q_n_to_i.conjugate())?;

        // 4. Generate Rays in Instrument Frame (Z-forward)
        let rays_sensor = self.generate_fov_boundary_vectors(resolution);

        // 5. Intersect each ray
        for ray_s in rays_sensor {
            // Rotate ray to Target Fixed Frame
            let ray_fixed = q_i_to_target * ray_s;

            // Perform Intersection
            if let Some(surface_point) = target_shape.intersect(pos_sensor_fixed, ray_fixed) {
                // Construct Orbit
                // Velocity on surface is zero in the Fixed frame
                let orbit = CartesianState {
                    radius_km: surface_point,
                    velocity_km_s: Vector3::zeros(),
                    epoch: sc_state_target.epoch,
                    frame: sc_state_target.frame,
                };
                footprint.push(orbit);
            }
        }

        Ok(footprint)
    }
}

impl Instrument {
    /// Helper to generate unit vectors defining the boundary of the FOV in the Instrument Frame.
    fn generate_fov_boundary_vectors(&self, resolution: usize) -> Vec<Vector3> {
        let mut rays = Vec::with_capacity(resolution);

        match self.fov {
            FovShape::Conical { half_angle_deg } => {
                let half_angle = half_angle_deg.to_radians();
                let (sin_a, cos_a) = half_angle.sin_cos();

                for i in 0..resolution {
                    let phi = (i as f64) * TAU / (resolution as f64);
                    // Standard spherical coordinates (Z is boresight)
                    let v = Vector3::new(sin_a * phi.cos(), sin_a * phi.sin(), cos_a);
                    rays.push(v.normalize());
                }
            }
            FovShape::Rectangular {
                x_half_angle_deg,
                y_half_angle_deg,
            } => {
                let tx = x_half_angle_deg.to_radians().tan();
                let ty = y_half_angle_deg.to_radians().tan();

                // Define 4 corners in the Z=1 plane
                let corners = [
                    Vector3::new(-tx, ty, 1.0),  // Top-Left
                    Vector3::new(tx, ty, 1.0),   // Top-Right
                    Vector3::new(tx, -ty, 1.0),  // Bottom-Right
                    Vector3::new(-tx, -ty, 1.0), // Bottom-Left
                ];

                // Distribute points along the 4 edges
                let points_per_side = resolution / 4;
                // Ensure at least 1 point per side
                let points_per_side = if points_per_side == 0 {
                    1
                } else {
                    points_per_side
                };

                for i in 0..4 {
                    let start = corners[i];
                    let end = corners[(i + 1) % 4];

                    for j in 0..points_per_side {
                        let t = (j as f64) / (points_per_side as f64);
                        // Linear interpolation on the plane, then normalize
                        let v = (start * (1.0 - t) + end * t).normalize();
                        rays.push(v);
                    }
                }
            }
        }
        rays
    }
}

impl DataSetT for Instrument {
    const NAME: &'static str = "Instrument";
}

impl fmt::Display for Instrument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.offset_i_km.norm_squared() < f64::EPSILON {
            write!(f, "FOV of {}\tRotation: {}", self.fov, self.q_to_i)
        } else {
            // Stored in km, but most instruments are less than a meter away from the center of mass.
            let offset_i_m = self.offset_i_km * 1e3;
            write!(
                f,
                "FOV of {}\tRotation: {}\tTranslation: [{:1.6}, {:1.6}, {:1.6}] m",
                self.fov, self.q_to_i, offset_i_m.x, offset_i_m.y, offset_i_m.z
            )
        }
    }
}

#[cfg(test)]
mod ut_instrument {
    use super::*;
    use crate::math::Vector3;
    use crate::math::rotation::EulerParameter;
    use crate::prelude::{Epoch, Frame, Orbit};
    use crate::structure::planetocentric::ellipsoid::Ellipsoid;

    // Helper to create a dummy state at the origin
    fn state_at_origin(frame_id: i32) -> Orbit {
        CartesianState {
            epoch: Epoch::from_tdb_seconds(0.0),
            frame: Frame::from_orient_ssb(frame_id),
            radius_km: Vector3::zeros(),
            velocity_km_s: Vector3::zeros(),
        }
    }

    // Helper to create a dummy state at a specific position
    fn state_at_pos(frame_id: i32, pos: Vector3) -> Orbit {
        CartesianState {
            epoch: Epoch::from_tdb_seconds(0.0),
            frame: Frame::from_orient_ssb(frame_id),
            radius_km: pos,
            velocity_km_s: Vector3::zeros(),
        }
    }

    fn mock_target_frame(id: i32, shape: Ellipsoid) -> Frame {
        Frame {
            orientation_id: id,
            ephemeris_id: id,
            force_inertial: false,
            mu_km3_s2: None,
            shape: Some(shape),
            frozen_epoch: None,
        }
    }

    #[test]
    fn test_fov_conical_simple() {
        // SETUP: Simple Conical Instrument looking down +Z
        // Frames: 0=Inertial, 1=Body.
        let instrument = Instrument {
            q_to_i: EulerParameter::identity(1, 1),
            offset_i_km: Vector3::zeros(),
            fov: FovShape::Conical {
                half_angle_deg: 10.0,
            },
        };

        let sc_att = EulerParameter::identity(0, 1);
        let sc_state = state_at_origin(0);

        // CASE 1: Target straight ahead (+Z) -> Should be INSIDE
        // Margin should be roughly 10 deg (Target is at 0, Limit is 10)
        let target_pos_inside = Vector3::new(0.0, 0.0, 100.0);
        let target_state = state_at_pos(0, target_pos_inside);

        let margin = instrument
            .fov_margin_deg(sc_att, sc_state, target_state)
            .unwrap();

        assert!(margin > 0.0);
        assert!((margin - 10.0).abs() < 1e-6);
        assert!(
            instrument
                .is_target_in_fov(sc_att, sc_state, target_state)
                .unwrap()
        );

        // CASE 2: Target at 90 deg (+X) -> Should be OUTSIDE
        // Margin should be 10 - 90 = -80 deg
        let target_pos_outside = Vector3::new(100.0, 0.0, 0.0);
        let target_state_out = state_at_pos(0, target_pos_outside);

        let margin_out = instrument
            .fov_margin_deg(sc_att, sc_state, target_state_out)
            .unwrap();
        assert!(margin_out < 0.0);
        assert!((margin_out - -80.0).abs() < 1e-6);
        assert!(
            !instrument
                .is_target_in_fov(sc_att, sc_state, target_state_out)
                .unwrap()
        );
    }

    #[test]
    fn test_fov_rectangular_aspect() {
        // SETUP: Rectangular Instrument (Wide Width, Narrow Height)
        // X_Half = 20 deg, Y_Half = 5 deg.
        let instrument = Instrument {
            q_to_i: EulerParameter::identity(1, 1),
            offset_i_km: Vector3::zeros(),
            fov: FovShape::Rectangular {
                x_half_angle_deg: 20.0,
                y_half_angle_deg: 5.0,
            },
        };

        let sc_att = EulerParameter::identity(0, 1);
        let sc_state = state_at_origin(0);

        // CASE 1: Target is at 10 deg azimuth (X), 0 deg elevation (Y).
        // X Margin: 20 - 10 = +10.
        // Y Margin: 5 - 0 = +5.
        // Result: INSIDE. Min Margin = +5.
        let angle_rad = 10.0_f64.to_radians();
        let target_vec = Vector3::new(angle_rad.sin(), 0.0, angle_rad.cos());
        let target_state = state_at_pos(0, target_vec * 100.0);

        let margin = instrument
            .fov_margin_deg(sc_att, sc_state, target_state)
            .unwrap();
        assert!((margin - 5.0).abs() < 1.0); // Rough check on degrees logic
        assert!(
            instrument
                .is_target_in_fov(sc_att, sc_state, target_state)
                .unwrap()
        );

        // CASE 2: Target is at 0 deg azimuth (X), 10 deg elevation (Y).
        // X Margin: 20 - 0 = +20.
        // Y Margin: 5 - 10 = -5.
        // Result: OUTSIDE. Min Margin = -5.
        let angle_rad = 10.0_f64.to_radians();
        let target_vec = Vector3::new(0.0, angle_rad.sin(), angle_rad.cos());
        let target_state_out = state_at_pos(0, target_vec * 100.0);

        let margin_out = instrument
            .fov_margin_deg(sc_att, sc_state, target_state_out)
            .unwrap();
        assert!(margin_out < 0.0);
        assert!(
            !instrument
                .is_target_in_fov(sc_att, sc_state, target_state_out)
                .unwrap()
        );
    }

    #[test]
    fn test_offset_and_rotation() {
        // SETUP: Complex Geometry
        // Spacecraft is at (1000, 0, 0) km Inertial.
        // Instrument is offset by (0, 0, 1) km in Body Frame (Lever Arm).
        // Instrument is rotated 90 deg about Y relative to Body (Looks +X Body).
        // Body is aligned with Inertial.

        let sc_pos_inertial = Vector3::new(1000.0, 0.0, 0.0);
        let lever_arm_body = Vector3::new(0.0, 0.0, 1.0);

        // Rotation Body->Instrument: 90 deg about Y.
        // Body X maps to Instrument Z (Boresight).
        let mounting_rot = EulerParameter::about_y(90.0_f64.to_radians(), 1, 2);

        let instrument = Instrument {
            q_to_i: mounting_rot,
            offset_i_km: lever_arm_body,
            fov: FovShape::Conical {
                half_angle_deg: 5.0,
            },
        };

        let sc_att = EulerParameter::identity(0, 1);
        let sc_state = state_at_pos(0, sc_pos_inertial);

        // 1. Verify Inertial State Calculation
        // Expected Pos: SC Pos (1000,0,0) + Lever Arm (0,0,1) = (1000, 0, 1).
        // Note: SC attitude is identity, so Body frame == Inertial frame.
        let (q_inertial_inst, state_inst) =
            instrument.transform_state(sc_att, sc_state, None).unwrap();
        println!("{q_inertial_inst}");

        let diff_pos = state_inst.radius_km - Vector3::new(1000.0, 0.0, 1.0);
        assert!(
            diff_pos.norm() < 1e-6,
            "Instrument position calculation incorrect"
        );

        // 2. Verify Visibility
        // Target is at (2000, 0, 1).
        // Vector from Instrument: (2000,0,1) - (1000,0,1) = (1000, 0, 0).
        // In Body Frame (Identity SC att), this is +X.
        // The Instrument is rotated 90 deg Y, so it looks down Body +X.
        // Therefore, this target should be perfectly Boresighted.

        let target_state = state_at_pos(0, Vector3::new(2000.0, 0.0, 1.0));

        let margin = instrument
            .fov_margin_deg(sc_att, sc_state, target_state)
            .unwrap();
        assert!(
            (margin - 5.0).abs() < 1e-6,
            "Target should be on boresight (margin = half-angle)"
        );
        assert!(
            instrument
                .is_target_in_fov(sc_att, sc_state, target_state)
                .unwrap()
        );
    }

    #[test]
    fn test_frame_mismatch_error() {
        // Ensure error is returned if frames don't chain
        let instrument = Instrument {
            q_to_i: EulerParameter::identity(1, 2), // Body(1) -> Inst(2)
            offset_i_km: Vector3::zeros(),
            fov: FovShape::Conical {
                half_angle_deg: 1.0,
            },
        };

        // SC Attitude is Inertial(0) -> OtherFrame(5).
        // This should fail because '5' != '1' (Mounting Base).
        let sc_att = EulerParameter::identity(5, 0);
        let sc_state = state_at_origin(0);
        let target_state = state_at_origin(0);

        let result = instrument.fov_margin_deg(sc_att, sc_state, target_state);
        assert!(result.is_err());
    }

    #[test]
    fn test_footprint_nadir_spherical_conical() {
        // SETUP:
        // Target: Sphere R=6000 km at Origin.
        // Spacecraft: at (0, 0, 10000) km (4000 km altitude).
        // Attitude: Rotated 180 deg about X.
        //           SC Body +Z points to Inertial -Z (Nadir).
        // Instrument: Conical 10 deg FOV, Boresight +Z.

        let r_planet = 6000.0;
        let shape = Ellipsoid::from_sphere(r_planet);
        let target_frame = mock_target_frame(0, shape);

        let instrument = Instrument {
            q_to_i: EulerParameter::identity(1, 1),
            offset_i_km: Vector3::zeros(),
            fov: FovShape::Conical {
                half_angle_deg: 10.0,
            },
        };

        // SC Attitude: 180 deg about X so Z_body -> -Z_inertial
        let sc_att = EulerParameter::about_x(core::f64::consts::PI, 0, 1);
        let mut sc_state = state_at_pos(0, Vector3::new(0.0, 0.0, 10000.0));
        sc_state.frame = target_frame;
        let target_orient = EulerParameter::identity(0, 10); // Target fixed aligned with Inertial

        // ACT
        let footprint = instrument
            .footprint(
                sc_att,
                sc_state,
                target_orient,
                36, // resolution
            )
            .expect("Footprint computation failed");

        // ASSERT
        assert_eq!(footprint.len(), 36);

        for orbit in &footprint {
            let pos = orbit.radius_km;

            // 1. Check Surface Intersection: Norm should be R_planet
            assert!((pos.norm() - r_planet).abs() < 1e-6, "Point not on surface");

            // 2. Check Geometry:
            // Since we are looking straight down (Nadir) at Z=10000,
            // and FOV is 10 deg, the "ring" on the surface should have constant Z.
            // (Strictly speaking, it's a small circle of latitude).
            // We can check if the angle from Z-axis matches expectations,
            // but simply checking that Z is positive and constant is a good smoke test.
            assert!(pos.z > 0.0);
            assert!(
                (pos.z - footprint[0].radius_km.z).abs() < 1e-6,
                "Ring is not flat in Z"
            );
        }
    }

    #[test]
    fn test_footprint_rectangular_rotation() {
        // SETUP:
        // Similar to above, but with Rectangular FOV and rotated Instrument.
        // Instrument is rotated 90 deg about Z relative to Bus.
        // So Instrument "Width" (X) aligns with Bus Y.

        let r_planet = 6000.0;
        let shape = Ellipsoid::from_sphere(r_planet);
        let target_frame = mock_target_frame(0, shape);

        let instrument = Instrument {
            // Rotated 90 deg about Z: Inst X -> Body Y
            q_to_i: EulerParameter::about_z(core::f64::consts::FRAC_PI_2, 1, 2),
            offset_i_km: Vector3::zeros(),
            fov: FovShape::Rectangular {
                x_half_angle_deg: 20.0, // Wide
                y_half_angle_deg: 5.0,  // Narrow
            },
        };

        let sc_att = EulerParameter::about_x(core::f64::consts::PI, 0, 1); // Nadir Pointing
        let mut sc_state = state_at_pos(0, Vector3::new(0.0, 0.0, 10000.0));
        sc_state.frame = target_frame;
        let target_orient = EulerParameter::identity(0, 10);

        // ACT
        // Resolution 40 -> 10 points per side
        let footprint = instrument
            .footprint(sc_att, sc_state, target_orient, 40)
            .expect("Computation failed");

        // ASSERT
        assert_eq!(footprint.len(), 40);

        // Check Surface Intersection
        for orbit in &footprint {
            assert!((orbit.rmag_km() - r_planet).abs() < 1e-6);
        }

        // Check Orientation on Surface
        // Since Inst X (Wide, 20deg) is aligned with Body Y (and Inertial -Y),
        // The footprint should be wider in Y than in X.
        let max_y = footprint
            .iter()
            .map(|o| o.radius_km.y.abs())
            .fold(0.0, f64::max);
        let max_x = footprint
            .iter()
            .map(|o| o.radius_km.x.abs())
            .fold(0.0, f64::max);

        assert!(
            max_y > max_x,
            "Footprint should be wider in Y due to instrument rotation"
        );
    }

    #[test]
    fn test_footprint_miss() {
        // SETUP:
        // Spacecraft looking AWAY from the planet.
        // SC at (0, 0, 10000). Attitude Identity (Z body -> Z inertial).
        // Planet at (0, 0, 0).
        // Sensor looks at +Z (away from planet at origin).

        let shape = Ellipsoid::from_sphere(6000.0);
        let target_frame = mock_target_frame(0, shape);

        let instrument = Instrument {
            q_to_i: EulerParameter::identity(1, 1),
            offset_i_km: Vector3::zeros(),
            fov: FovShape::Conical {
                half_angle_deg: 10.0,
            },
        };

        let sc_att = EulerParameter::identity(0, 1); // Z -> Z (Away)
        let mut sc_state = state_at_pos(0, Vector3::new(0.0, 0.0, 10000.0));
        sc_state.frame = target_frame;

        let footprint = instrument
            .footprint(sc_att, sc_state, EulerParameter::identity(0, 10), 10)
            .unwrap();

        // ASSERT
        assert_eq!(
            footprint.len(),
            0,
            "Should return empty footprint when looking away"
        );
    }

    #[test]
    fn test_display_on_one_line() {
        let mut instrument = Instrument {
            q_to_i: EulerParameter::identity(-1, -2),
            offset_i_km: Vector3::zeros(),
            fov: FovShape::Conical {
                half_angle_deg: 5.0,
            },
        };
        assert_eq!(
            format!("{instrument}"),
            "FOV of Conical { half_angle_deg: 5.0 }\tRotation: Euler Parameter -1 -> -2 = \
             [w = 1.000000, 0.000000, 0.000000, 0.000000]"
        );

        instrument.offset_i_km = Vector3::new(1e-3, 2e-3, -5e-4);
        assert!(
            format!("{instrument}").ends_with("\tTranslation: [1.000000, 2.000000, -0.500000] m")
        );
    }

    #[test]
    fn test_transform_state_transport_theorem() {
        use crate::math::rotation::{DCM, r3_dot};
        use core::f64::consts::FRAC_PI_2;

        // 1. Analytical check: Body rotated 90 deg about +Z relative to Inertial.
        //    Body +X -> Inertial +Y, Body +Y -> Inertial -X.
        //    Lever arm along Body +X (1 km) -> Inertial +Y.
        //    Spinning at +90 deg/s about +Z -> lever arm velocity is -pi/2 km/s along Inertial X.
        let lever_arm_b_km = Vector3::new(1.0, 0.0, 0.0);
        let instrument = Instrument {
            q_to_i: EulerParameter::about_y(FRAC_PI_2, 1, 2),
            offset_i_km: lever_arm_b_km,
            fov: FovShape::Conical {
                half_angle_deg: 5.0,
            },
        };

        let sc_state = CartesianState {
            epoch: Epoch::from_tdb_seconds(0.0),
            frame: Frame::from_orient_ssb(0),
            radius_km: Vector3::new(7000.0, 0.0, 0.0),
            velocity_km_s: Vector3::new(0.0, 7.5, 0.0),
        };
        let q_sc_to_b = EulerParameter::about_z(FRAC_PI_2, 0, 1);
        let omega_body_deg_s = Vector3::new(0.0, 0.0, 90.0);

        let (_, state_static) = instrument
            .transform_state(q_sc_to_b, sc_state, None)
            .unwrap();
        assert_eq!(state_static.velocity_km_s, sc_state.velocity_km_s);

        let (_, state_zero_rate) = instrument
            .transform_state(q_sc_to_b, sc_state, Some(Vector3::zeros()))
            .unwrap();
        assert_eq!(state_zero_rate.velocity_km_s, sc_state.velocity_km_s);

        let (_, state_spin) = instrument
            .transform_state(q_sc_to_b, sc_state, Some(omega_body_deg_s))
            .unwrap();
        let expected_vel_km_s = sc_state.velocity_km_s + Vector3::new(-FRAC_PI_2, 0.0, 0.0);
        assert!(
            (state_spin.velocity_km_s - expected_vel_km_s).norm() < 1e-12,
            "got {}, expected {}",
            state_spin.velocity_km_s,
            expected_vel_km_s
        );

        // 2. Cross-check against DCM::rot_mat_dt and DCM::angular_velocity_deg_s.
        let angle_rad = 0.7;
        let spin_rate_deg_s = 0.1_f64;
        let spin_rate_rad_s = spin_rate_deg_s.to_radians();
        let mut dcm_sc_to_b = DCM::r3(angle_rad, 0, 1);
        dcm_sc_to_b.rot_mat_dt = Some(r3_dot(angle_rad) * spin_rate_rad_s);

        let (_, state_from_dcm) = instrument
            .transform_state(
                dcm_sc_to_b.into(),
                sc_state,
                dcm_sc_to_b.angular_velocity_deg_s(),
            )
            .unwrap();
        let expected_dcm_vel_km_s =
            sc_state.velocity_km_s + dcm_sc_to_b.transpose().rot_mat_dt.unwrap() * lever_arm_b_km;
        assert!(
            (state_from_dcm.velocity_km_s - expected_dcm_vel_km_s).norm() < 1e-14,
            "got {}, expected {}",
            state_from_dcm.velocity_km_s,
            expected_dcm_vel_km_s
        );

        // 3. General 3D attitude + 3D angular velocity cross-checked against finite difference
        //    using Quaternion::derivative.
        let instrument_3d = Instrument {
            q_to_i: EulerParameter::about_y(0.4, 1, 2),
            offset_i_km: Vector3::new(0.002, -0.001, 0.003),
            fov: FovShape::Conical {
                half_angle_deg: 5.0,
            },
        };
        let q0 = (EulerParameter::about_z(0.5, 20, 1)
            * (EulerParameter::about_y(-0.3, 10, 20) * EulerParameter::about_x(0.8, 0, 10))
                .unwrap())
        .unwrap();
        let omega_3d_deg_s = Vector3::new(0.1, -0.25, 0.4);
        let omega_3d_rad_s = omega_3d_deg_s.map(f64::to_radians);

        let (_, state_3d) = instrument_3d
            .transform_state(q0, sc_state, Some(omega_3d_deg_s))
            .unwrap();

        let dt_s = 1e-5;
        let dq = q0.derivative(omega_3d_rad_s);
        let q_plus = EulerParameter::new(
            q0.w + dq.w * dt_s,
            q0.x + dq.x * dt_s,
            q0.y + dq.y * dt_s,
            q0.z + dq.z * dt_s,
            q0.from,
            q0.to,
        );
        let q_minus = EulerParameter::new(
            q0.w - dq.w * dt_s,
            q0.x - dq.x * dt_s,
            q0.y - dq.y * dt_s,
            q0.z - dq.z * dt_s,
            q0.from,
            q0.to,
        );
        let offset_vel_fd_km_s = (q_plus.conjugate() * instrument_3d.offset_i_km
            - q_minus.conjugate() * instrument_3d.offset_i_km)
            / (2.0 * dt_s);
        let vel_fd_km_s = sc_state.velocity_km_s + offset_vel_fd_km_s;

        assert!(
            (state_3d.velocity_km_s - vel_fd_km_s).norm() < 1e-12,
            "got {}, expected {}",
            state_3d.velocity_km_s,
            vel_fd_km_s
        );
    }
}
