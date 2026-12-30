/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use pyo3::prelude::*;

use crate::math::cartesian::CartesianState;
use crate::math::rotation::EulerParameter;

use super::{FovShape, Instrument};
use nalgebra::Vector3;
use ndarray::Array1;
use numpy::{PyArray1, PyReadonlyArray1};
use pyo3::exceptions::PyValueError;

fn to_numpy_array<'py>(v: Vector3<f64>, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
    let data: Vec<f64> = v.transpose().iter().copied().collect();

    let arr = Array1::from_shape_vec((3,), data).expect("Vector3 always has exactly 3 elements");

    PyArray1::<f64>::from_owned_array(py, arr)
}

// Helper to safely convert numpy array to Vector3
fn to_vec3<'py>(arr: PyReadonlyArray1<'py, f64>, name: &str) -> PyResult<Vector3<f64>> {
    let view = arr.as_array();
    if view.len() != 3 {
        return Err(PyValueError::new_err(format!(
            "{} must be a length-3 vector, got length {}",
            name,
            view.len()
        )));
    }
    // This is safe because we checked the length
    Ok(Vector3::new(view[0], view[1], view[2]))
}

#[pymethods]
impl Instrument {
    #[new]
    fn py_new<'py>(
        q_to_i: EulerParameter,
        offset: PyReadonlyArray1<'py, f64>,
        fov: FovShape,
    ) -> PyResult<Instrument> {
        let translation = to_vec3(offset, "mounting_translation")?;

        Ok(Self {
            q_to_i,
            offset_i_km: translation,
            fov,
        })
    }

    /// Computes the state (orientation + Cartesian state) of the instrument
    /// at a specific instant, given the spacecraft's state.
    ///
    /// WARNING: Transport theorem is only applied if `omega_body_deg_s` is provided.
    /// It must be the angular velocity of the spacecraft body frame relative to the `sc_state` frame in body axes in deg/s.
    ///
    /// NOTE: This call will return an error if the reference frames are not adequate.
    /// Example:
    /// - If the mounting quaternion (`q_to_i`) "from" frame does not match `q_sc_to_b` "to" frame ID.
    ///
    /// :type q_sc_to_b: Quaternion
    /// :type sc_state: Orbit
    /// :type omega_body_deg_s: numpy.array, optional
    /// :rtype: tuple[Quaternion, Orbit]
    #[pyo3(name = "transform_state", signature = (q_sc_to_b, sc_state, omega_body_deg_s = None))]
    fn py_transform_state<'py>(
        &self,
        q_sc_to_b: EulerParameter,
        sc_state: CartesianState,
        omega_body_deg_s: Option<PyReadonlyArray1<'py, f64>>,
    ) -> PyResult<(EulerParameter, CartesianState)> {
        let omega_body_deg_s = omega_body_deg_s
            .map(|arr| to_vec3(arr, "omega_body_deg_s"))
            .transpose()?;

        self.transform_state(q_sc_to_b, sc_state, omega_body_deg_s)
            .map_err(Into::into)
    }

    // getters
    /// :rtype: FovShape
    #[getter]
    fn get_fov(&self) -> FovShape {
        self.fov
    }
    /// :rtype: Quaternion
    #[getter]
    fn get_q_to_i(&self) -> EulerParameter {
        self.q_to_i
    }
    /// :rtype: np.array
    #[getter]
    fn get_offset_i_km<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        to_numpy_array(self.offset_i_km, py)
    }
    // setters

    /// :type offset_i_km: numpy.array
    #[setter]
    fn set_offset_i_km<'py>(&mut self, offset_i_km: PyReadonlyArray1<'py, f64>) -> PyResult<()> {
        self.offset_i_km = to_vec3(offset_i_km, "mounting_translation")?;
        Ok(())
    }

    /// :type q_to_i: Quaternion
    #[setter]
    fn set_q_to_i(&mut self, q_to_i: EulerParameter) {
        self.q_to_i = q_to_i;
    }

    /// :type fov: FovShape
    #[setter]
    fn set_fov(&mut self, fov: FovShape) {
        self.fov = fov;
    }

    fn __str__(&self) -> String {
        format!("{self}")
    }

    fn __repr__(&self) -> String {
        format!("{self} (@{self:p})")
    }
}
