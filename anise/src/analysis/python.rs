/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */
use hifitime::{Duration, Epoch, TimeSeries};
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::types::PyType;
use std::collections::HashMap;

use crate::NaifId;
use crate::prelude::{Aberration, Almanac, Frame, Orbit};

pub use crate::analysis::elements::OrbitalElement;
use crate::analysis::specs::{OrthogonalFrame, Plane};
use crate::math::rotation::DCM;

use super::AnalysisError;
use super::event::{Event, EventArc, EventDetails, VisibilityArc};
use super::prelude::{ScalarExpr, VectorExpr};
use super::report::PyReportScalars;
use super::specs::{DcmExpr, FrameSpec, StateSpec, StateSpecTrait};

#[pymethods]
impl Almanac {
    /// Report a set of scalar expressions, optionally with aliases, at a fixed time step defined in the TimeSeries.
    ///
    /// :type report: ReportScalars
    /// :type time_series: TimeSeries
    /// :rtype: dict[str, dict[str, float]]
    #[pyo3(name = "report_scalars")]
    pub fn py_report_scalars(
        &self,
        py: Python,
        report: &PyReportScalars,
        time_series: TimeSeries,
    ) -> Result<HashMap<String, HashMap<String, f64>>, AnalysisError> {
        let data = py.detach(|| self.report_scalars(&report.inner, time_series));
        // Modify the values to set errors to NaN
        let mut rslt = HashMap::new();
        for (k, v) in data {
            let mut data_epoch_ok = HashMap::new();
            for (col, value) in v? {
                data_epoch_ok.insert(col, value.unwrap_or(f64::NAN));
            }
            rslt.insert(k.to_isoformat(), data_epoch_ok);
        }

        Ok(rslt)
    }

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
    /// :type state_spec: StateSpec
    /// :type event: Event
    /// :type start_epoch: Epoch
    /// :type end_epoch: Epoch
    /// :rtype: list[EventDetails]
    #[pyo3(name = "report_events", signature=(state_spec, event, start_epoch, end_epoch))]
    #[allow(clippy::identity_op)]
    fn py_report_events(
        &self,
        py: Python,
        state_spec: PyStateSpec,
        event: &Event,
        start_epoch: Epoch,
        end_epoch: Epoch,
    ) -> Result<Vec<EventDetails>, AnalysisError> {
        py.detach(|| {
            self.report_events(&StateSpec::from(state_spec), event, start_epoch, end_epoch)
        })
    }

    /// Report the rising and falling edges/states where the event arc happens.
    ///
    /// For example, for a scalar expression less than X, this will report all of the times when the expression falls below X and rises above X.
    /// This method uses the report_events function under the hood.
    ///
    /// :type state_spec: StateSpec
    /// :type event: Event
    /// :type start_epoch: Epoch
    /// :type end_epoch: Epoch
    /// :rtype: list[EventArc]
    #[pyo3(name = "report_event_arcs")]
    fn py_report_event_arcs(
        &self,
        py: Python,
        state_spec: PyStateSpec,
        event: &Event,
        start_epoch: Epoch,
        end_epoch: Epoch,
    ) -> Result<Vec<EventArc>, AnalysisError> {
        py.detach(|| {
            self.report_event_arcs(&StateSpec::from(state_spec), event, start_epoch, end_epoch)
        })
    }

    /// Report the list of visibility arcs for the desired location ID.
    ///
    /// :type state_spec: StateSpec
    /// :type location_id: int
    /// :type start_epoch: Epoch
    /// :type end_epoch: Epoch
    /// :type sample_rate: Duration
    /// :type obstructing_body: Frame, optional
    /// :rtype: list[VisibilityArc]
    #[pyo3(name = "report_visibility_arcs", signature=(state_spec, location_id, start_epoch, end_epoch, sample_rate, obstructing_body=None))]
    #[allow(clippy::too_many_arguments)]
    fn py_report_visibility_arcs(
        &self,
        py: Python,
        state_spec: PyStateSpec,
        location_id: i32,
        start_epoch: Epoch,
        end_epoch: Epoch,
        sample_rate: Duration,
        obstructing_body: Option<Frame>,
    ) -> Result<Vec<VisibilityArc>, AnalysisError> {
        py.detach(|| {
            self.report_visibility_arcs(
                &StateSpec::from(state_spec),
                location_id,
                start_epoch,
                end_epoch,
                sample_rate,
                obstructing_body,
            )
        })
    }
}

/// ScalarExpr defines a scalar computation from a (set of) vector expression(s).
#[pyclass(from_py_object)]
#[pyo3(module = "anise.analysis", name = "ScalarExpr", get_all, set_all)]
pub enum PyScalarExpr {
    /// :type _0: float
    Constant(f64),
    /// Mean radius of the provided body, must be loaded in the almanac
    /// :type celestial_object: int
    MeanEquatorialRadius {
        celestial_object: i32,
    },
    /// :type celestial_object: int
    SemiMajorEquatorialRadius {
        celestial_object: i32,
    },
    /// :type celestial_object: int
    SemiMinorEquatorialRadius {
        celestial_object: i32,
    },
    /// :type celestial_object: int
    PolarRadius {
        celestial_object: i32,
    },
    /// :type celestial_object: int
    Flattening {
        celestial_object: i32,
    },
    /// :type celestial_object: int
    GravParam {
        celestial_object: i32,
    },
    /// :type _0: ScalarExpr
    Abs(Py<PyScalarExpr>),
    /// :type a: ScalarExpr
    /// :type b: ScalarExpr
    Add {
        a: Py<PyScalarExpr>,
        b: Py<PyScalarExpr>,
    },
    /// :type a: ScalarExpr
    /// :type b: ScalarExpr
    Mul {
        a: Py<PyScalarExpr>,
        b: Py<PyScalarExpr>,
    },
    /// :type _0: ScalarExpr
    Negate(Py<PyScalarExpr>),
    /// :type _0: ScalarExpr
    Invert(Py<PyScalarExpr>),
    /// :type _0: ScalarExpr
    Sqrt(Py<PyScalarExpr>),
    /// :type scalar: ScalarExpr
    /// :type n: int
    Powi {
        scalar: Py<PyScalarExpr>,
        n: i32,
    },
    /// :type scalar: ScalarExpr
    /// :type n: float
    Powf {
        scalar: Py<PyScalarExpr>,
        n: f64,
    },
    /// :type _0: ScalarExpr
    Cos(Py<PyScalarExpr>),
    /// :type _0: ScalarExpr
    Sin(Py<PyScalarExpr>),
    /// :type _0: ScalarExpr
    Tan(Py<PyScalarExpr>),
    /// Compute the arccos, returned in degrees
    /// :type _0: ScalarExpr
    Acos(Py<PyScalarExpr>),
    /// Compute the arcsin, returned in degrees
    /// :type _0: ScalarExpr
    Asin(Py<PyScalarExpr>),
    /// Compute the arctan2 (i.e. arctan with quadrant check), returned in degrees
    /// :type y: ScalarExpr
    /// :type x: ScalarExpr
    Atan2 {
        y: Py<PyScalarExpr>,
        x: Py<PyScalarExpr>,
    },
    /// Computes v % m
    /// :type v: ScalarExpr
    /// :type m: ScalarExpr
    Modulo {
        v: Py<PyScalarExpr>,
        m: Py<PyScalarExpr>,
    },
    /// :type _0: VectorExpr
    Norm(Py<PyVectorExpr>),
    /// :type _0: VectorExpr
    NormSquared(Py<PyVectorExpr>),
    /// :type a: VectorExpr
    /// :type b: VectorExpr
    DotProduct {
        a: Py<PyVectorExpr>,
        b: Py<PyVectorExpr>,
    },
    /// Angle between two vectors, in degrees
    /// :type a: VectorExpr
    /// :type b: VectorExpr
    AngleBetween {
        a: Py<PyVectorExpr>,
        b: Py<PyVectorExpr>,
    },
    /// :type _0: VectorExpr
    VectorX(Py<PyVectorExpr>),
    /// :type _0: VectorExpr
    VectorY(Py<PyVectorExpr>),
    /// :type _0: VectorExpr
    VectorZ(Py<PyVectorExpr>),
    /// :type _0: OrbitalElement
    Element(OrbitalElement),
    /// Computes the eclipsing percentage due to the eclipsing frame. Aberration correction is that of the state spec.
    /// :type eclipsing_frame: Frame
    SolarEclipsePercentage {
        eclipsing_frame: Frame,
    },
    /// Computes the occultation percentage of the back_frame due to the front_frame. Aberration correction is that of the state spec.
    /// :type back_frame: Frame
    /// :type front_frame: Frame
    OccultationPercentage {
        back_frame: Frame,
        front_frame: Frame,
    },
    /// Computes the beta angle, in degrees. Aberration correction is that of the state spec.
    BetaAngle(),
    /// Compute the local solar time, in hours
    LocalSolarTime(),
    /// Compute the apparent (local) solar time in the observer frame, in hours
    /// :type obs_frame: Frame
    ApparentSolarTime {
        obs_frame: Frame,
    },
    /// Computes the local time of the ascending node, in hours
    LocalTimeAscNode(),
    /// Computes the local time of the descending node, in hours
    LocalTimeDescNode(),
    /// Computes the Sun angle where observer_id is the ID of the spacecraft for example.
    /// If the frame of the state spec is in an Earth frame, then this computes the Sun Probe Earth angle.
    /// Refer to the sun_angle_deg function for detailed documentation.
    /// :type observer_id: int
    SunAngle {
        observer_id: NaifId,
    },
    /// :type location_id: int
    /// :type obstructing_body: Frame | None
    AzimuthFromLocation {
        location_id: i32,
        obstructing_body: Option<Frame>,
    },
    /// :type location_id: int
    /// :type obstructing_body: Frame | None
    ElevationFromLocation {
        location_id: i32,
        obstructing_body: Option<Frame>,
    },
    /// :type location_id: int
    /// :type obstructing_body: Frame | None
    RangeFromLocation {
        location_id: i32,
        obstructing_body: Option<Frame>,
    },
    /// :type location_id: int
    /// :type obstructing_body: Frame | None
    RangeRateFromLocation {
        location_id: i32,
        obstructing_body: Option<Frame>,
    },
    /// :type location_id: int
    /// :type obstructing_body: Frame | None
    LightTimeFromLocation {
        location_id: i32,
        obstructing_body: Option<Frame>,
    },
    /// :type _0: StateSpec
    RicDiff(PyStateSpec),
    /// FovMargin requires the spacecraft frame in sc_observer_frame and the StateSpec **must** be the target location on target obdy (e.g. IAU Moon).
    /// :type instrument_id: int
    /// :type sc_dcm_to_body: DcmExpr
    /// :type target: StateSpec
    FovMargin {
        instrument_id: i32,
        sc_dcm_to_body: Py<PyDcmExpr>,
        target: PyStateSpec,
    },
    /// :type instrument_id: int
    /// :type sc_dcm_to_body: DcmExpr
    /// :type location_id: int
    FovMarginToLocation {
        instrument_id: i32,
        sc_dcm_to_body: Py<PyDcmExpr>,
        location_id: i32,
    },
}

impl Clone for PyScalarExpr {
    fn clone(&self) -> Self {
        Python::attach(|py| -> PyScalarExpr {
            match self {
                Self::Constant(c) => Self::Constant(*c),
                Self::MeanEquatorialRadius { celestial_object } => Self::MeanEquatorialRadius {
                    celestial_object: *celestial_object,
                },
                Self::SemiMajorEquatorialRadius { celestial_object } => {
                    Self::SemiMajorEquatorialRadius {
                        celestial_object: *celestial_object,
                    }
                }
                Self::SemiMinorEquatorialRadius { celestial_object } => {
                    Self::SemiMinorEquatorialRadius {
                        celestial_object: *celestial_object,
                    }
                }
                Self::PolarRadius { celestial_object } => Self::PolarRadius {
                    celestial_object: *celestial_object,
                },
                Self::Flattening { celestial_object } => Self::Flattening {
                    celestial_object: *celestial_object,
                },
                Self::GravParam { celestial_object } => Self::GravParam {
                    celestial_object: *celestial_object,
                },
                Self::Abs(v) => Self::Abs(v.clone_ref(py)),
                Self::Add { a, b } => Self::Add {
                    a: a.clone_ref(py),
                    b: b.clone_ref(py),
                },
                Self::Mul { a, b } => Self::Mul {
                    a: a.clone_ref(py),
                    b: b.clone_ref(py),
                },
                Self::Negate(s) => Self::Negate(s.clone_ref(py)),
                Self::Invert(s) => Self::Invert(s.clone_ref(py)),
                Self::Sqrt(s) => Self::Sqrt(s.clone_ref(py)),
                Self::Powi { scalar, n } => Self::Powi {
                    scalar: scalar.clone_ref(py),
                    n: *n,
                },
                Self::Powf { scalar, n } => Self::Powf {
                    scalar: scalar.clone_ref(py),
                    n: *n,
                },
                Self::Cos(s) => Self::Cos(s.clone_ref(py)),
                Self::Sin(s) => Self::Sin(s.clone_ref(py)),
                Self::Tan(s) => Self::Tan(s.clone_ref(py)),
                Self::Acos(s) => Self::Acos(s.clone_ref(py)),
                Self::Asin(s) => Self::Asin(s.clone_ref(py)),
                Self::Atan2 { y, x } => Self::Atan2 {
                    y: y.clone_ref(py),
                    x: x.clone_ref(py),
                },
                Self::Modulo { v, m } => Self::Modulo {
                    v: v.clone_ref(py),
                    m: m.clone_ref(py),
                },
                Self::Norm(v) => Self::Norm(v.clone_ref(py)),
                Self::NormSquared(v) => Self::NormSquared(v.clone_ref(py)),
                Self::DotProduct { a, b } => Self::DotProduct {
                    a: a.clone_ref(py),
                    b: b.clone_ref(py),
                },
                Self::AngleBetween { a, b } => Self::AngleBetween {
                    a: a.clone_ref(py),
                    b: b.clone_ref(py),
                },
                Self::VectorX(v) => Self::VectorX(v.clone_ref(py)),
                Self::VectorY(v) => Self::VectorY(v.clone_ref(py)),
                Self::VectorZ(v) => Self::VectorZ(v.clone_ref(py)),
                Self::Element(e) => Self::Element(*e),
                Self::SolarEclipsePercentage { eclipsing_frame } => Self::SolarEclipsePercentage {
                    eclipsing_frame: *eclipsing_frame,
                },
                Self::OccultationPercentage {
                    back_frame,
                    front_frame,
                } => Self::OccultationPercentage {
                    back_frame: *back_frame,
                    front_frame: *front_frame,
                },
                Self::BetaAngle() => Self::BetaAngle(),
                Self::LocalSolarTime() => Self::LocalSolarTime(),
                Self::ApparentSolarTime { obs_frame } => Self::ApparentSolarTime {
                    obs_frame: *obs_frame,
                },
                Self::LocalTimeAscNode() => Self::LocalTimeAscNode(),
                Self::LocalTimeDescNode() => Self::LocalTimeDescNode(),
                Self::SunAngle { observer_id } => Self::SunAngle {
                    observer_id: *observer_id,
                },
                Self::AzimuthFromLocation {
                    location_id,
                    obstructing_body,
                } => Self::AzimuthFromLocation {
                    location_id: *location_id,
                    obstructing_body: *obstructing_body,
                },
                Self::ElevationFromLocation {
                    location_id,
                    obstructing_body,
                } => Self::ElevationFromLocation {
                    location_id: *location_id,
                    obstructing_body: *obstructing_body,
                },
                Self::RangeFromLocation {
                    location_id,
                    obstructing_body,
                } => Self::RangeFromLocation {
                    location_id: *location_id,
                    obstructing_body: *obstructing_body,
                },
                Self::RangeRateFromLocation {
                    location_id,
                    obstructing_body,
                } => Self::RangeRateFromLocation {
                    location_id: *location_id,
                    obstructing_body: *obstructing_body,
                },
                Self::LightTimeFromLocation {
                    location_id,
                    obstructing_body,
                } => Self::LightTimeFromLocation {
                    location_id: *location_id,
                    obstructing_body: *obstructing_body,
                },
                Self::RicDiff(s) => Self::RicDiff(s.clone()),
                Self::FovMargin {
                    instrument_id,
                    sc_dcm_to_body,
                    target,
                } => Self::FovMargin {
                    instrument_id: *instrument_id,
                    sc_dcm_to_body: sc_dcm_to_body.clone_ref(py),
                    target: target.clone(),
                },
                Self::FovMarginToLocation {
                    instrument_id,
                    sc_dcm_to_body,
                    location_id,
                } => Self::FovMarginToLocation {
                    instrument_id: *instrument_id,
                    sc_dcm_to_body: sc_dcm_to_body.clone_ref(py),
                    location_id: *location_id,
                },
            }
        })
    }
}

#[pymethods]
impl PyScalarExpr {
    /// Compute this ScalarExpr for the provided Orbit
    ///
    /// :type orbit: Orbit
    /// :type almanac: Almanac
    /// :type ab_corr: Aberration, optional
    /// :rtype:float
    #[pyo3(signature=(orbit, almanac, ab_corr=None))]
    fn evaluate(
        &self,
        orbit: Orbit,
        almanac: &Almanac,
        ab_corr: Option<Aberration>,
    ) -> Result<f64, PyErr> {
        let py_scalar = self.clone();
        let scalar = ScalarExpr::from(py_scalar);

        scalar
            .evaluate(orbit, ab_corr, almanac)
            .map_err(|e| PyException::new_err(e.to_string()))
    }

    /// Convert the S-Expression to a ScalarExpr
    /// :type expr: str
    /// :rtype: ScalarExpr
    #[classmethod]
    fn from_s_expr(_cls: Bound<'_, PyType>, expr: &str) -> Result<Self, PyErr> {
        let scalar =
            ScalarExpr::from_s_expr(expr).map_err(|e| PyException::new_err(e.to_string()))?;

        scalar.try_into()
    }

    /// Converts this ScalarExpr to its S-Expression
    /// :rtype: str
    fn to_s_expr(&self) -> Result<String, PyErr> {
        let scalar = ScalarExpr::from(self.clone());

        scalar
            .to_s_expr()
            .map_err(|e| PyException::new_err(e.to_string()))
    }
}

#[pyclass(from_py_object)]
#[pyo3(module = "anise.analysis", name = "VectorExpr", get_all, set_all)]
pub enum PyVectorExpr {
    /// Vector with unspecified units, for arbitrary computations
    /// :type x: float
    /// :type y: float
    /// :type z: float
    Fixed {
        x: f64,
        y: f64,
        z: f64,
    },
    /// Radius/position vector of this state specification
    /// :type _0: StateSpec
    Radius(Py<PyStateSpec>),
    /// Velocity vector of this state specification
    /// :type _0: StateSpec
    Velocity(Py<PyStateSpec>),
    /// Orbital moment (H) vector of this state specification
    /// :type _0: StateSpec
    OrbitalMomentum(Py<PyStateSpec>),
    /// Eccentricity vector of this state specification
    /// :type _0: StateSpec
    EccentricityVector(Py<PyStateSpec>),
    /// Cross product between two vector expression
    /// :type a: VectorExpr
    /// :type b: VectorExpr
    CrossProduct {
        a: Py<PyVectorExpr>,
        b: Py<PyVectorExpr>,
    },
    /// Unit vector of this vector expression, returns zero vector if norm less than 1e-12
    /// :type _0: VectorExpr
    Unit(Py<PyVectorExpr>),
    /// :type a: VectorExpr
    /// :type b: VectorExpr
    Add {
        a: Py<PyVectorExpr>,
        b: Py<PyVectorExpr>,
    },
    /// Negate a vector.
    /// :type _0: VectorExpr
    Negate(Py<PyVectorExpr>),
    /// Vector projection of a onto b
    /// :type a: VectorExpr
    /// :type b: VectorExpr
    VecProjection {
        a: Py<PyVectorExpr>,
        b: Py<PyVectorExpr>,
    },
    // This should be as simple as multiplying the input VectorExpr by the DCM.
    // I think it makes sense to have trivial rotations like VNC, RIC, RCN available in the frame spec.
    // The test should consist in checking that we can rebuild the VNC frame and project the Sun Earth vector onto
    // the VNC frame of that same Sun Earth orbit, returning the X, Y, or Z component.
    // Projection should allow XY, XZ, YZ which determines the components to account for.
    /// Multiplies the DCM of thr frame with this vector, thereby rotating it into the provided orthogonal frame, optionally projecting onto the plan, optionally projecting onto the plane
    /// :type v: VectorExpr
    /// :type frame: OrthogonalFrame
    /// :type plane: Plane | None
    Project {
        v: Py<PyVectorExpr>,
        frame: Py<PyOrthogonalFrame>,
        plane: Option<Plane>,
    },
    /// :type v: VectorExpr
    /// :type dcm: DcmExpr
    Rotate {
        v: Py<PyVectorExpr>,
        dcm: Py<PyDcmExpr>,
    },
}

impl Clone for PyVectorExpr {
    fn clone(&self) -> Self {
        // We must acquire the GIL to safely clone the Py<T> references.
        Python::attach(|py| -> PyVectorExpr {
            match self {
                Self::Fixed { x, y, z } => Self::Fixed {
                    x: *x,
                    y: *y,
                    z: *z,
                },
                Self::Radius(s) => Self::Radius(s.clone_ref(py)),
                Self::Velocity(s) => Self::Velocity(s.clone_ref(py)),
                Self::OrbitalMomentum(s) => Self::OrbitalMomentum(s.clone_ref(py)),
                Self::EccentricityVector(s) => Self::EccentricityVector(s.clone_ref(py)),
                Self::CrossProduct { a, b } => Self::CrossProduct {
                    a: a.clone_ref(py),
                    b: b.clone_ref(py),
                },
                Self::Unit(v) => Self::Unit(v.clone_ref(py)),
                Self::Add { a, b } => Self::Add {
                    a: a.clone_ref(py),
                    b: b.clone_ref(py),
                },
                Self::Negate(v) => Self::Negate(v.clone_ref(py)),
                Self::VecProjection { a, b } => Self::VecProjection {
                    a: a.clone_ref(py),
                    b: b.clone_ref(py),
                },
                Self::Project { v, frame, plane } => Self::Project {
                    v: v.clone_ref(py),
                    frame: frame.clone_ref(py),
                    plane: *plane,
                },
                Self::Rotate { v, dcm } => Self::Rotate {
                    v: v.clone_ref(py),
                    dcm: dcm.clone_ref(py),
                },
            }
        })
    }
}
/// StateSpec allows defining a state from the target to the observer
///
/// :type target_id: int
/// :type observer_frame: FrameSpec
/// :type ab_corr: Aberration, optional
/// :rtype: None
#[derive(Clone)]
#[pyclass(from_py_object)]
#[pyo3(module = "anise.analysis", name = "StateSpec", get_all, set_all)]
pub struct PyStateSpec {
    /// :rtype: int
    pub target_id: NaifId,
    /// :rtype: FrameSpec
    pub observer_frame: PyFrameSpec,
    /// :rtype: Aberration | None
    pub ab_corr: Option<Aberration>,
}

#[pymethods]
impl PyStateSpec {
    #[new]
    #[pyo3(signature=(target_id, observer_frame, ab_corr=None))]
    fn new(target_id: NaifId, observer_frame: PyFrameSpec, ab_corr: Option<Aberration>) -> Self {
        Self {
            target_id,
            observer_frame,
            ab_corr,
        }
    }

    /// Convert the S-Expression to a StateSpec
    /// :type expr: str
    /// :rtype: StateSpec
    #[classmethod]
    fn from_s_expr(_cls: Bound<'_, PyType>, expr: &str) -> Result<Self, PyErr> {
        let spec = StateSpec::from_s_expr(expr).map_err(|e| PyException::new_err(e.to_string()))?;

        spec.try_into()
    }

    /// Converts this StateSpec to its S-Expression
    /// :rtype: str
    fn to_s_expr(&self) -> Result<String, PyErr> {
        let spec = StateSpec::from(self.clone());

        spec.to_s_expr()
            .map_err(|e| PyException::new_err(e.to_string()))
    }
    /// Evaluate the orbital element enum variant for the provided orbit
    /// :type epoch: Epoch
    /// :type almanac: Almanac
    /// :rtype: Orbit
    #[pyo3(name = "evaluate", signature=(epoch, almanac))]
    fn py_evaluate(&self, epoch: Epoch, almanac: &Almanac) -> Result<Orbit, PyErr> {
        let spec = StateSpec::from(self.clone());
        spec.evaluate(epoch, almanac)
            .map_err(|e| PyException::new_err(e.to_string()))
    }
    fn __eq__(&self, other: &Self) -> bool {
        let me = StateSpec::from(self.clone());
        let other = StateSpec::from(other.clone());
        me == other
    }
    fn __ne__(&self, other: &Self) -> bool {
        let me = StateSpec::from(self.clone());
        let other = StateSpec::from(other.clone());
        me != other
    }
}

/// FrameSpec allows defining a frame that can be computed from another set of loaded frames, which include a center.
#[pyclass(from_py_object)]
#[pyo3(module = "anise.analysis", name = "FrameSpec", get_all, set_all)]
pub enum PyFrameSpec {
    /// :type _0: Frame
    Loaded(Frame),
    /// :type name: str
    /// :type defn: OrthogonalFrame
    Manual {
        name: String,
        defn: Py<PyOrthogonalFrame>,
    },
}

impl Clone for PyFrameSpec {
    fn clone(&self) -> Self {
        Python::attach(|py| -> PyFrameSpec {
            match self {
                PyFrameSpec::Loaded(frame) => PyFrameSpec::Loaded(*frame),

                // For the Manual variant, we clone each field individually.
                PyFrameSpec::Manual { name, defn } => {
                    PyFrameSpec::Manual {
                        name: name.clone(),
                        // The clone_ref() method on Py<T> requires the GIL token (`py`),
                        // which we have here. This is the correct way to clone a Py<T>.
                        defn: defn.clone_ref(py),
                    }
                }
            }
        })
    }
}

// Defines how to build an orthogonal frame from custom vector expressions
//
// WARNING: Building such a frame does NOT normalize the vectors, you must use the Unit vector expression
// to build an orthonormal frame.
#[pyclass(from_py_object)]
#[pyo3(module = "anise.analysis", name = "OrthogonalFrame", get_all, set_all)]
pub enum PyOrthogonalFrame {
    /// :type x: VectorExpr
    /// :type y: VectorExpr
    XY {
        x: Py<PyVectorExpr>,
        y: Py<PyVectorExpr>,
    },
    /// :type x: VectorExpr
    /// :type z: VectorExpr
    XZ {
        x: Py<PyVectorExpr>,
        z: Py<PyVectorExpr>,
    },
    /// :type y: VectorExpr
    /// :type z: VectorExpr
    YZ {
        y: Py<PyVectorExpr>,
        z: Py<PyVectorExpr>,
    },
}

impl Clone for PyOrthogonalFrame {
    fn clone(&self) -> Self {
        Python::attach(|py| -> PyOrthogonalFrame {
            match self {
                Self::XY { x, y } => Self::XY {
                    x: x.clone_ref(py),
                    y: y.clone_ref(py),
                },
                Self::XZ { x, z } => Self::XZ {
                    x: x.clone_ref(py),
                    z: z.clone_ref(py),
                },
                Self::YZ { y, z } => Self::YZ {
                    z: z.clone_ref(py),
                    y: y.clone_ref(py),
                },
            }
        })
    }
}

#[pyclass(from_py_object)]
#[pyo3(module = "anise.analysis", name = "DcmExpr", get_all, set_all)]
pub enum PyDcmExpr {
    /// :type from_id: int
    /// :type to_id: int
    Identity {
        from_id: i32,
        to_id: i32,
    },
    /// :type angle_rad: float
    /// :type from_id: int
    /// :type to_id: int
    R1 {
        angle_rad: f64,
        from_id: i32,
        to_id: i32,
    },
    /// :type angle_rad: float
    /// :type from_id: int
    /// :type to_id: int
    R2 {
        angle_rad: f64,
        from_id: i32,
        to_id: i32,
    },
    /// :type angle_rad: float
    /// :type from_id: int
    /// :type to_id: int
    R3 {
        angle_rad: f64,
        from_id: i32,
        to_id: i32,
    },
    /// Builds a DCM from TRIAD/Align-Clock vectors
    /// :type primary_axis: VectorExpr
    /// :type primary_vec: VectorExpr
    /// :type secondary_axis: VectorExpr
    /// :type secondary_vec: VectorExpr
    /// :type from_id: int
    /// :type to_id: int
    Triad {
        primary_axis: Py<PyVectorExpr>,
        primary_vec: Py<PyVectorExpr>,
        secondary_axis: Py<PyVectorExpr>,
        secondary_vec: Py<PyVectorExpr>,
        from_id: i32,
        to_id: i32,
    },
    /// :type x: float
    /// :type y: float
    /// :type z: float
    /// :type w: float
    /// :type from_id: int
    /// :type to_id: int
    Quaternion {
        x: f64,
        y: f64,
        z: f64,
        w: f64,
        from_id: i32,
        to_id: i32,
    },
    /// :type state: StateSpec
    /// :type from_id: int
    /// :type to_id: int
    RIC {
        state: Py<PyStateSpec>,
        from_id: i32,
        to_id: i32,
    },
    /// :type state: StateSpec
    /// :type from_id: int
    /// :type to_id: int
    VNC {
        state: Py<PyStateSpec>,
        from_id: i32,
        to_id: i32,
    },
    /// :type state: StateSpec
    /// :type from_id: int
    /// :type to_id: int
    TNW {
        state: Py<PyStateSpec>,
        from_id: i32,
        to_id: i32,
    },
    /// :type state: StateSpec
    /// :type from_id: int
    /// :type to_id: int
    RCN {
        state: Py<PyStateSpec>,
        from_id: i32,
        to_id: i32,
    },
    /// :type state: StateSpec
    /// :type from_id: int
    /// :type to_id: int
    SEZ {
        state: Py<PyStateSpec>,
        from_id: i32,
        to_id: i32,
    },
}

impl Clone for PyDcmExpr {
    fn clone(&self) -> Self {
        // We must acquire the GIL to safely clone the Py<T> references.
        Python::attach(|py| -> PyDcmExpr {
            match self {
                Self::Identity {
                    from_id: from,
                    to_id: to,
                } => Self::Identity {
                    from_id: *from,
                    to_id: *to,
                },
                Self::R1 {
                    angle_rad,
                    from_id: from,
                    to_id: to,
                } => Self::R1 {
                    angle_rad: *angle_rad,
                    from_id: *from,
                    to_id: *to,
                },
                Self::R2 {
                    angle_rad,
                    from_id: from,
                    to_id: to,
                } => Self::R2 {
                    angle_rad: *angle_rad,
                    from_id: *from,
                    to_id: *to,
                },
                Self::R3 {
                    angle_rad,
                    from_id: from,
                    to_id: to,
                } => Self::R3 {
                    angle_rad: *angle_rad,
                    from_id: *from,
                    to_id: *to,
                },
                Self::Quaternion {
                    x,
                    y,
                    z,
                    w,
                    from_id: from,
                    to_id: to,
                } => Self::Quaternion {
                    x: *x,
                    y: *y,
                    z: *z,
                    w: *w,
                    from_id: *from,
                    to_id: *to,
                },
                Self::RIC {
                    state,
                    from_id: from,
                    to_id: to,
                } => Self::RIC {
                    state: state.clone_ref(py),
                    from_id: *from,
                    to_id: *to,
                },
                Self::RCN {
                    state,
                    from_id: from,
                    to_id: to,
                } => Self::RCN {
                    state: state.clone_ref(py),
                    from_id: *from,
                    to_id: *to,
                },
                Self::VNC {
                    state,
                    from_id: from,
                    to_id: to,
                } => Self::VNC {
                    state: state.clone_ref(py),
                    from_id: *from,
                    to_id: *to,
                },
                Self::TNW {
                    state,
                    from_id: from,
                    to_id: to,
                } => Self::TNW {
                    state: state.clone_ref(py),
                    from_id: *from,
                    to_id: *to,
                },
                Self::SEZ {
                    state,
                    from_id: from,
                    to_id: to,
                } => Self::SEZ {
                    state: state.clone_ref(py),
                    from_id: *from,
                    to_id: *to,
                },
                Self::Triad {
                    primary_axis,
                    primary_vec,
                    secondary_axis,
                    secondary_vec,
                    from_id: from,
                    to_id: to,
                } => Self::Triad {
                    primary_axis: primary_axis.clone_ref(py),
                    primary_vec: primary_vec.clone_ref(py),
                    secondary_axis: secondary_axis.clone_ref(py),
                    secondary_vec: secondary_vec.clone_ref(py),
                    from_id: *from,
                    to_id: *to,
                },
            }
        })
    }
}

#[pymethods]
impl PyDcmExpr {
    /// Compute this DcmExpr at the provided Epoch
    ///
    /// :type epoch: Epoch
    /// :type almanac: Almanac
    /// :rtype: DCM
    #[pyo3(signature=(epoch, almanac))]
    fn evaluate(&self, epoch: Epoch, almanac: &Almanac) -> Result<DCM, PyErr> {
        let py_dcm = self.clone();
        let dcm_expr = DcmExpr::from(py_dcm);

        dcm_expr
            .evaluate(epoch, almanac)
            .map_err(|e| PyException::new_err(e.to_string()))
    }
}
// *** Implement the From<RustType> for PythonType to convert the LISP representation *** //

impl TryFrom<ScalarExpr> for PyScalarExpr {
    type Error = PyErr;

    fn try_from(value: ScalarExpr) -> Result<Self, Self::Error> {
        Python::attach(|py| -> Result<Self, PyErr> {
            match value {
                ScalarExpr::BetaAngle => Ok(Self::BetaAngle()),
                ScalarExpr::LocalSolarTime => Ok(Self::LocalSolarTime()),
                ScalarExpr::ApparentSolarTime { obs_frame } => {
                    Ok(Self::ApparentSolarTime { obs_frame })
                }
                ScalarExpr::LocalTimeAscNode => Ok(Self::LocalTimeAscNode()),
                ScalarExpr::LocalTimeDescNode => Ok(Self::LocalTimeDescNode()),
                ScalarExpr::Constant(v) => Ok(Self::Constant(v)),
                ScalarExpr::SunAngle { observer_id } => Ok(Self::SunAngle { observer_id }),
                ScalarExpr::AzimuthFromLocation {
                    location_id,
                    obstructing_body,
                } => Ok(Self::AzimuthFromLocation {
                    location_id,
                    obstructing_body,
                }),
                ScalarExpr::ElevationFromLocation {
                    location_id,
                    obstructing_body,
                } => Ok(Self::ElevationFromLocation {
                    location_id,
                    obstructing_body,
                }),
                ScalarExpr::RangeFromLocation {
                    location_id,
                    obstructing_body,
                } => Ok(Self::RangeFromLocation {
                    location_id,
                    obstructing_body,
                }),
                ScalarExpr::RangeRateFromLocation {
                    location_id,
                    obstructing_body,
                } => Ok(Self::RangeRateFromLocation {
                    location_id,
                    obstructing_body,
                }),
                ScalarExpr::LightTimeFromLocation {
                    location_id,
                    obstructing_body,
                } => Ok(Self::LightTimeFromLocation {
                    location_id,
                    obstructing_body,
                }),
                ScalarExpr::SolarEclipsePercentage { eclipsing_frame } => {
                    Ok(Self::SolarEclipsePercentage { eclipsing_frame })
                }
                ScalarExpr::OccultationPercentage {
                    back_frame,
                    front_frame,
                } => Ok(Self::OccultationPercentage {
                    back_frame,
                    front_frame,
                }),
                ScalarExpr::Element(e) => Ok(Self::Element(e)),
                ScalarExpr::MeanEquatorialRadius { celestial_object } => {
                    Ok(Self::MeanEquatorialRadius { celestial_object })
                }
                ScalarExpr::SemiMajorEquatorialRadius { celestial_object } => {
                    Ok(Self::SemiMajorEquatorialRadius { celestial_object })
                }
                ScalarExpr::SemiMinorEquatorialRadius { celestial_object } => {
                    Ok(Self::SemiMinorEquatorialRadius { celestial_object })
                }
                ScalarExpr::PolarRadius { celestial_object } => {
                    Ok(Self::PolarRadius { celestial_object })
                }
                ScalarExpr::Flattening { celestial_object } => {
                    Ok(Self::Flattening { celestial_object })
                }
                ScalarExpr::GravParam { celestial_object } => {
                    Ok(Self::GravParam { celestial_object })
                }
                ScalarExpr::Norm(v) => Ok(Self::Norm(Py::new(
                    py,
                    <VectorExpr as TryInto<PyVectorExpr>>::try_into(v)?,
                )?)),
                ScalarExpr::NormSquared(v) => Ok(Self::NormSquared(Py::new(
                    py,
                    <VectorExpr as TryInto<PyVectorExpr>>::try_into(v)?,
                )?)),
                ScalarExpr::VectorX(v) => Ok(Self::VectorX(Py::new(
                    py,
                    <VectorExpr as TryInto<PyVectorExpr>>::try_into(v)?,
                )?)),
                ScalarExpr::VectorY(v) => Ok(Self::VectorY(Py::new(
                    py,
                    <VectorExpr as TryInto<PyVectorExpr>>::try_into(v)?,
                )?)),
                ScalarExpr::VectorZ(v) => Ok(Self::VectorZ(Py::new(
                    py,
                    <VectorExpr as TryInto<PyVectorExpr>>::try_into(v)?,
                )?)),
                ScalarExpr::DotProduct { a, b } => Ok(Self::DotProduct {
                    a: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(a)?)?,
                    b: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(b)?)?,
                }),
                ScalarExpr::AngleBetween { a, b } => Ok(Self::AngleBetween {
                    a: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(a)?)?,
                    b: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(b)?)?,
                }),
                ScalarExpr::Negate(v) => Ok(Self::Negate(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Invert(v) => Ok(Self::Invert(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Cos(v) => Ok(Self::Cos(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Sin(v) => Ok(Self::Sin(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Tan(v) => Ok(Self::Tan(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Acos(v) => Ok(Self::Acos(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Asin(v) => Ok(Self::Asin(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Sqrt(v) => Ok(Self::Sqrt(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Powi { scalar, n } => Ok(Self::Powi {
                    scalar: Py::new(
                        py,
                        <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*scalar)?,
                    )?,
                    n,
                }),
                ScalarExpr::Powf { scalar, n } => Ok(Self::Powf {
                    scalar: Py::new(
                        py,
                        <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*scalar)?,
                    )?,
                    n,
                }),
                ScalarExpr::Abs(v) => Ok(Self::Abs(Py::new(
                    py,
                    <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?,
                )?)),
                ScalarExpr::Add { a, b } => Ok(Self::Add {
                    a: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*a)?)?,
                    b: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*b)?)?,
                }),
                ScalarExpr::Mul { a, b } => Ok(Self::Mul {
                    a: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*a)?)?,
                    b: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*b)?)?,
                }),
                ScalarExpr::Atan2 { y, x } => Ok(Self::Atan2 {
                    y: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*y)?)?,
                    x: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*x)?)?,
                }),
                ScalarExpr::Modulo { v, m } => Ok(Self::Modulo {
                    v: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*v)?)?,
                    m: Py::new(py, <ScalarExpr as TryInto<PyScalarExpr>>::try_into(*m)?)?,
                }),
                ScalarExpr::RicDiff(s) => Ok(Self::RicDiff(
                    <StateSpec as TryInto<PyStateSpec>>::try_into(s.clone())?,
                )),
                ScalarExpr::FovMargin {
                    instrument_id,
                    sc_dcm_to_body,
                    target,
                } => Ok(Self::FovMargin {
                    instrument_id,
                    sc_dcm_to_body: Py::new(
                        py,
                        <DcmExpr as TryInto<PyDcmExpr>>::try_into(sc_dcm_to_body)?,
                    )?,
                    target: <StateSpec as TryInto<PyStateSpec>>::try_into(target)?,
                }),
                ScalarExpr::FovMarginToLocation {
                    instrument_id,
                    sc_dcm_to_body,
                    location_id,
                } => Ok(Self::FovMarginToLocation {
                    instrument_id,
                    sc_dcm_to_body: Py::new(
                        py,
                        <DcmExpr as TryInto<PyDcmExpr>>::try_into(sc_dcm_to_body)?,
                    )?,
                    location_id,
                }),
            }
        })
    }
}

impl TryFrom<OrthogonalFrame> for PyOrthogonalFrame {
    type Error = PyErr;
    fn try_from(value: OrthogonalFrame) -> Result<Self, PyErr> {
        Python::attach(|py| -> Result<Self, PyErr> {
            match value {
                OrthogonalFrame::XY { x, y } => Ok(Self::XY {
                    x: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(x)?)?,
                    y: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(y)?)?,
                }),
                OrthogonalFrame::XZ { x, z } => Ok(Self::XZ {
                    x: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(x)?)?,
                    z: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(z)?)?,
                }),
                OrthogonalFrame::YZ { y, z } => Ok(Self::YZ {
                    y: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(y)?)?,
                    z: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(z)?)?,
                }),
            }
        })
    }
}

impl TryFrom<VectorExpr> for PyVectorExpr {
    type Error = PyErr;
    fn try_from(value: VectorExpr) -> Result<Self, PyErr> {
        Python::attach(|py| -> Result<Self, PyErr> {
            match value {
                VectorExpr::Fixed { x, y, z } => Ok(Self::Fixed { x, y, z }),
                VectorExpr::CrossProduct { a, b } => Ok(Self::CrossProduct {
                    a: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*a)?)?,
                    b: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*b)?)?,
                }),
                VectorExpr::VecProjection { a, b } => Ok(Self::VecProjection {
                    a: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*a)?)?,
                    b: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*b)?)?,
                }),
                VectorExpr::Unit(v) => Ok(Self::Unit(Py::new(
                    py,
                    <VectorExpr as TryInto<PyVectorExpr>>::try_into(*v)?,
                )?)),
                VectorExpr::Add { a, b } => Ok(Self::Add {
                    a: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*a)?)?,
                    b: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*b)?)?,
                }),
                VectorExpr::Negate(v) => Ok(Self::Negate(Py::new(
                    py,
                    <VectorExpr as TryInto<PyVectorExpr>>::try_into(*v)?,
                )?)),
                VectorExpr::Project { v, frame, plane } => Ok(Self::Project {
                    v: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*v)?)?,
                    frame: Py::new(
                        py,
                        <OrthogonalFrame as TryInto<PyOrthogonalFrame>>::try_into(*frame)?,
                    )?,
                    plane,
                }),
                VectorExpr::Rotate { v, dcm } => Ok(Self::Rotate {
                    v: Py::new(py, <VectorExpr as TryInto<PyVectorExpr>>::try_into(*v)?)?,
                    dcm: Py::new(py, <DcmExpr as TryInto<PyDcmExpr>>::try_into(*dcm)?)?,
                }),
                VectorExpr::Radius(spec) => Ok(Self::Radius(Py::new(
                    py,
                    <StateSpec as TryInto<PyStateSpec>>::try_into(spec)?,
                )?)),
                VectorExpr::Velocity(spec) => Ok(Self::Velocity(Py::new(
                    py,
                    <StateSpec as TryInto<PyStateSpec>>::try_into(spec)?,
                )?)),
                VectorExpr::EccentricityVector(spec) => Ok(Self::EccentricityVector(Py::new(
                    py,
                    <StateSpec as TryInto<PyStateSpec>>::try_into(spec)?,
                )?)),
                VectorExpr::OrbitalMomentum(spec) => Ok(Self::OrbitalMomentum(Py::new(
                    py,
                    <StateSpec as TryInto<PyStateSpec>>::try_into(spec)?,
                )?)),
            }
        })
    }
}
impl TryFrom<StateSpec> for PyStateSpec {
    type Error = PyErr;
    fn try_from(value: StateSpec) -> Result<Self, PyErr> {
        Ok(PyStateSpec {
            target_id: value.target_id,
            observer_frame: value.observer_frame.try_into()?,
            ab_corr: value.ab_corr,
        })
    }
}
impl TryFrom<FrameSpec> for PyFrameSpec {
    type Error = PyErr;
    fn try_from(value: FrameSpec) -> Result<Self, PyErr> {
        Python::attach(|py| -> Result<Self, PyErr> {
            Ok(match value {
                FrameSpec::Loaded(f) => PyFrameSpec::Loaded(f),
                FrameSpec::Manual { name, defn } => PyFrameSpec::Manual {
                    name,
                    defn: Py::new(
                        py,
                        <OrthogonalFrame as TryInto<PyOrthogonalFrame>>::try_into(*defn)?,
                    )?,
                },
            })
        })
    }
}

impl TryFrom<DcmExpr> for PyDcmExpr {
    type Error = PyErr;
    fn try_from(value: DcmExpr) -> Result<Self, PyErr> {
        Python::attach(|py| -> Result<Self, PyErr> {
            match value {
                DcmExpr::Identity { from, to } => Ok(PyDcmExpr::Identity {
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::R1 {
                    angle_rad,
                    from,
                    to,
                } => Ok(PyDcmExpr::R1 {
                    angle_rad,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::R2 {
                    angle_rad,
                    from,
                    to,
                } => Ok(PyDcmExpr::R2 {
                    angle_rad,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::R3 {
                    angle_rad,
                    from,
                    to,
                } => Ok(PyDcmExpr::R3 {
                    angle_rad,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::Quaternion {
                    x,
                    y,
                    z,
                    w,
                    from,
                    to,
                } => Ok(PyDcmExpr::Quaternion {
                    x,
                    y,
                    z,
                    w,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::Triad {
                    primary_axis,
                    primary_vec,
                    secondary_axis,
                    secondary_vec,
                    from,
                    to,
                } => Ok(PyDcmExpr::Triad {
                    primary_axis: Py::new(
                        py,
                        <VectorExpr as TryInto<PyVectorExpr>>::try_into(*primary_axis)?,
                    )?,
                    primary_vec: Py::new(
                        py,
                        <VectorExpr as TryInto<PyVectorExpr>>::try_into(*primary_vec)?,
                    )?,
                    secondary_axis: Py::new(
                        py,
                        <VectorExpr as TryInto<PyVectorExpr>>::try_into(*secondary_axis)?,
                    )?,
                    secondary_vec: Py::new(
                        py,
                        <VectorExpr as TryInto<PyVectorExpr>>::try_into(*secondary_vec)?,
                    )?,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::RIC { state, from, to } => Ok(PyDcmExpr::RIC {
                    state: Py::new(py, <StateSpec as TryInto<PyStateSpec>>::try_into(*state)?)?,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::RCN { state, from, to } => Ok(PyDcmExpr::RCN {
                    state: Py::new(py, <StateSpec as TryInto<PyStateSpec>>::try_into(*state)?)?,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::VNC { state, from, to } => Ok(PyDcmExpr::VNC {
                    state: Py::new(py, <StateSpec as TryInto<PyStateSpec>>::try_into(*state)?)?,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::TNW { state, from, to } => Ok(PyDcmExpr::TNW {
                    state: Py::new(py, <StateSpec as TryInto<PyStateSpec>>::try_into(*state)?)?,
                    from_id: from,
                    to_id: to,
                }),
                DcmExpr::SEZ { state, from, to } => Ok(PyDcmExpr::SEZ {
                    state: Py::new(py, <StateSpec as TryInto<PyStateSpec>>::try_into(*state)?)?,
                    from_id: from,
                    to_id: to,
                }),
            }
        })
    }
} // *** Converse *** //

impl From<PyScalarExpr> for ScalarExpr {
    fn from(value: PyScalarExpr) -> Self {
        Python::attach(|py| match value {
            // --- Direct Conversions (unaffected by the change but now run inside the GIL) ---
            PyScalarExpr::Constant(c) => ScalarExpr::Constant(c),
            PyScalarExpr::MeanEquatorialRadius { celestial_object } => {
                ScalarExpr::MeanEquatorialRadius { celestial_object }
            }
            PyScalarExpr::SemiMajorEquatorialRadius { celestial_object } => {
                ScalarExpr::SemiMajorEquatorialRadius { celestial_object }
            }
            PyScalarExpr::SemiMinorEquatorialRadius { celestial_object } => {
                ScalarExpr::SemiMinorEquatorialRadius { celestial_object }
            }
            PyScalarExpr::PolarRadius { celestial_object } => {
                ScalarExpr::PolarRadius { celestial_object }
            }
            PyScalarExpr::Flattening { celestial_object } => {
                ScalarExpr::Flattening { celestial_object }
            }
            PyScalarExpr::GravParam { celestial_object } => {
                ScalarExpr::GravParam { celestial_object }
            }
            PyScalarExpr::Element(e) => ScalarExpr::Element(e),
            PyScalarExpr::SolarEclipsePercentage { eclipsing_frame } => {
                ScalarExpr::SolarEclipsePercentage { eclipsing_frame }
            }
            PyScalarExpr::OccultationPercentage {
                back_frame,
                front_frame,
            } => ScalarExpr::OccultationPercentage {
                back_frame,
                front_frame,
            },
            PyScalarExpr::BetaAngle() => ScalarExpr::BetaAngle,
            PyScalarExpr::LocalSolarTime() => ScalarExpr::LocalSolarTime,
            PyScalarExpr::ApparentSolarTime { obs_frame } => {
                ScalarExpr::ApparentSolarTime { obs_frame }
            }
            PyScalarExpr::LocalTimeAscNode() => ScalarExpr::LocalTimeAscNode,
            PyScalarExpr::LocalTimeDescNode() => ScalarExpr::LocalTimeDescNode,
            PyScalarExpr::SunAngle { observer_id } => ScalarExpr::SunAngle { observer_id },
            PyScalarExpr::AzimuthFromLocation {
                location_id,
                obstructing_body,
            } => ScalarExpr::AzimuthFromLocation {
                location_id,
                obstructing_body,
            },
            PyScalarExpr::ElevationFromLocation {
                location_id,
                obstructing_body,
            } => ScalarExpr::ElevationFromLocation {
                location_id,
                obstructing_body,
            },
            PyScalarExpr::RangeFromLocation {
                location_id,
                obstructing_body,
            } => ScalarExpr::RangeFromLocation {
                location_id,
                obstructing_body,
            },
            PyScalarExpr::RangeRateFromLocation {
                location_id,
                obstructing_body,
            } => ScalarExpr::RangeRateFromLocation {
                location_id,
                obstructing_body,
            },
            PyScalarExpr::LightTimeFromLocation {
                location_id,
                obstructing_body,
            } => ScalarExpr::LightTimeFromLocation {
                location_id,
                obstructing_body,
            },

            // --- Recursive Conversions (now using the acquired `py` token) ---
            PyScalarExpr::Abs(v) => ScalarExpr::Abs(Box::new(v.borrow(py).clone().into())),
            PyScalarExpr::Add { a, b } => ScalarExpr::Add {
                a: Box::new(a.borrow(py).clone().into()),
                b: Box::new(b.borrow(py).clone().into()),
            },
            PyScalarExpr::Mul { a, b } => ScalarExpr::Mul {
                a: Box::new(a.borrow(py).clone().into()),
                b: Box::new(b.borrow(py).clone().into()),
            },
            PyScalarExpr::Negate(s) => ScalarExpr::Negate(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Invert(s) => ScalarExpr::Invert(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Sqrt(s) => ScalarExpr::Sqrt(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Powi { scalar, n } => ScalarExpr::Powi {
                scalar: Box::new(scalar.borrow(py).clone().into()),
                n,
            },
            PyScalarExpr::Powf { scalar, n } => ScalarExpr::Powf {
                scalar: Box::new(scalar.borrow(py).clone().into()),
                n,
            },
            PyScalarExpr::Cos(s) => ScalarExpr::Cos(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Sin(s) => ScalarExpr::Sin(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Tan(s) => ScalarExpr::Tan(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Acos(s) => ScalarExpr::Acos(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Asin(s) => ScalarExpr::Asin(Box::new(s.borrow(py).clone().into())),
            PyScalarExpr::Atan2 { y, x } => ScalarExpr::Atan2 {
                y: Box::new(y.borrow(py).clone().into()),
                x: Box::new(x.borrow(py).clone().into()),
            },
            PyScalarExpr::Modulo { v, m } => ScalarExpr::Modulo {
                v: Box::new(v.borrow(py).clone().into()),
                m: Box::new(m.borrow(py).clone().into()),
            },
            PyScalarExpr::Norm(v) => ScalarExpr::Norm(v.borrow(py).clone().into()),
            PyScalarExpr::NormSquared(v) => ScalarExpr::NormSquared(v.borrow(py).clone().into()),
            PyScalarExpr::DotProduct { a, b } => ScalarExpr::DotProduct {
                a: a.borrow(py).clone().into(),
                b: b.borrow(py).clone().into(),
            },
            PyScalarExpr::AngleBetween { a, b } => ScalarExpr::AngleBetween {
                a: a.borrow(py).clone().into(),
                b: b.borrow(py).clone().into(),
            },
            PyScalarExpr::VectorX(v) => ScalarExpr::VectorX(v.borrow(py).clone().into()),
            PyScalarExpr::VectorY(v) => ScalarExpr::VectorY(v.borrow(py).clone().into()),
            PyScalarExpr::VectorZ(v) => ScalarExpr::VectorZ(v.borrow(py).clone().into()),
            PyScalarExpr::RicDiff(s) => ScalarExpr::RicDiff(s.clone().into()),
            PyScalarExpr::FovMargin {
                instrument_id,
                sc_dcm_to_body,
                target,
            } => ScalarExpr::FovMargin {
                instrument_id,
                sc_dcm_to_body: sc_dcm_to_body.borrow(py).clone().into(),
                target: target.into(),
            },
            PyScalarExpr::FovMarginToLocation {
                instrument_id,
                sc_dcm_to_body,
                location_id,
            } => ScalarExpr::FovMarginToLocation {
                instrument_id,
                sc_dcm_to_body: sc_dcm_to_body.borrow(py).clone().into(),
                location_id,
            },
        })
    }
}
impl From<PyVectorExpr> for VectorExpr {
    fn from(value: PyVectorExpr) -> Self {
        Python::attach(|py| match value {
            PyVectorExpr::Fixed { x, y, z } => VectorExpr::Fixed { x, y, z },
            PyVectorExpr::Radius(spec) => VectorExpr::Radius(spec.borrow(py).clone().into()),
            PyVectorExpr::Velocity(spec) => VectorExpr::Velocity(spec.borrow(py).clone().into()),
            PyVectorExpr::OrbitalMomentum(spec) => {
                VectorExpr::OrbitalMomentum(spec.borrow(py).clone().into())
            }
            PyVectorExpr::EccentricityVector(spec) => {
                VectorExpr::EccentricityVector(spec.borrow(py).clone().into())
            }
            PyVectorExpr::CrossProduct { a, b } => VectorExpr::CrossProduct {
                a: Box::new(a.borrow(py).clone().into()),
                b: Box::new(b.borrow(py).clone().into()),
            },
            PyVectorExpr::VecProjection { a, b } => VectorExpr::VecProjection {
                a: Box::new(a.borrow(py).clone().into()),
                b: Box::new(b.borrow(py).clone().into()),
            },
            PyVectorExpr::Add { a, b } => VectorExpr::Add {
                a: Box::new(a.borrow(py).clone().into()),
                b: Box::new(b.borrow(py).clone().into()),
            },
            PyVectorExpr::Unit(v) => VectorExpr::Unit(Box::new(v.borrow(py).clone().into())),
            PyVectorExpr::Negate(v) => VectorExpr::Negate(Box::new(v.borrow(py).clone().into())),
            PyVectorExpr::Project { v, frame, plane } => VectorExpr::Project {
                v: Box::new(v.borrow(py).clone().into()),
                frame: Box::new(frame.borrow(py).clone().into()),
                plane,
            },
            PyVectorExpr::Rotate { v, dcm } => VectorExpr::Rotate {
                v: Box::new(v.borrow(py).clone().into()),
                dcm: Box::new(dcm.borrow(py).clone().into()),
            },
        })
    }
}

impl From<PyOrthogonalFrame> for OrthogonalFrame {
    fn from(value: PyOrthogonalFrame) -> Self {
        Python::attach(|py| match value {
            PyOrthogonalFrame::XY { x, y } => OrthogonalFrame::XY {
                x: x.borrow(py).clone().into(),
                y: y.borrow(py).clone().into(),
            },
            PyOrthogonalFrame::XZ { x, z } => OrthogonalFrame::XZ {
                x: x.borrow(py).clone().into(),
                z: z.borrow(py).clone().into(),
            },
            PyOrthogonalFrame::YZ { y, z } => OrthogonalFrame::YZ {
                y: y.borrow(py).clone().into(),
                z: z.borrow(py).clone().into(),
            },
        })
    }
}

impl From<PyStateSpec> for StateSpec {
    fn from(value: PyStateSpec) -> Self {
        StateSpec {
            target_id: value.target_id,
            observer_frame: value.observer_frame.into(),
            ab_corr: value.ab_corr,
        }
    }
}

impl From<PyFrameSpec> for FrameSpec {
    fn from(value: PyFrameSpec) -> Self {
        match value {
            PyFrameSpec::Loaded(frame) => Self::Loaded(frame),
            PyFrameSpec::Manual { name, defn } => Python::attach(|py| {
                let py_ortho: PyOrthogonalFrame = defn.borrow(py).clone();

                Self::Manual {
                    name,
                    defn: Box::new(py_ortho.into()),
                }
            }),
        }
    }
}

impl From<PyDcmExpr> for DcmExpr {
    fn from(value: PyDcmExpr) -> Self {
        Python::attach(|py| match value {
            PyDcmExpr::Identity {
                from_id: from,
                to_id: to,
            } => DcmExpr::Identity { from, to },
            PyDcmExpr::R1 {
                angle_rad,
                from_id: from,
                to_id: to,
            } => DcmExpr::R1 {
                angle_rad,
                from,
                to,
            },
            PyDcmExpr::R2 {
                angle_rad,
                from_id: from,
                to_id: to,
            } => DcmExpr::R2 {
                angle_rad,
                from,
                to,
            },
            PyDcmExpr::R3 {
                angle_rad,
                from_id: from,
                to_id: to,
            } => DcmExpr::R3 {
                angle_rad,
                from,
                to,
            },
            PyDcmExpr::Quaternion {
                x,
                y,
                z,
                w,
                from_id: from,
                to_id: to,
            } => DcmExpr::Quaternion {
                x,
                y,
                z,
                w,
                from,
                to,
            },
            PyDcmExpr::RIC {
                state,
                from_id: from,
                to_id: to,
            } => DcmExpr::RIC {
                state: Box::new(state.borrow(py).clone().into()),
                from,
                to,
            },
            PyDcmExpr::RCN {
                state,
                from_id: from,
                to_id: to,
            } => DcmExpr::RCN {
                state: Box::new(state.borrow(py).clone().into()),
                from,
                to,
            },
            PyDcmExpr::VNC {
                state,
                from_id: from,
                to_id: to,
            } => DcmExpr::VNC {
                state: Box::new(state.borrow(py).clone().into()),
                from,
                to,
            },
            PyDcmExpr::TNW {
                state,
                from_id: from,
                to_id: to,
            } => DcmExpr::TNW {
                state: Box::new(state.borrow(py).clone().into()),
                from,
                to,
            },
            PyDcmExpr::SEZ {
                state,
                from_id: from,
                to_id: to,
            } => DcmExpr::SEZ {
                state: Box::new(state.borrow(py).clone().into()),
                from,
                to,
            },
            PyDcmExpr::Triad {
                primary_axis,
                primary_vec,
                secondary_axis,
                secondary_vec,
                from_id: from,
                to_id: to,
            } => DcmExpr::Triad {
                primary_axis: Box::new(primary_axis.borrow(py).clone().into()),
                primary_vec: Box::new(primary_vec.borrow(py).clone().into()),
                secondary_axis: Box::new(secondary_axis.borrow(py).clone().into()),
                secondary_vec: Box::new(secondary_vec.borrow(py).clone().into()),
                from,
                to,
            },
        })
    }
}
