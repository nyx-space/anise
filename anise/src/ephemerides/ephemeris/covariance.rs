/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use crate::math::Matrix6;
use core::fmt;
use nalgebra::SymmetricEigen;
use serde::{Deserialize, Serialize};

#[cfg(feature = "python")]
use pyo3::prelude::*;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "python", pyclass(from_py_object))]
#[cfg_attr(feature = "python", pyo3(module = "anise.astro"))]
#[cfg_attr(feature = "metaload", derive(serde_dhall::StaticType))]
/// Orbit-relative frames from the [SANA registry](https://sanaregistry.org/r/orbit_relative_reference_frames/).
///
/// Let R be the unit position, V the unit velocity, W the unit orbital normal,
/// E the unit ascending-node direction, and P the unit periapsis direction.
///
/// | Frame | X | Y | Z |
/// | --- | --- | --- | --- |
/// | RSW (RIC/RTN/RCN) | R | W × R | W |
/// | VNC | V | W | V × W |
/// | TNW | V | W × V | W |
/// | NTW | V × W | V | W |
/// | LVLH | W × R | −W | −R |
/// | EQW | E | W × E | W |
/// | PQW | P | W × P | W |
///
/// Bare names select rotating frames, except EQW and PQW, which are
/// quasi-inertial. Inertial variants omit the rotating-frame transport term.
/// Rotating variants use the existing two-body finite-difference derivative.
/// EQW is undefined for equatorial orbits; PQW is undefined for circular orbits.
/// OEM/OPM output retains legacy RTN and TNW tokens; RCN is an alias of RTN.
/// Sun-dependent NSW and topocentric SEZ are outside this orbit-only interface.
#[non_exhaustive]
pub enum LocalFrame {
    Inertial,
    #[serde(
        alias = "RSW",
        alias = "RTN",
        alias = "RSW_ROTATING",
        alias = "RIC_ROTATING",
        alias = "RTN_ROTATING"
    )]
    RIC,
    #[serde(alias = "VNC_ROTATING")]
    VNC,
    RCN,
    #[serde(alias = "TNW_ROTATING")]
    TNW,
    #[serde(rename = "NTW_ROTATING", alias = "NTW")]
    NTW,
    #[serde(rename = "LVLH_ROTATING", alias = "LVLH")]
    LVLH,
    #[serde(rename = "EQW_INERTIAL", alias = "EQW")]
    EQW,
    #[serde(rename = "PQW_INERTIAL", alias = "PQW")]
    PQW,
    #[serde(
        rename = "RSW_INERTIAL",
        alias = "RIC_INERTIAL",
        alias = "RTN_INERTIAL"
    )]
    RICInertial,
    #[serde(rename = "VNC_INERTIAL")]
    VNCInertial,
    #[serde(rename = "TNW_INERTIAL")]
    TNWInertial,
    #[serde(rename = "NTW_INERTIAL")]
    NTWInertial,
    #[serde(rename = "LVLH_INERTIAL")]
    LVLHInertial,
}

impl LocalFrame {
    /// Use legacy CCSDS tokens for existing equivalent rotating frames.
    pub(crate) fn ccsds_token(self) -> String {
        match self {
            Self::RIC | Self::RCN => "RTN".to_string(),
            Self::TNW => "TNW".to_string(),
            _ => self.to_string(),
        }
    }

    /// Whether a state transformation must include the rotating-axis transport term.
    pub fn is_rotating(self) -> bool {
        matches!(
            self,
            Self::RIC | Self::RCN | Self::VNC | Self::TNW | Self::NTW | Self::LVLH
        )
    }
}

impl fmt::Display for LocalFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Inertial => "INERTIAL",
            Self::RIC => "RSW_ROTATING",
            Self::RCN => "RCN",
            Self::VNC => "VNC_ROTATING",
            Self::TNW => "TNW_ROTATING",
            Self::NTW => "NTW_ROTATING",
            Self::LVLH => "LVLH_ROTATING",
            Self::EQW => "EQW_INERTIAL",
            Self::PQW => "PQW_INERTIAL",
            Self::RICInertial => "RSW_INERTIAL",
            Self::VNCInertial => "VNC_INERTIAL",
            Self::TNWInertial => "TNW_INERTIAL",
            Self::NTWInertial => "NTW_INERTIAL",
            Self::LVLHInertial => "LVLH_INERTIAL",
        })
    }
}

impl core::str::FromStr for LocalFrame {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_uppercase().as_str() {
            "INERTIAL" | "ICRF" | "ICRS" | "EME2000" | "J2000" => Ok(Self::Inertial),
            "RIC" | "RSW" | "RTN" | "RIC_ROTATING" | "RSW_ROTATING" | "RTN_ROTATING" => {
                Ok(Self::RIC)
            }
            "RCN" => Ok(Self::RCN),
            "VNC" | "VNC_ROTATING" => Ok(Self::VNC),
            "TNW" | "TNW_ROTATING" => Ok(Self::TNW),
            "NTW" | "NTW_ROTATING" => Ok(Self::NTW),
            "LVLH" | "LVLH_ROTATING" => Ok(Self::LVLH),
            "EQW" | "EQW_INERTIAL" => Ok(Self::EQW),
            "PQW" | "PQW_INERTIAL" => Ok(Self::PQW),
            "RIC_INERTIAL" | "RSW_INERTIAL" | "RTN_INERTIAL" => Ok(Self::RICInertial),
            "VNC_INERTIAL" => Ok(Self::VNCInertial),
            "TNW_INERTIAL" => Ok(Self::TNWInertial),
            "NTW_INERTIAL" => Ok(Self::NTWInertial),
            "LVLH_INERTIAL" => Ok(Self::LVLHInertial),
            _ => Err(format!("unsupported local frame `{value}`")),
        }
    }
}

#[cfg(feature = "python")]
#[pymethods]
impl LocalFrame {
    #[staticmethod]
    fn from_name(value: &str) -> PyResult<Self> {
        value
            .parse()
            .map_err(pyo3::exceptions::PyValueError::new_err)
    }

    fn __str__(&self) -> String {
        self.to_string()
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "python", pyclass(from_py_object))]
#[cfg_attr(feature = "python", pyo3(module = "anise.astro"))]
pub struct Covariance {
    pub matrix: Matrix6,
    pub local_frame: LocalFrame,
}

impl fmt::Display for Covariance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Covariance in {:?}", self.local_frame)?;
        write!(f, "{:.6}", self.matrix)
    }
}

/// Computes the Matrix Logarithm of a Symmetric Positive Definite matrix.
/// Returns None if the matrix is not positive definite (has eigenvalues <= 0).
fn matrix_log_spd(mat: Matrix6) -> Option<Matrix6> {
    // 1. Decompose P = Q * Lambda * Q^T
    //    nalgebra's SymmetricEigen is robust for this.
    let decomp = SymmetricEigen::new(mat);

    // 2. Check strict positive definiteness
    if decomp.eigenvalues.iter().any(|&e| e <= 0.0) {
        return None;
    }

    // 3. Take natural log of eigenvalues: log(Lambda)
    let log_eigenvalues = decomp.eigenvalues.map(|e| e.ln());

    // 4. Reconstruct: log(P) = Q * log(Lambda) * Q^T
    let log_diag = Matrix6::from_diagonal(&log_eigenvalues);

    // Note: Reconstitution is Q * D * Q^T
    // In nalgebra, eigenvectors are stored in columns of decomp.eigenvectors
    Some(decomp.eigenvectors * log_diag * decomp.eigenvectors.transpose())
}

/// Interpolates between P0 and P1 at ratio alpha [0.0, 1.0].
/// The Log-Euclidan interpolation maps the covariances onto the manifold of symmetric matrices.
/// Then, it finds the path that links both matrices in that manifold, ensuring that the matrix remains symmetric.
/// Finally, it returns to the original base ensuring that the matrix is PSD.
pub(crate) fn interpolate_covar_log_euclidean(
    covar0: Matrix6,
    covar1: Matrix6,
    alpha: f64,
) -> Option<Matrix6> {
    let log_p0 = matrix_log_spd(covar0)?;
    let log_p1 = matrix_log_spd(covar1)?;

    // Linear interpolation in the tangent space (Lie Algebra)
    let log_interp = log_p0 * (1.0 - alpha) + log_p1 * alpha;

    // Map back using exp() - nalgebra might not have a native exp() for DMatrix
    // either, so we reuse the spectral method: exp(P) = Q * exp(Lambda) * Q^T
    matrix_exp_symmetric(log_interp)
}

fn matrix_exp_symmetric(mat: Matrix6) -> Option<Matrix6> {
    let decomp = SymmetricEigen::new(mat);
    let exp_eigenvalues = decomp.eigenvalues.map(|e| e.exp());
    let exp_diag = Matrix6::from_diagonal(&exp_eigenvalues);
    Some(decomp.eigenvectors * exp_diag * decomp.eigenvectors.transpose())
}

#[cfg(all(test, feature = "metaload"))]
mod tests {
    use super::*;

    #[test]
    fn test_local_frame_dhall() {
        let ric = LocalFrame::RIC;
        let serialized = serde_dhall::serialize(&ric)
            .static_type_annotation()
            .to_string()
            .unwrap();
        let deserialized: LocalFrame = serde_dhall::from_str(&serialized).parse().unwrap();
        assert_eq!(deserialized, ric);
    }
}
