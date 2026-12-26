/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use super::{Almanac, planetary::PlanetaryDataError};
use crate::constants::orientations::{ICRS, J2000};
use crate::ephemerides::ephemeris::Ephemeris;
use crate::errors::{AlmanacError, EphemerisSnafu};
use crate::structure::LocationDataSet;
use crate::structure::dataset::location_dhall::LocationDhallSetEntry;
use crate::{
    NaifId,
    astro::{Aberration, AzElRange, Location, Occultation},
    ephemerides::EphemerisError,
    errors::AlmanacResult,
    math::{cartesian::CartesianState, rotation::DCM},
    orientations::OrientationError,
    prelude::{Frame, Orbit},
};
use hifitime::{Epoch, TimeScale, TimeSeries};
use ndarray::Array1;
use numpy::PyArray1;
use pyo3::exceptions::PyDeprecationWarning;
use pyo3::prelude::*;
use pyo3::types::PyType;
use rayon::prelude::*;
use snafu::ResultExt;

#[pymethods]
impl Almanac {
    /// Returns the frame information (gravitational param, shape) as defined in this Almanac from an empty frame
    /// :type uid: Frame
    /// :rtype: Frame
    #[pyo3(name = "frame_info", signature=(uid))]
    fn py_frame_info(&self, uid: Frame) -> Result<Frame, PlanetaryDataError> {
        self.frame_info(uid)
    }

    /// Initializes a new Almanac from the provided file path, guessing at the file type
    #[new]
    fn py_new(path: &str) -> AlmanacResult<Self> {
        Self::new(path)
    }

    /// Initializes a new Almanac from a file path to CCSDS OEM file, after converting to to SPICE SPK/BSP
    ///
    /// :type path: str
    /// :type naif_id: int
    /// :rtype: Almanac
    #[classmethod]
    #[pyo3(name = "from_ccsds_oem_file")]
    fn py_from_ccsds_oem_file(
        _cls: Bound<'_, PyType>,
        path: &str,
        naif_id: NaifId,
    ) -> AlmanacResult<Self> {
        let ephem = Ephemeris::from_ccsds_oem_file(path).context(EphemerisSnafu {
            action: "loading CCSDS OEM",
        })?;
        // Convert to BSP
        let spk = ephem.to_spice_bsp(naif_id, None).context(EphemerisSnafu {
            action: "converting CCSDS OEM to SPICE BSP",
        })?;
        Ok(Self::default().with_spk(spk))
    }

    fn __str__(&self) -> String {
        format!("{self}")
    }

    fn __repr__(&self) -> String {
        format!("{self} (@{self:p})")
    }

    /// Pretty prints the description of this Almanac, showing everything by default. Default time scale is TDB.
    /// If any parameter is set to true, then nothing other than that will be printed.
    ///
    /// :type spk: bool, optional
    /// :type bpc: bool, optional
    /// :type planetary: bool, optional
    /// :type spacecraft: bool, optional
    /// :type eulerparams: bool, optional
    /// :type locations: bool, optional
    /// :type time_scale: TimeScale, optional
    /// :type round_time: bool, optional
    /// :rtype: None
    #[pyo3(name = "describe", signature=(
        spk=None,
        bpc=None,
        planetary=None,
        spacecraft=None,
        eulerparams=None,
        locations=None,
        time_scale=None,
        round_time=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn py_describe(
        &self,
        spk: Option<bool>,
        bpc: Option<bool>,
        planetary: Option<bool>,
        spacecraft: Option<bool>,
        eulerparams: Option<bool>,
        locations: Option<bool>,
        time_scale: Option<TimeScale>,
        round_time: Option<bool>,
    ) {
        self.describe(
            spk,
            bpc,
            planetary,
            spacecraft,
            eulerparams,
            locations,
            time_scale,
            round_time,
        )
    }

    /// Returns the list of loaded kernels
    ///
    /// :type spk: bool, optional
    /// :type bpc: bool, optional
    /// :type planetary: bool, optional
    /// :type spacecraft: bool, optional
    /// :type eulerparams: bool, optional
    /// :type locations: bool, optional
    /// :rtype: list[str]
    #[pyo3(name = "list_kernels", signature=(
        spk=None,
        bpc=None,
        planetary=None,
        spacecraft=None,
        eulerparams=None,
        locations=None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn py_list_kernels(
        &self,
        spk: Option<bool>,
        bpc: Option<bool>,
        planetary: Option<bool>,
        spacecraft: Option<bool>,
        eulerparams: Option<bool>,
        locations: Option<bool>,
    ) -> Vec<String> {
        self.list_kernels(spk, bpc, planetary, spacecraft, eulerparams, locations)
    }

    /// Generic function that tries to load the provided path guessing to the file type.
    ///
    /// :type path: str
    /// :rtype: Almanac
    #[pyo3(name = "load")]
    fn py_load(&self, path: &str) -> AlmanacResult<Self> {
        self.clone().load(path)
    }

    /// Converts the provided CCSDS OEM to SPICE SPK/BSP and loads it in the Almanac.
    ///
    /// :type path: str
    /// :type naif_id: int
    /// :rtype: Almanac
    #[pyo3(name = "load_ccsds_oem_file")]
    fn py_load_ccsds_oem_file(&self, path: &str, naif_id: NaifId) -> AlmanacResult<Self> {
        let ephem = Ephemeris::from_ccsds_oem_file(path).context(EphemerisSnafu {
            action: "loading CCSDS OEM",
        })?;
        // Convert to BSP
        let spk = ephem.to_spice_bsp(naif_id, None).context(EphemerisSnafu {
            action: "converting CCSDS OEM to SPICE BSP",
        })?;
        Ok(self.clone().with_spk(spk))
    }

    /// Converts the provided Ansys STK .e file to SPICE SPK/BSP and loads it in the Almanac.
    ///
    /// :type path: str
    /// :type naif_id: int
    /// :rtype: Almanac
    #[pyo3(name = "load_stk_e_file")]
    fn py_load_stk_e_file(&self, path: &str, naif_id: NaifId) -> AlmanacResult<Self> {
        let ephem = Ephemeris::from_stk_e_file(path).context(EphemerisSnafu {
            action: "loading STK .e",
        })?;
        // Convert to BSP
        let spk = ephem.to_spice_bsp(naif_id, None).context(EphemerisSnafu {
            action: "converting STK .e to SPICE BSP",
        })?;
        Ok(self.clone().with_spk(spk))
    }

    /// Unloads (in-place) the SPK with the provided alias.
    /// **WARNING:** This causes the order of the loaded files to be perturbed, which may be an issue if several SPKs with the same IDs are loaded.
    ///
    /// :type alias: str
    /// :rtype: None
    #[pyo3(name = "spk_unload")]
    fn py_spk_unload(&mut self, alias: &str) -> Result<(), EphemerisError> {
        self.spk_unload(alias)
    }

    /// Unloads (in-place) the BPC with the provided alias.
    /// **WARNING:** This causes the order of the loaded files to be perturbed, which may be an issue if several SPKs with the same IDs are loaded.
    ///
    /// :type alias: str
    /// :rtype: None
    #[pyo3(name = "bpc_unload")]
    fn py_bpc_unload(&mut self, alias: &str) -> Result<(), OrientationError> {
        self.bpc_unload(alias)
    }

    /// Load a new DAF/SPK file in place of the one in the provided alias.
    ///
    /// This reuses the existing memory buffer, growing it only if the new file
    /// is larger than the previous capacity. This effectively adopts a
    /// "high watermark" memory strategy, where the memory usage for this slot
    /// is determined by the largest file ever loaded into it
    /// .
    /// :type alias: str
    /// :type new_spk_path: str
    /// :type new_alias: str
    /// :rtype: None
    #[pyo3(name = "spk_swap")]
    pub fn py_spk_swap(
        &mut self,
        alias: &str,
        new_spk_path: &str,
        new_alias: String,
    ) -> AlmanacResult<()> {
        self.spk_swap(alias, new_spk_path, new_alias)
    }

    /// Load a new DAF/BPC file in place of the one in the provided alias.
    ///
    /// This reuses the existing memory buffer, growing it only if the new file
    /// is larger than the previous capacity. This effectively adopts a
    /// "high watermark" memory strategy, where the memory usage for this slot
    /// is determined by the largest file ever loaded into it.
    ///
    /// :type alias: str
    /// :type new_bpc_path: str
    /// :type new_alias: str
    /// :rtype: None
    #[pyo3(name = "bpc_swap")]
    pub fn py_bpc_swap(
        &mut self,
        alias: &str,
        new_bpc_path: &str,
        new_alias: String,
    ) -> AlmanacResult<()> {
        self.bpc_swap(alias, new_bpc_path, new_alias)
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), and range (in kilometers) of the
    /// receiver state (`rx`) seen from the transmitter state (`tx`), once converted into the SEZ frame of the transmitter.
    ///
    /// # Warning
    /// The obstructing body _should_ be a tri-axial ellipsoid body, e.g. IAU_MOON_FRAME.
    ///
    /// # Algorithm
    /// 1. If any obstructing_bodies are provided, ensure that none of these are obstructing the line of sight between the receiver and transmitter.
    /// 2. Compute the SEZ (South East Zenith) frame of the transmitter.
    /// 3. Rotate the receiver position vector into the transmitter SEZ frame.
    /// 4. Rotate the transmitter position vector into that same SEZ frame.
    /// 5. Compute the range as the norm of the difference between these two position vectors.
    /// 6. Compute the elevation, and ensure it is between +/- 180 degrees.
    /// 7. Compute the azimuth with a quadrant check, and ensure it is between 0 and 360 degrees.
    ///
    /// :type rx: Orbit
    /// :type tx: Orbit
    /// :type obstructing_body: Frame, optional
    /// :type ab_corr: Aberration, optional
    /// :rtype: AzElRange
    #[pyo3(name = "azimuth_elevation_range_sez", signature=(rx, tx, obstructing_body=None, ab_corr=None))]
    pub fn py_azimuth_elevation_range_sez(
        &self,
        rx: Orbit,
        tx: Orbit,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        self.azimuth_elevation_range_sez(rx, tx, obstructing_body, ab_corr)
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), and range (in kilometers) of the
    /// receiver states (first item in tuple) seen from the transmitter state (second item in states tuple), once converted into the SEZ frame of the transmitter.
    ///
    /// Note: if any computation fails, the error will be printed to the stderr.
    /// Note: the output AER will be chronologically sorted, regardless of transmitter.
    ///
    /// Refer to [azimuth_elevation_range_sez] for details.
    ///
    /// :type rx_tx_states: typing.List[Orbit]
    /// :type obstructing_body: Frame, optional
    /// :type ab_corr: Aberration, optional
    /// :type suppress_error: bool, optional
    /// :rtype: typing.List[AzElRange]
    #[pyo3(name = "azimuth_elevation_range_sez_many", signature=(
        rx_tx_states,
        obstructing_body=None,
        ab_corr=None,
        suppress_error=None,
    ))]
    fn py_azimuth_elevation_range_sez_many(
        &self,
        py: Python,
        rx_tx_states: Vec<(CartesianState, CartesianState)>,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
        suppress_error: Option<bool>,
    ) -> Vec<AzElRange> {
        let suppress_error = suppress_error.unwrap_or_default();
        py.detach(|| {
            let mut rslt = rx_tx_states
                .par_iter()
                .filter_map(|(rx, tx)| {
                    self.azimuth_elevation_range_sez(*rx, *tx, obstructing_body, ab_corr)
                        .map_or_else(
                            |e| {
                                if !suppress_error {
                                    eprintln!("{e}");
                                }
                                None
                            },
                            Some,
                        )
                })
                .collect::<Vec<AzElRange>>();
            rslt.sort_by_key(|aer| aer.epoch);
            rslt
        })
    }

    /// Computes whether the line of sight between an observer and an observed Cartesian state is obstructed by the obstructing body.
    /// Returns true if the obstructing body is in the way, false otherwise.
    ///
    /// For example, if the Moon is in between a Lunar orbiter (observed) and a ground station (observer), then this function returns `true`
    /// because the Moon (obstructing body) is indeed obstructing the line of sight.
    ///
    /// ```text
    /// Observed
    ///   o  -
    ///    +    -
    ///     +      -
    ///      + ***   -
    ///     * +    *   -
    ///     *  + + * + + o
    ///     *     *     Observer
    ///       ****
    ///```
    ///
    /// Key Elements:
    /// - `o` represents the positions of the observer and observed objects.
    /// - The dashed line connecting the observer and observed is the line of sight.
    ///
    /// Algorithm (source: Algorithm 35 of Vallado, 4th edition, page 308.):
    /// - `r1` and `r2` are the transformed radii of the observed and observer objects, respectively.
    /// - `r1sq` and `r2sq` are the squared magnitudes of these vectors.
    /// - `r1dotr2` is the dot product of `r1` and `r2`.
    /// - `tau` is a parameter that determines the intersection point along the line of sight.
    /// - The condition `(1.0 - tau) * r1sq + r1dotr2 * tau <= ob_mean_eq_radius_km^2` checks if the line of sight is within the obstructing body's radius, indicating an obstruction.
    ///
    /// :type observer: Orbit
    /// :type observed: Orbit
    /// :type obstructing_body: Frame
    /// :type ab_corr: Aberration, optional
    /// :rtype: bool
    #[pyo3(name = "line_of_sight_obstructed", signature=(
        observer,
        observed,
        obstructing_body,
        ab_corr=None,
    ))]
    fn py_line_of_sight_obstructed(
        &self,
        observer: Orbit,
        observed: Orbit,
        obstructing_body: Frame,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<bool> {
        self.line_of_sight_obstructed(observer, observed, obstructing_body, ab_corr)
    }

    /// Computes the occultation percentage of the `back_frame` object by the `front_frame` object as seen from the observer, when according for the provided aberration correction.
    ///
    /// A zero percent occultation means that the back object is fully visible from the observer.
    /// A 100%  percent occultation means that the back object is fully hidden from the observer because of the front frame (i.e. _umbra_ if the back object is the Sun).
    /// A value in between means that the back object is partially hidden from the observser (i.e. _penumbra_ if the back object is the Sun).
    /// Refer to the [MathSpec](https://nyxspace.com/nyxspace/MathSpec/celestial/eclipse/) for modeling details.
    ///
    /// :type back_frame: Frame
    /// :type front_frame: Frame
    /// :type observer: Orbit
    /// :type ab_corr: Aberration, optional
    /// :rtype: Occultation
    #[pyo3(name = "occultation", signature=(
        back_frame,
        front_frame,
        observer,
        ab_corr=None,
    ))]
    fn py_occultation(
        &self,
        back_frame: Frame,
        front_frame: Frame,
        observer: Orbit,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<Occultation> {
        self.occultation(back_frame, front_frame, observer, ab_corr)
    }

    /// Computes the solar eclipsing of the observer due to the eclipsing_frame.
    ///
    /// This function calls `occultation` where the back object is the Sun in the J2000 frame, and the front object
    /// is the provided eclipsing frame.
    ///
    /// :type eclipsing_frame: Frame
    /// :type observer: Orbit
    /// :type ab_corr: Aberration, optional
    /// :rtype: Occultation
    #[pyo3(name = "solar_eclipsing", signature=(
        eclipsing_frame,
        observer,
        ab_corr=None,
    ))]
    fn py_solar_eclipsing(
        &self,
        eclipsing_frame: Frame,
        observer: Orbit,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<Occultation> {
        self.solar_eclipsing(eclipsing_frame, observer, ab_corr)
    }

    /// Computes the solar eclipsing of all the observers due to the eclipsing_frame, computed in parallel under the hood.
    ///
    /// Note: if any computation fails, the error will be printed to the stderr.
    /// Note: the output AER will be chronologically sorted, regardless of transmitter.
    ///
    /// Refer to [solar_eclipsing] for details.
    ///
    /// :type eclipsing_frame: Frame
    /// :type observers: typing.List[Orbit]
    /// :type ab_corr: Aberration, optional
    /// :type suppress_error: bool, optional
    /// :rtype: typing.List[Occultation]
    #[pyo3(name = "solar_eclipsing_many", signature=(
        eclipsing_frame,
        observers,
        ab_corr=None,
        suppress_error=None,
    ))]
    fn py_solar_eclipsing_many(
        &self,
        py: Python,
        eclipsing_frame: Frame,
        observers: Vec<Orbit>,
        ab_corr: Option<Aberration>,
        suppress_error: Option<bool>,
    ) -> Vec<Occultation> {
        let suppress_error = suppress_error.unwrap_or_default();
        py.detach(|| {
            let mut rslt = observers
                .par_iter()
                .filter_map(|observer| {
                    self.solar_eclipsing(eclipsing_frame, *observer, ab_corr)
                        .map_or_else(
                            |e| {
                                if !suppress_error {
                                    eprintln!("{e}");
                                }
                                None
                            },
                            Some,
                        )
                })
                .collect::<Vec<Occultation>>();
            rslt.sort_by_key(|aer| aer.epoch);
            rslt
        })
    }

    /// Computes the Beta angle (β) for a given orbital state, in degrees. A Beta angle of 0° indicates that the orbit plane is edge-on to the Sun, leading to maximum eclipse time. Conversely, a Beta angle of +90° or -90° means the orbit plane is face-on to the Sun, resulting in continuous sunlight exposure and no eclipses.
    ///
    /// The Beta angle (β) is defined as the angle between the orbit plane of a spacecraft and the vector from the central body (e.g., Earth) to the Sun. In simpler terms, it measures how much of the time a satellite in orbit is exposed to direct sunlight.
    /// The mathematical formula for the Beta angle is: β=arcsin(h⋅usun​)
    /// Where:
    /// - h is the unit vector of the orbital momentum.
    /// - usun​ is the unit vector pointing from the central body to the Sun.
    ///
    /// Original code from GMAT, <https://github.com/ChristopherRabotin/GMAT/blob/GMAT-R2022a/src/gmatutil/util/CalculationUtilities.cpp#L209-L219>
    ///
    /// :type state: Orbit
    /// :type ab_corr: Aberration, optional
    /// :rtype: float
    #[pyo3(name = "beta_angle_deg", signature=(
        state,
        ab_corr=None,
    ))]
    fn py_beta_angle_deg(&self, state: Orbit, ab_corr: Option<Aberration>) -> AlmanacResult<f64> {
        self.beta_angle_deg(state, ab_corr)
    }

    /// Returns the Cartesian state needed to transform the `from_frame` to the `to_frame`.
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
    ///
    /// :type target_frame: Frame
    /// :type observer_frame: Frame
    /// :type epoch: Epoch
    /// :type ab_corr: Aberration, optional
    /// :rtype: Orbit
    #[pyo3(name = "transform", signature=(
        target_frame,
        observer_frame,
        epoch,
        ab_corr=None,
    ))]
    #[allow(deprecated)]
    fn py_transform(
        &self,
        py: Python,
        target_frame: Frame,
        observer_frame: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        let warning_type = py.get_type::<PyDeprecationWarning>();
        PyErr::warn(
            py,
            &warning_type,
            c"`transform` is deprecated, use state_of instead.",
            1,
        )
        .map_err(|e| AlmanacError::PythonInternal { err: e.to_string() })?;
        self.transform(target_frame, observer_frame, epoch, ab_corr)
    }

    /// Returns a chronologically sorted list of the Cartesian states that transform the `from_frame` to the `to_frame` for each epoch of the time series, computed in parallel under the hood.
    /// Note: if any transformation fails, the error will be printed to the stderr.
    ///
    /// Refer to [transform] for details.
    ///
    /// :type target_frame: Frame
    /// :type observer_frame: Frame
    /// :type time_series: TimeSeries
    /// :type ab_corr: Aberration, optional
    /// :type suppress_error: bool, optional
    /// :rtype: typing.List[Orbit]
    #[pyo3(name = "transform_many", signature=(
        target_frame,
        observer_frame,
        time_series,
        ab_corr=None,
        suppress_error=None,
    ))]
    #[allow(deprecated)]
    fn py_transform_many(
        &self,
        py: Python,
        target_frame: Frame,
        observer_frame: Frame,
        time_series: TimeSeries,
        ab_corr: Option<Aberration>,
        suppress_error: Option<bool>,
    ) -> Vec<CartesianState> {
        let suppress_error = suppress_error.unwrap_or_default();

        let warning_type = py.get_type::<PyDeprecationWarning>();
        if let Err(e) = PyErr::warn(
            py,
            &warning_type,
            c"`transform_many` is deprecated, use state_of_many instead.",
            1,
        ) && !suppress_error
        {
            eprintln!("{e}")
        }

        py.detach(|| {
            let mut states = time_series
                .par_bridge()
                .filter_map(|epoch| {
                    self.transform(target_frame, observer_frame, epoch, ab_corr)
                        .map_or_else(
                            |e| {
                                if !suppress_error {
                                    eprintln!("{e}");
                                }
                                None
                            },
                            Some,
                        )
                })
                .collect::<Vec<CartesianState>>();
            states.sort_by_key(|state| state.epoch);
            states
        })
    }

    /// Returns the provided state as seen from the observer frame, given the aberration.
    ///
    /// :type state: Orbit
    /// :type observer_frame: Frame
    /// :type ab_corr: Aberration, optional
    /// :rtype: Orbit
    #[pyo3(name = "transform_to", signature=(
        state,
        observer_frame,
        ab_corr=None,
    ))]
    fn py_transform_to(
        &self,
        state: CartesianState,
        observer_frame: Frame,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        self.transform_to(state, observer_frame, ab_corr)
    }

    /// Returns a chronologically sorted list of the provided states as seen from the observer frame, given the aberration.
    /// Note: if any transformation fails, the error will be printed to the stderr.
    /// Note: the input ordering is lost: the output states will not be in the same order as the input states if these are not chronologically sorted!
    ///
    /// Refer to [transform_to] for details.
    ///
    /// :type states: typing.List[Orbit]
    /// :type observer_frame: Frame
    /// :type ab_corr: Aberration, optional
    /// :type suppress_error: bool, optional
    /// :rtype: typing.List[Orbit]
    #[pyo3(name = "transform_many_to", signature=(
        states,
        observer_frame,
        ab_corr=None,
        suppress_error=None,
    ))]
    fn py_transform_many_to(
        &self,
        py: Python,
        states: Vec<CartesianState>,
        observer_frame: Frame,
        ab_corr: Option<Aberration>,
        suppress_error: Option<bool>,
    ) -> Vec<CartesianState> {
        let suppress_error = suppress_error.unwrap_or_default();
        py.detach(|| {
            let mut rslt = states
                .par_iter()
                .filter_map(|state| {
                    self.transform_to(*state, observer_frame, ab_corr)
                        .map_or_else(
                            |e| {
                                if !suppress_error {
                                    eprintln!("{e}");
                                }
                                None
                            },
                            Some,
                        )
                })
                .collect::<Vec<CartesianState>>();
            rslt.sort_by_key(|state| state.epoch);
            rslt
        })
    }

    /// Returns the Cartesian state of the object as seen from the provided observer frame (essentially `spkezr`).
    ///
    /// # Note
    /// The units will be those of the underlying ephemeris data (typically km and km/s)
    ///
    /// :type target_id: int
    /// :type observer_frame: Frame
    /// :type epoch: Epoch
    /// :type ab_corr: Aberration, optional
    /// :rtype: Orbit
    #[pyo3(name = "state_of", signature=(
        target_id,
        observer_frame,
        epoch,
        ab_corr=None,
    ))]
    fn py_state_of(
        &self,
        target_id: NaifId,
        observer_frame: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        self.state_of(target_id, observer_frame, epoch, ab_corr)
    }

    /// Returns a chronologically sorted list of the Cartesian states that have the position of `target_id` as seen from the `observer` for each epoch of the time series, computed in parallel under the hood.
    /// Note: if any transformation fails, the error will be printed to the stderr.
    ///
    /// Refer to [transform] for details.
    ///
    /// :type target_id: int
    /// :type observer: Frame
    /// :type time_series: TimeSeries
    /// :type ab_corr: Aberration, optional
    /// :type suppress_error: bool, optional
    /// :rtype: typing.List[Orbit]
    #[pyo3(name = "state_of_many", signature=(
        target_id,
        observer,
        time_series,
        ab_corr=None,
        suppress_error=None,
    ))]
    #[allow(deprecated)]
    fn py_state_of_many(
        &self,
        py: Python,
        target_id: NaifId,
        observer: Frame,
        time_series: TimeSeries,
        ab_corr: Option<Aberration>,
        suppress_error: Option<bool>,
    ) -> Vec<CartesianState> {
        let suppress_error = suppress_error.unwrap_or_default();

        py.detach(|| {
            let mut states = time_series
                .par_bridge()
                .filter_map(|epoch| {
                    self.state_of(target_id, observer, epoch, ab_corr)
                        .map_or_else(
                            |e| {
                                if !suppress_error {
                                    eprintln!("{e}");
                                }
                                None
                            },
                            Some,
                        )
                })
                .collect::<Vec<CartesianState>>();
            states.sort_by_key(|state| state.epoch);
            states
        })
    }

    /// Alias fo SPICE's `spkezr` where the inputs must be the NAIF IDs of the objects and frames with the caveat that the aberration is moved to the last positional argument.
    ///
    /// :type target: int
    /// :type epoch: Epoch
    /// :type frame: int
    /// :type observer: int
    /// :type ab_corr: Aberration, optional
    /// :rtype: Orbit
    #[pyo3(name = "spk_ezr", signature=(
        target,
        epoch,
        frame,
        observer,
        ab_corr=None,
    ))]
    fn py_spk_ezr(
        &self,
        target: NaifId,
        epoch: Epoch,
        frame: NaifId,
        observer: NaifId,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        self.spk_ezr(target, epoch, frame, observer, ab_corr)
    }

    /// Returns the Cartesian state with ZERO velocity of the target id as seen from the provided observer frame (essentially `spkpos`).
    ///
    /// # Note
    /// The units will be those of the underlying ephemeris data (typically km and km/s)
    ///
    /// :type target_id: int
    /// :type observer_frame: Frame
    /// :type epoch: Epoch
    /// :type ab_corr: Aberration, optional
    /// :rtype: Orbit
    #[pyo3(name = "position_of", signature=(
        target_id,
        observer_frame,
        epoch,
        ab_corr=None,
    ))]
    fn py_position_of(
        &self,
        target_id: NaifId,
        observer_frame: Frame,
        epoch: Epoch,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<CartesianState> {
        self.position_of(target_id, observer_frame, epoch, ab_corr)
    }

    /// Returns a chronologically sorted list of the Cartesian states with ZERO velocity that have the position of `target_id` as seen from the `observer` for each epoch of the time series, computed in parallel under the hood.
    /// Note: if any transformation fails, the error will be printed to the stderr.
    ///
    /// Refer to [position_of] for details.
    ///
    /// :type target_id: int
    /// :type observer: Frame
    /// :type time_series: TimeSeries
    /// :type ab_corr: Aberration, optional
    /// :type suppress_error: bool, optional
    /// :rtype: typing.List[Orbit]
    #[pyo3(name = "position_of_many", signature=(
        target_id,
        observer,
        time_series,
        ab_corr=None,
        suppress_error=None,
    ))]
    #[allow(deprecated)]
    fn py_position_of_many(
        &self,
        py: Python,
        target_id: NaifId,
        observer: Frame,
        time_series: TimeSeries,
        ab_corr: Option<Aberration>,
        suppress_error: Option<bool>,
    ) -> Vec<CartesianState> {
        let suppress_error = suppress_error.unwrap_or_default();

        py.detach(|| {
            let mut states = time_series
                .par_bridge()
                .filter_map(|epoch| {
                    self.position_of(target_id, observer, epoch, ab_corr)
                        .map_or_else(
                            |e| {
                                if !suppress_error {
                                    eprintln!("{e}");
                                }
                                None
                            },
                            Some,
                        )
                })
                .collect::<Vec<CartesianState>>();
            states.sort_by_key(|state| state.epoch);
            states
        })
    }
    /// Returns the 6x6 DCM needed to rotation the `from_frame` to the `to_frame`.
    ///
    /// # Warning
    /// This function only performs the rotation and no translation whatsoever. Use the `transform_from_to` function instead to include rotations.
    ///
    /// # Note
    /// This function performs a recursion of no more than twice the MAX_TREE_DEPTH.
    ///
    /// :type from_frame: Frame
    /// :type to_frame: Frame
    /// :type epoch: Epoch
    /// :rtype: DCM
    #[pyo3(name = "rotate", signature=(
        from_frame,
        to_frame,
        epoch,
    ))]
    pub fn py_rotate(
        &self,
        from_frame: Frame,
        to_frame: Frame,
        epoch: Epoch,
    ) -> Result<DCM, OrientationError> {
        self.rotate(from_frame, to_frame, epoch)
    }

    /// Rotates the provided Cartesian state into the requested observer frame
    ///
    /// **WARNING:** This function only performs the translation and no rotation _whatsoever_. Use the `transform_to` function instead to include rotations.
    ///
    /// :type state: Orbit
    /// :type observer_frame: Frame
    /// :rtype: Orbit
    #[pyo3(name = "rotate_to", signature=(
        state,
        observer_frame,
    ))]
    pub fn py_rotate_to(
        &self,
        state: CartesianState,
        observer_frame: Frame,
    ) -> Result<CartesianState, OrientationError> {
        self.rotate_to(state, observer_frame)
    }

    /// Returns the angular velocity vector in rad/s of the from_frame wrt to the to_frame.
    ///
    /// This can be used to compute the angular velocity of the Earth ITRF93 frame with respect to the J2000 frame for example.
    ///
    /// :type from_frame: Frame
    /// :type to_frame: Frame
    /// :type epoch: Epoch
    /// :rtype: numpy.ndarray
    #[pyo3(name="angular_velocity_rad_s", signature=(from_frame, to_frame, epoch))]
    pub fn py_angular_velocity_rad_s<'py>(
        &self,
        py: Python<'py>,
        from_frame: Frame,
        to_frame: Frame,
        epoch: Epoch,
    ) -> Result<Bound<'py, PyArray1<f64>>, OrientationError> {
        let data: Vec<f64> = self
            .angular_velocity_rad_s(from_frame, to_frame, epoch)?
            .iter()
            .copied()
            .collect();

        let omega = Array1::from_shape_vec((3,), data)
            .expect("angular velocity is always a 3-element vector");

        Ok(PyArray1::<f64>::from_owned_array(py, omega))
    }

    /// Returns the angular velocity vector in rad/s of the from_frame wrt to the J2000 frame.
    ///
    /// :type from_frame: Frame
    /// :type epoch: Epoch
    /// :rtype: numpy.ndarray
    #[pyo3(name = "angular_velocity_wrt_j2000_rad_s", signature = (from_frame, epoch))]
    pub fn py_angular_velocity_wrt_j2000_rad_s<'py>(
        &self,
        py: Python<'py>,
        from_frame: Frame,
        epoch: Epoch,
    ) -> Result<Bound<'py, PyArray1<f64>>, OrientationError> {
        self.py_angular_velocity_rad_s(py, from_frame, from_frame.with_orient(J2000), epoch)
    }

    /// Returns the angular velocity vector in rad/s of the from_frame wrt to the ICRS frame.
    ///
    /// :type from_frame: Frame
    /// :type epoch: Epoch
    /// :rtype: numpy.ndarray
    #[pyo3(name = "angular_velocity_wrt_icrs_rad_s", signature = (from_frame, epoch))]
    pub fn py_angular_velocity_wrt_icrs_rad_s<'py>(
        &self,
        py: Python<'py>,
        from_frame: Frame,
        epoch: Epoch,
    ) -> Result<Bound<'py, PyArray1<f64>>, OrientationError> {
        self.py_angular_velocity_rad_s(py, from_frame, from_frame.with_orient(ICRS), epoch)
    }

    /// Returns the angular velocity vector in deg/s of the from_frame wrt to the to_frame.
    ///
    /// This can be used to compute the angular velocity of the Earth ITRF93 frame with respect to the J2000 frame for example.
    ///
    /// :type from_frame: Frame
    /// :type to_frame: Frame
    /// :type epoch: Epoch
    /// :rtype: numpy.ndarray
    #[pyo3(name="angular_velocity_deg_s", signature=(from_frame, to_frame, epoch))]
    pub fn py_angular_velocity_deg_s<'py>(
        &self,
        py: Python<'py>,
        from_frame: Frame,
        to_frame: Frame,
        epoch: Epoch,
    ) -> Result<Bound<'py, PyArray1<f64>>, OrientationError> {
        let data: Vec<f64> = self
            .angular_velocity_deg_s(from_frame, to_frame, epoch)?
            .iter()
            .copied()
            .collect();

        let omega = Array1::from_shape_vec((3,), data)
            .expect("angular velocity is always a 3-element vector");

        Ok(PyArray1::<f64>::from_owned_array(py, omega))
    }

    /// Returns the angular velocity vector in deg/s of the from_frame wrt to the J2000 frame.
    ///
    /// :type from_frame: Frame
    /// :type epoch: Epoch
    /// :rtype: numpy.ndarray
    #[pyo3(name = "angular_velocity_wrt_j2000_deg_s", signature = (from_frame, epoch))]
    pub fn py_angular_velocity_wrt_j2000_deg_s<'py>(
        &self,
        py: Python<'py>,
        from_frame: Frame,
        epoch: Epoch,
    ) -> Result<Bound<'py, PyArray1<f64>>, OrientationError> {
        self.py_angular_velocity_deg_s(py, from_frame, from_frame.with_orient(J2000), epoch)
    }

    /// Returns the angular velocity vector in deg/s of the from_frame wrt to the ICRS frame.
    ///
    /// :type from_frame: Frame
    /// :type epoch: Epoch
    /// :rtype: numpy.ndarray
    #[pyo3(name = "angular_velocity_wrt_icrs_deg_s", signature = (from_frame, epoch))]
    pub fn py_angular_velocity_wrt_icrs_deg_s<'py>(
        &self,
        py: Python<'py>,
        from_frame: Frame,
        epoch: Epoch,
    ) -> Result<Bound<'py, PyArray1<f64>>, OrientationError> {
        self.py_angular_velocity_deg_s(py, from_frame, from_frame.with_orient(ICRS), epoch)
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), and range (in kilometers) of the
    /// receiver state (`rx`) seen from the location ID (as transmitter state, once converted into the SEZ frame of the transmitter.
    /// Refer to [azimuth_elevation_range_sez] for algorithm details.
    ///
    /// :type rx: Orbit
    /// :type location_id: int
    /// :type obstructing_body: Frame, optional
    /// :type ab_corr: Aberration, optional
    /// :rtype: AzElRange
    #[pyo3(name="azimuth_elevation_range_sez_from_location_id", signature=(rx, location_id, obstructing_body=None, ab_corr=None))]
    pub fn py_azimuth_elevation_range_sez_from_location_id(
        &self,
        rx: Orbit,
        location_id: i32,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        self.azimuth_elevation_range_sez_from_location_id(
            rx,
            location_id,
            obstructing_body,
            ab_corr,
        )
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), and range (in kilometers) of the
    /// receiver state (`rx`) seen from the location ID (as transmitter state, once converted into the SEZ frame of the transmitter.
    /// Refer to [azimuth_elevation_range_sez] for algorithm details.
    ///
    /// :type rx: Orbit
    /// :type location_name: str
    /// :type obstructing_body: Frame, optional
    /// :type ab_corr: Aberration, optional
    /// :rtype: AzElRange
    #[pyo3(name="azimuth_elevation_range_sez_from_location_name", signature=(rx, location_name, obstructing_body=None, ab_corr=None))]
    pub fn py_azimuth_elevation_range_sez_from_location_name(
        &self,
        rx: Orbit,
        location_name: &str,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        self.azimuth_elevation_range_sez_from_location_name(
            rx,
            location_name,
            obstructing_body,
            ab_corr,
        )
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), and range (in kilometers) of the
    /// receiver state (`rx`) seen from the provided location (as transmitter state, once converted into the SEZ frame of the transmitter.
    /// Refer to [azimuth_elevation_range_sez] for algorithm details.
    /// Location terrain masks are always applied, i.e. if the terrain masks the object, all data is set to f64::NAN, unless specified otherwise in the Location.
    ///
    /// :type rx: Orbit
    /// :type location: Location
    /// :type obstructing_body: Frame, optional
    /// :type ab_corr: Aberration, optional
    /// :rtype: AzElRange
    #[pyo3(name="azimuth_elevation_range_sez_from_location", signature=(rx, location, obstructing_body=None, ab_corr=None))]
    pub fn py_azimuth_elevation_range_sez_from_location(
        &self,
        rx: Orbit,
        location: Location,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        self.azimuth_elevation_range_sez_from_location(rx, location, obstructing_body, ab_corr)
    }

    /// Returns the Location from its ID, searching through all loaded location datasets in reverse order.
    ///
    /// :type id: int
    /// :rtype: Location
    #[pyo3(name = "location_from_id")]
    pub fn py_location_from_id(&self, id: i32) -> AlmanacResult<Location> {
        self.location_from_id(id)
    }

    /// Returns the Location from its name, searching through all loaded location datasets in reverse order.
    ///
    /// :type name: str
    /// :rtype: Location
    #[pyo3(name = "location_from_name")]
    pub fn py_location_from_name(&self, name: &str) -> AlmanacResult<Location> {
        self.location_from_name(name)
    }

    /// Returns a list of all location IDs present in the loaded location datasets, searching in reverse order of datasets loaded.
    ///
    /// :rtype: typing.List[int]
    #[pyo3(name = "location_ids")]
    pub fn py_location_ids(&self) -> Vec<i32> {
        self.location_ids()
    }

    /// Returns a list of all location names present in the loaded location datasets, searching in reverse order of datasets loaded.
    ///
    /// :rtype: typing.List[str]
    #[pyo3(name = "location_names")]
    pub fn py_location_names(&self) -> Vec<String> {
        self.location_names()
    }

    /// Inserts the provided location info, as a DhallSetEntry, into the Almanac. Use this to build a location kernel in memory.
    /// Set the optional parameter `replace` to True to replace any preexisting location with this ID.
    /// If replace is unset or false, and the location ID is already taken, this function will raise an error.
    ///
    /// :type location: LocationDhallSetEntry
    /// :type replace: bool, optional
    /// :rtype: None
    #[pyo3(name = "insert_location", signature=(location, replace=None))]
    pub fn py_insert_location(
        &mut self,
        mut location: LocationDhallSetEntry,
        replace: Option<bool>,
    ) -> AlmanacResult<()> {
        let replace = replace.unwrap_or_default();

        if let Some(loc_id) = location.id {
            if !replace && self.location_from_id(loc_id).is_ok() {
                return Err(AlmanacError::GenericError {
                    err: format!("location with id {loc_id} already defined"),
                });
            }
            location.value.sanitize_mask();
            // Create a fresh dataset
            let mut loc_dataset = LocationDataSet::default();
            loc_dataset
                .push(
                    location.value.clone(),
                    location.id,
                    match location.alias.as_ref() {
                        Some(s) => Some(s.as_str()),
                        None => None,
                    },
                )
                .map_err(|e| AlmanacError::GenericError { err: e.to_string() })?;

            self.location_data
                .insert(Epoch::now().unwrap_or_default().to_string(), loc_dataset);
            Ok(())
        } else {
            Err(AlmanacError::GenericError {
                err: "location must define an ID".to_string(),
            })
        }
    }
}
