/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use hifitime::Epoch;
use serde::{Deserialize, Serialize};
use snafu::ResultExt;
use std::fmt;

use crate::{
    almanac::Almanac,
    analysis::{AlmanacStateSpecSnafu, AnalysisError},
    astro::Aberration,
    constants::celestial_objects::celestial_name_from_id,
    math::{Matrix3, cartesian::CartesianState, rotation::DCM},
    prelude::Frame,
};

#[cfg(feature = "python")]
use pyo3::prelude::*;

pub use super::DcmExpr;
use super::VectorExpr;

/// FrameSpec allows defining a frame that can be computed from another set of loaded frames, which include a center.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub enum FrameSpec {
    Loaded(Frame),
    Manual {
        name: String,
        defn: Box<OrthogonalFrame>,
    },
}

impl fmt::Display for FrameSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loaded(frame) => write!(f, "{frame:x}"),
            Self::Manual { name, defn: _ } => write!(f, "{name}"),
        }
    }
}

// Defines how to build an orthogonal frame from custom vector expressions
//
// WARNING: Building such a frame does NOT normalize the vectors, you must use the Unit vector expression
// to build an orthonormal frame.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub enum OrthogonalFrame {
    XY { x: VectorExpr, y: VectorExpr },
    XZ { x: VectorExpr, z: VectorExpr },
    YZ { y: VectorExpr, z: VectorExpr },
}

impl fmt::Display for OrthogonalFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::XY { x, y } => write!(f, "frame XY {x} x {y}"),
            Self::XZ { x, z } => write!(f, "frame XZ {x} x {z}"),
            Self::YZ { y, z } => write!(f, "frame YZ {y} x {z}"),
        }
    }
}

impl OrthogonalFrame {
    /// Orthogonal frames do not set the time derivative of the DCM
    pub fn evaluate(&self, epoch: Epoch, almanac: &Almanac) -> Result<DCM, AnalysisError> {
        let (x, y, z) = match self {
            Self::XY { x, y } => {
                let x_vec = x.evaluate(epoch, almanac)?;
                let y_vec = y.evaluate(epoch, almanac)?;

                let z_vec = x_vec.cross(&y_vec);

                (x_vec, y_vec, z_vec)
            }
            Self::XZ { x, z } => {
                let x_vec = x.evaluate(epoch, almanac)?;
                let z_vec = z.evaluate(epoch, almanac)?;

                let y_vec = z_vec.cross(&x_vec);

                (x_vec, y_vec, z_vec)
            }
            Self::YZ { y, z } => {
                let y_vec = y.evaluate(epoch, almanac)?;
                let z_vec = z.evaluate(epoch, almanac)?;

                let x_vec = y_vec.cross(&z_vec);

                (x_vec, y_vec, z_vec)
            }
        };

        let rot_mat = Matrix3::new(x[0], x[1], x[2], y[0], y[1], y[2], z[0], z[1], z[2]);

        Ok(DCM {
            rot_mat,
            rot_mat_dt: None,
            from: -1,
            to: -2,
        })
    }
}

/// Plane selector, sets the missing component of the rotated vector to zero.
/// For example, Plane::YZ zeroes the X component of the vector once it is in the frame.
#[cfg_attr(feature = "python", pyclass(from_py_object))]
#[cfg_attr(feature = "python", pyo3(module = "anise.analysis"))]
#[derive(Copy, Clone, Debug, PartialEq, Deserialize, Serialize)]
pub enum Plane {
    XY,
    XZ,
    YZ,
}

impl Plane {
    pub fn mask(self) -> Matrix3 {
        match self {
            Self::XY => Matrix3::new(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0),
            Self::XZ => Matrix3::new(1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0),
            Self::YZ => Matrix3::new(0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0),
        }
    }
}

/// StateSpec allows defining a state from the target to the observer
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StateSpec {
    pub target_id: i32,
    pub observer_frame: FrameSpec,
    pub ab_corr: Option<Aberration>,
}

impl fmt::Display for StateSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body_name = match celestial_name_from_id(self.target_id) {
            Some(name) => name.to_string(),
            None => format!("body {}", self.target_id),
        };
        write!(f, "{} seen from {}", body_name, self.observer_frame)
    }
}

impl StateSpec {
    /// Export this State Specification to S-Expression / LISP syntax
    pub fn to_s_expr(&self) -> Result<String, serde_lexpr::Error> {
        Ok(serde_lexpr::to_value(self)?.to_string())
    }

    /// Load this State Specification from an S-Expression / LISP syntax
    pub fn from_s_expr(expr: &str) -> Result<Self, serde_lexpr::Error> {
        serde_lexpr::from_str(expr)
    }
}

impl StateSpecTrait for StateSpec {
    /// Evaluates this state specification at the provided epoch.
    fn evaluate(&self, epoch: Epoch, almanac: &Almanac) -> Result<CartesianState, AnalysisError> {
        if let FrameSpec::Loaded(observer_frame) = self.observer_frame {
            almanac
                .state_of(self.target_id, observer_frame, epoch, self.ab_corr)
                .context(AlmanacStateSpecSnafu {
                    spec: Box::new(self.clone()),
                    epoch,
                })
        } else {
            Err(AnalysisError::YetUnimplemented {
                err: "custom frames in not yet supported",
            })
        }
    }

    /// Evaluates this state specification geometrically (without aberration correction).
    /// Used by light-time solvers (such as Picard iteration) that apply aberration along the link.
    fn evaluate_geometric(
        &self,
        epoch: Epoch,
        almanac: &Almanac,
    ) -> Result<CartesianState, AnalysisError> {
        if let FrameSpec::Loaded(observer_frame) = self.observer_frame {
            almanac
                .state_of(self.target_id, observer_frame, epoch, None)
                .context(AlmanacStateSpecSnafu {
                    spec: Box::new(self.clone()),
                    epoch,
                })
        } else {
            Err(AnalysisError::YetUnimplemented {
                err: "custom frames in not yet supported",
            })
        }
    }

    fn ab_corr(&self) -> Option<Aberration> {
        self.ab_corr
    }
}

pub trait StateSpecTrait: Clone + core::fmt::Debug + core::fmt::Display + Sync {
    /// Evaluates this state specification at the provided epoch, returning a cartesian state
    fn evaluate(&self, epoch: Epoch, almanac: &Almanac) -> Result<CartesianState, AnalysisError>;

    /// Evaluates this state specification geometrically (without aberration correction).
    /// Implementors whose `evaluate` already returns geometric states (e.g. propagated trajectories)
    /// can rely on the default implementation.
    fn evaluate_geometric(
        &self,
        epoch: Epoch,
        almanac: &Almanac,
    ) -> Result<CartesianState, AnalysisError> {
        self.evaluate(epoch, almanac)
    }

    /// Returns the aberration correction, if set.
    fn ab_corr(&self) -> Option<Aberration>;
}

#[cfg(test)]
mod ut_orthogonal_frame {
    use super::{OrthogonalFrame, VectorExpr};
    use crate::math::Vector3;
    use crate::prelude::{Almanac, Epoch};

    fn fixed(x: f64, y: f64, z: f64) -> VectorExpr {
        VectorExpr::Fixed { x, y, z }
    }

    /// The DCM built from an orthogonal frame must be a rotation, i.e. an orthonormal
    /// right-handed basis, for each of the three ways of defining that frame.
    #[test]
    fn all_definitions_are_right_handed() {
        let almanac = Almanac::default();
        let epoch = Epoch::from_tdb_seconds(0.0);

        let x = fixed(1.0, 0.0, 0.0);
        let y = fixed(0.0, 1.0, 0.0);
        let z = fixed(0.0, 0.0, 1.0);

        let xy = OrthogonalFrame::XY {
            x: x.clone(),
            y: y.clone(),
        }
        .evaluate(epoch, &almanac)
        .unwrap();
        assert!(xy.is_valid(1e-12, 1e-12), "XY is not a rotation: {xy}");
        assert_eq!(xy.rot_mat.row(2).transpose(), Vector3::new(0.0, 0.0, 1.0));

        let xz = OrthogonalFrame::XZ {
            x: x.clone(),
            z: z.clone(),
        }
        .evaluate(epoch, &almanac)
        .unwrap();
        assert!(xz.is_valid(1e-12, 1e-12), "XZ is not a rotation: {xz}");
        assert_eq!(xz.rot_mat.row(1).transpose(), Vector3::new(0.0, 1.0, 0.0));

        let yz = OrthogonalFrame::YZ { y, z }
            .evaluate(epoch, &almanac)
            .unwrap();
        assert!(yz.is_valid(1e-12, 1e-12), "YZ is not a rotation: {yz}");
        assert_eq!(yz.rot_mat.row(0).transpose(), Vector3::new(1.0, 0.0, 0.0));
    }
}
