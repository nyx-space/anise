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
    astro::{Aberration, AzElRange, aberration::stellar_aberration},
    constants::SPEED_OF_LIGHT_KM_S,
    constants::{frames::SSB_ICRS, orientations::ICRS},
    ephemerides::{EphemerisError, EphemerisPhysicsSnafu},
    errors::{AlmanacError, EphemerisSnafu, PhysicsError},
    frames::Frame,
    math::Vector3,
    math::angles::{between_0_360, between_pm_180},
    prelude::Orbit,
    structure::{dataset::DataSetError, location::Location, lookuptable::LutError},
};

use super::Almanac;
use crate::errors::AlmanacResult;

use hifitime::{Duration, Epoch, TimeUnits};
use log::warn;

use snafu::ResultExt;

impl Almanac {
    /// Returns the Location from its ID, searching through all loaded location datasets in reverse order.
    pub fn location_from_id(&self, id: i32) -> AlmanacResult<Location> {
        for data in self.location_data.values().rev() {
            if let Ok(datum) = data.get_by_id(id) {
                return Ok(datum);
            }
        }

        Err(AlmanacError::TLDataSet {
            action: "AER for location",
            source: Box::new(DataSetError::DataSetLut {
                action: "seeking location by ID",
                source: LutError::UnknownId { id },
            }),
        })
    }

    /// Returns a list of all location IDs present in the loaded location datasets, searching in reverse order of datasets loaded.
    pub fn location_ids(&self) -> Vec<i32> {
        let mut ids = Vec::new();
        for data in self.location_data.values().rev() {
            for id in data.lut.by_id.keys() {
                ids.push(*id);
            }
        }
        ids
    }

    /// Returns a list of all location names present in the loaded location datasets, searching in reverse order of datasets loaded.
    pub fn location_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for data in self.location_data.values().rev() {
            for name in data.lut.by_name.keys() {
                names.push(name.clone());
            }
        }
        names
    }

    /// Returns the Location from its name, searching through all loaded location datasets in reverse order.
    pub fn location_from_name(&self, name: &str) -> AlmanacResult<Location> {
        for data in self.location_data.values().rev() {
            if let Ok(datum) = data.get_by_name(name) {
                return Ok(datum);
            }
        }

        Err(AlmanacError::TLDataSet {
            action: "AER for location",
            source: Box::new(DataSetError::DataSetLut {
                action: "seeking location by name",
                source: LutError::UnknownName {
                    name: name.to_string(),
                },
            }),
        })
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
    pub fn azimuth_elevation_range_sez(
        &self,
        rx: Orbit,
        tx: Orbit,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        if tx.epoch != rx.epoch {
            return Err(AlmanacError::Ephemeris {
                action: "",
                source: Box::new(EphemerisError::EphemerisPhysics {
                    action: "computing AER",
                    source: PhysicsError::EpochMismatch {
                        action: "computing AER",
                        epoch1: tx.epoch,
                        epoch2: rx.epoch,
                    },
                }),
            });
        }

        let mut obstructed_by = None;
        if let Some(obstructing_body) = obstructing_body
            && self.line_of_sight_obstructed(tx, rx, obstructing_body, ab_corr)?
        {
            obstructed_by = Some(obstructing_body);
        }

        // Compute the SEZ DCM
        // SEZ DCM is topo to fixed
        let sez_dcm = tx
            .dcm_from_topocentric_to_body_fixed()
            .context(EphemerisPhysicsSnafu { action: "" })
            .context(EphemerisSnafu {
                action: "computing SEZ DCM for AER",
            })?;

        let tx_sez = (sez_dcm.transpose() * tx)
            .context(EphemerisPhysicsSnafu { action: "" })
            .context(EphemerisSnafu {
                action: "transforming transmitter to SEZ",
            })?;

        // Convert the receiver into the body fixed transmitter frame.
        let rx_in_tx_frame = self.transform_to(rx, tx.frame, ab_corr)?;
        // Convert into SEZ frame
        let rx_sez = (sez_dcm.transpose() * rx_in_tx_frame)
            .context(EphemerisPhysicsSnafu { action: "" })
            .context(EphemerisSnafu {
                action: "transforming received to SEZ",
            })?;

        // Convert receiver into the transmitter frame
        let rx_in_tx_frame = self.transform_to(rx, tx.frame, ab_corr)?;

        // Compute the range ρ in the SEZ frame for az/el
        let rho_sez = rx_sez.radius_km - tx_sez.radius_km;
        // And in the body-fixed transmitter frame for range and range-rate.
        // While the norms of these vectors are identical, we need the exact vectors themselves for the range rate calculation.
        let rho_tx_frame = rx_in_tx_frame.radius_km - tx.radius_km;

        // Compute the range-rate \dot ρ. The transmitter is an arbitrary state, so its own
        // velocity has to be removed to compute the relative velocity.
        let rho_dot_tx_frame = rx_in_tx_frame.velocity_km_s - tx.velocity_km_s;
        let range_rate_km_s = rho_tx_frame.dot(&rho_dot_tx_frame) / rho_tx_frame.norm();

        // Finally, compute the elevation (math is the same as declination)
        // Source: Vallado, section 4.4.3
        // Only the sine is needed as per Vallado, and the formula is the same as the declination
        // because we're in the SEZ frame.
        let elevation_deg = between_pm_180((rho_sez.z / rho_sez.norm()).asin().to_degrees());
        if (elevation_deg - 90.0).abs() < 1e-6 {
            warn!("object nearly overhead (el = {elevation_deg:.6} deg), azimuth may be incorrect");
        }
        // For the elevation, we need to perform a quadrant check because it's measured from 0 to 360 degrees.
        let azimuth_deg = between_0_360((rho_sez.y.atan2(-rho_sez.x)).to_degrees());

        let range_km = rho_sez.norm();
        let light_time = if range_km.is_finite() {
            (range_km / SPEED_OF_LIGHT_KM_S).seconds()
        } else {
            Duration::ZERO
        };

        Ok(AzElRange {
            epoch: tx.epoch,
            azimuth_deg,
            elevation_deg,
            range_km,
            range_rate_km_s,
            obstructed_by,
            mask_deg: None,
            light_time,
        })
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), and range (in kilometers) of the
    /// receiver state (`rx`) seen from the location ID (as transmitter state, once converted into the SEZ frame of the transmitter.
    /// Refer to [azimuth_elevation_range_sez] for algorithm details.
    pub fn azimuth_elevation_range_sez_from_location_id(
        &self,
        rx: Orbit,
        location_id: i32,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        let location = self.location_from_id(location_id)?;
        self.azimuth_elevation_range_sez_from_location(rx, location, obstructing_body, ab_corr)
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), and range (in kilometers) of the
    /// receiver state (`rx`) seen from the location ID (as transmitter state, once converted into the SEZ frame of the transmitter.
    /// Refer to [azimuth_elevation_range_sez] for algorithm details.
    pub fn azimuth_elevation_range_sez_from_location_name(
        &self,
        rx: Orbit,
        location_name: &str,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        let location = self.location_from_name(location_name)?;
        self.azimuth_elevation_range_sez_from_location(rx, location, obstructing_body, ab_corr)
    }

    /// Computes the azimuth (in degrees), elevation (in degrees), range (in kilometers), and range-rate (in km/s) of the
    /// receiver state (`rx`) seen from the provided location (as transmitter state, once converted into the SEZ frame of the transmitter.
    /// Refer to [azimuth_elevation_range_sez] for algorithm details.
    /// Location terrain masks are always applied, i.e. if the terrain masks the object, unless specified otherwise in the Location.
    /// Use the elevation_above_mask_deg() method to check if the object is obstructed by the terrain.
    pub fn azimuth_elevation_range_sez_from_location(
        &self,
        rx: Orbit,
        location: Location,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange> {
        let epoch = rx.epoch;
        // If loading the frame data fails, stop here because the flatenning ratio must be defined.
        let from_frame =
            self.frame_info(location.frame)
                .map_err(|e| AlmanacError::GenericError {
                    err: format!("{e} when fetching {} frame data", location.frame),
                })?;

        // Build the state of this orbit
        match Orbit::try_latlongalt(
            location.latitude_deg,
            location.longitude_deg,
            location.height_km,
            epoch,
            from_frame,
        ) {
            Ok(tx) => self
                .azimuth_elevation_range_sez(rx, tx, obstructing_body, ab_corr)
                .map(|mut aer| {
                    // Set the elevation mask at this azimuth, if desired
                    if !location.terrain_mask_ignored {
                        aer.mask_deg =
                            Some(location.elevation_mask_at_azimuth_deg(aer.azimuth_deg));
                    }
                    // Return the mutated aer
                    aer
                }),
            Err(source) => Err(AlmanacError::Ephemeris {
                action: "AER from location: could not build transmitter state",
                source: Box::new(EphemerisError::EphemerisPhysics {
                    action: "try_latlongalt_omega",
                    source,
                }),
            }),
        }
    }

    /// Computes the azimuth, elevation, range, and range-rate of a moving target (`eval_rx`)
    /// seen from the transmitter/observer state (`tx`), using one-way Picard light-time iteration
    /// when `ab_corr` is `Some`. Use this for light-time correction AER when not a location.
    ///
    /// When `ab_corr` is `None`, this evaluates `eval_rx(tx.epoch)` once and delegates directly to
    /// [`azimuth_elevation_range_sez`](Self::azimuth_elevation_range_sez).
    ///
    /// # Note
    /// `eval_rx` must return the geometric (un-aberrated) state of the target at the requested
    /// epoch so that light-time is not applied twice.
    pub fn azimuth_elevation_range_sez_picard<F>(
        &self,
        tx: Orbit,
        eval_rx: F,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange>
    where
        F: Fn(Epoch) -> AlmanacResult<Orbit>,
    {
        if let Some(ab_corr) = ab_corr {
            let leg = self.solve_one_way_picard(tx, eval_rx, ab_corr, false)?;

            let (r_obs_icrf_km, v_obs_icrf_km_s, r_tgt_icrf_km, v_tgt_icrf_km_s, lt_sign) =
                if ab_corr.transmit_mode {
                    (
                        leg.r_start_icrf_km,
                        leg.v_start_icrf_km_s,
                        leg.r_end_icrf_km,
                        leg.v_end_icrf_km_s,
                        1.0,
                    )
                } else {
                    (
                        leg.r_end_icrf_km,
                        leg.v_end_icrf_km_s,
                        leg.r_start_icrf_km,
                        leg.v_start_icrf_km_s,
                        -1.0,
                    )
                };

            // Check line-of-sight obstruction before stellar aberration, evaluating the obstructing
            // body at the epoch when the photon passes it (`epoch_ob = tx.epoch + lt_sign * tau_ob`,
            // e.g. ~1.3 s before ground reception for a lunar orbiter).
            let mut obstructed_by = None;
            if let Some(obstructing_body) = obstructing_body {
                let mut epoch_ob = tx.epoch;
                let mut r_ob_icrf_km = Vector3::zeros();
                let ob_iters = if ab_corr.converged { 3 } else { 1 };
                for _ in 0..=ob_iters {
                    r_ob_icrf_km = self
                        .translate(
                            obstructing_body.ephemeris_id,
                            SSB_ICRS,
                            epoch_ob,
                            false,
                            None,
                        )
                        .context(EphemerisSnafu {
                            action: "computing obstructing body state for AER",
                        })?
                        .radius_km;
                    let tau_ob_s = (r_ob_icrf_km - r_obs_icrf_km).norm() / SPEED_OF_LIGHT_KM_S;
                    epoch_ob = tx.epoch + (lt_sign * tau_ob_s).seconds();
                }

                let ob_icrs = obstructing_body.with_orient(ICRS);
                let r_tgt_ob_km = r_tgt_icrf_km - r_ob_icrf_km;
                let r_obs_ob_km = r_obs_icrf_km - r_ob_icrf_km;
                let obs_wrt_ob = Orbit::new(
                    r_obs_ob_km.x,
                    r_obs_ob_km.y,
                    r_obs_ob_km.z,
                    0.0,
                    0.0,
                    0.0,
                    tx.epoch,
                    ob_icrs,
                );
                let tgt_wrt_ob = Orbit::new(
                    r_tgt_ob_km.x,
                    r_tgt_ob_km.y,
                    r_tgt_ob_km.z,
                    0.0,
                    0.0,
                    0.0,
                    tx.epoch,
                    ob_icrs,
                );
                if self.line_of_sight_obstructed(obs_wrt_ob, tgt_wrt_ob, ob_icrs, None)? {
                    obstructed_by = Some(obstructing_body);
                }
            }

            // Build the apparent SSB_ICRS state at tx.epoch (same dlt/stellar formulation as translate)
            // and delegate rotation, SEZ projection, and az/el calculation to azimuth_elevation_range_sez.
            let mut rho_icrf_km = r_tgt_icrf_km - r_obs_icrf_km;
            let range_km = rho_icrf_km.norm();
            let (vel_icrf_app_km_s, range_rate_km_s) = if range_km > 0.0 {
                let inv_c_r = 1.0 / (SPEED_OF_LIGHT_KM_S * range_km);
                let r_dot_v_rel = rho_icrf_km.dot(&(v_tgt_icrf_km_s - v_obs_icrf_km_s));
                let r_dot_v_tgt_km_s = rho_icrf_km.dot(&v_tgt_icrf_km_s);
                let dlt = (inv_c_r * r_dot_v_rel) / (1.0 - lt_sign * r_dot_v_tgt_km_s * inv_c_r);
                (
                    v_tgt_icrf_km_s * (1.0 + lt_sign * dlt),
                    dlt * SPEED_OF_LIGHT_KM_S,
                )
            } else {
                (v_tgt_icrf_km_s, f64::NAN)
            };

            if ab_corr.stellar && range_km > 0.0 {
                // Importantly, we do not modify the range or range-rate after we account for the stellar aberration.
                // Stellar aberration only affects angles, think of the "running in the rain" analogy: you tilt your
                // umbrella to for the droplets of water to hit it straight-on, but it does not change the distance
                // that they traveled.
                rho_icrf_km = stellar_aberration(rho_icrf_km, v_obs_icrf_km_s, ab_corr)
                    .context(EphemerisPhysicsSnafu {
                        action: "computing stellar aberration for AER",
                    })
                    .context(EphemerisSnafu {
                        action: "computing AER with light time",
                    })?;
            }

            // Apparent position in ICRF
            let pos_icrf_app_km = r_obs_icrf_km + rho_icrf_km;
            let apparent_rx = Orbit::new(
                pos_icrf_app_km.x,
                pos_icrf_app_km.y,
                pos_icrf_app_km.z,
                vel_icrf_app_km_s.x,
                vel_icrf_app_km_s.y,
                vel_icrf_app_km_s.z,
                tx.epoch,
                SSB_ICRS,
            );

            let mut aer = self.azimuth_elevation_range_sez(apparent_rx, tx, None, None)?;
            aer.obstructed_by = obstructed_by;
            aer.range_km = range_km;
            aer.range_rate_km_s = range_rate_km_s;
            aer.light_time = leg.light_time;
            Ok(aer)
        } else {
            let rx = eval_rx(tx.epoch)?;
            self.azimuth_elevation_range_sez(rx, tx, obstructing_body, None)
        }
    }

    /// Computes the azimuth, elevation, range, and range-rate of a moving target (`eval_rx`)
    /// seen from `location` at `epoch`, using one-way Picard light-time iteration when `ab_corr`
    /// is `Some`.
    ///
    /// When `ab_corr` is `None`, this delegates directly to
    /// [`azimuth_elevation_range_sez_from_location`](Self::azimuth_elevation_range_sez_from_location).
    pub fn azimuth_elevation_range_sez_from_location_picard<F>(
        &self,
        epoch: Epoch,
        eval_rx: F,
        location: &Location,
        obstructing_body: Option<Frame>,
        ab_corr: Option<Aberration>,
    ) -> AlmanacResult<AzElRange>
    where
        F: Fn(Epoch) -> AlmanacResult<Orbit>,
    {
        let from_frame =
            self.frame_info(location.frame)
                .map_err(|e| AlmanacError::GenericError {
                    err: format!("{e} when fetching {} frame data", location.frame),
                })?;

        match Orbit::try_latlongalt(
            location.latitude_deg,
            location.longitude_deg,
            location.height_km,
            epoch,
            from_frame,
        ) {
            Ok(tx) => self
                .azimuth_elevation_range_sez_picard(tx, eval_rx, obstructing_body, ab_corr)
                .map(|mut aer| {
                    if !location.terrain_mask_ignored {
                        aer.mask_deg =
                            Some(location.elevation_mask_at_azimuth_deg(aer.azimuth_deg));
                    }
                    aer
                }),
            Err(source) => Err(AlmanacError::Ephemeris {
                action: "AER from location: could not build transmitter state",
                source: Box::new(EphemerisError::EphemerisPhysics {
                    action: "try_latlongalt",
                    source,
                }),
            }),
        }
    }
}

#[cfg(test)]
mod ut_aer {
    use approx::assert_abs_diff_eq;
    use core::str::FromStr;
    use hifitime::Unit;
    use std::path::Path;

    use crate::astro::AzElRange;
    use crate::astro::orbit::Orbit;
    use crate::constants::frames::{EARTH_ICRS, EARTH_ITRF93, IAU_EARTH_FRAME};
    use crate::math::cartesian::CartesianState;
    use crate::prelude::{Almanac, Epoch};
    use crate::structure::LocationDataSet;
    use crate::structure::location::{Location, TerrainMask};
    use crate::structure::planetocentric::ellipsoid::Ellipsoid;

    /// The transmitter is an arbitrary state, not necessarily a ground station at rest in the
    /// body fixed frame, so the range-rate must use the velocity of rx relative to tx.
    #[test]
    fn range_rate_uses_relative_velocity() {
        let almanac = Almanac::default();

        let epoch = Epoch::from_gregorian_utc_at_midnight(2024, 1, 14);
        let shape = Ellipsoid::from_spheroid(6378.1366, 6356.7519);
        let frame = IAU_EARTH_FRAME.with_ellipsoid(shape);

        // Two moving spacecraft in the same frame, e.g. an inter satellite link.
        let tx = Orbit::new(7000.0, 120.0, 1200.0, -0.25, 7.3, 0.9, epoch, frame);
        let rx = Orbit::new(-1500.0, 8000.0, 3000.0, -6.5, -0.95, 2.1, epoch, frame);

        let aer = almanac
            .azimuth_elevation_range_sez(rx, tx, None, None)
            .unwrap();

        let rho = rx.radius_km - tx.radius_km;
        let rel_vel_km_s = rx.velocity_km_s - tx.velocity_km_s;
        let expected_rate_km_s = rel_vel_km_s.dot(&rho) / rho.norm();
        assert_abs_diff_eq!(aer.range_rate_km_s, expected_rate_km_s, epsilon = 1e-12);

        // The rate of change of the range does not depend on which end transmits.
        let swapped = almanac
            .azimuth_elevation_range_sez(tx, rx, None, None)
            .unwrap();
        assert_abs_diff_eq!(
            swapped.range_rate_km_s,
            aer.range_rate_km_s,
            epsilon = 1e-12
        );
    }

    #[test]
    fn verif_edge_case() {
        let almanac = Almanac::new("../data/pck08.pca").unwrap();
        let itrf93 = almanac.frame_info(EARTH_ITRF93).unwrap();

        // Data from another test case
        let latitude_deg = -7.906_635_7;
        let longitude_deg = 345.5975;
        let height_km = 56.0e-3;
        let epoch = Epoch::from_gregorian_utc_at_midnight(2024, 1, 14);

        let ground_station =
            Orbit::try_latlongalt(latitude_deg, longitude_deg, height_km, epoch, itrf93).unwrap();

        let aer = almanac
            .azimuth_elevation_range_sez(ground_station, ground_station, None, None)
            .unwrap();

        assert!(!aer.is_valid());
    }

    #[test]
    fn gh569_regress() {
        let almanac = Almanac::new("../data/pck08.pca")
            .unwrap()
            .load("../data/de440s.bsp")
            .unwrap();
        let iau_earth = almanac.frame_info(IAU_EARTH_FRAME).unwrap();

        let epoch = Epoch::from_gregorian_utc_at_midnight(2024, 1, 14);

        let orbit_iau = Orbit::try_latlongalt(0.0, 0.0, 35_786.00, epoch, iau_earth).unwrap();

        println!("{orbit_iau:x}");
        let orbit = almanac.transform_to(orbit_iau, EARTH_ICRS, None).unwrap();

        println!("{orbit:x}");
        assert!(orbit.sma_km().unwrap() >= 0.0);
    }

    /// Test comes from Nyx v 2.0.0-beta where we propagate a trajectory in GMAT and in Nyx and check that we match the measurement data.
    /// This test MUST be change to a validation instead of a verification.
    /// At the moment, the test checks that the range values are _similar_ to those generated by Nyx _before_ it was updated to use ANISE.
    #[cfg(feature = "metaload")]
    #[test]
    fn gmat_verif() {
        use crate::prelude::MetaAlmanac;
        // Build the Madrid DSN gound station
        let latitude_deg = 40.427_222;
        let longitude_deg = 4.250_556;
        let height_km = 0.834_939;

        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/aer_regression.dhall");
        let almanac = MetaAlmanac::new(path.to_str().unwrap())
            .unwrap()
            .process(false)
            .unwrap();

        let iau_earth = almanac.frame_info(IAU_EARTH_FRAME).unwrap();
        let eme2k = almanac.frame_info(EARTH_ICRS).unwrap();

        // Now iterate the trajectory to generate the measurements.
        let gmat_ranges_km = [
            9.145_755_787_575_61e4,
            9.996_505_560_799_869e4,
            1.073_229_118_411_670_2e5,
            1.145_516_751_191_464_7e5,
            1.265_739_190_638_930_7e5,
        ];

        let regression_data = [
            AzElRange {
                epoch: Epoch::from_str("2023-11-16T13:35:30.231999909 UTC").unwrap(),
                azimuth_deg: 133.59998745846255,
                elevation_deg: 7.23756749931629,
                range_km: 91457.2680164461,
                range_rate_km_s: 2.198785823156608,
                obstructed_by: None,
                mask_deg: None,
                light_time: 305068608 * Unit::Nanosecond,
            },
            AzElRange {
                epoch: Epoch::from_str("2023-11-16T14:41:30.231999930 UTC").unwrap(),
                azimuth_deg: 145.20134040829316,
                elevation_deg: 15.541883052027405,
                range_km: 99963.52694785153,
                range_rate_km_s: 2.1050771837046436,
                obstructed_by: None,
                mask_deg: None,
                light_time: 333442434 * Unit::Nanosecond,
            },
            AzElRange {
                epoch: Epoch::from_str("2023-11-16T15:40:30.231999839 UTC").unwrap(),
                azimuth_deg: 157.35605910179052,
                elevation_deg: 21.262025972059224,
                range_km: 107320.26696466877,
                range_rate_km_s: 2.0559576546712433,
                obstructed_by: None,
                mask_deg: None,
                light_time: 357981877 * Unit::Nanosecond,
            },
            AzElRange {
                epoch: Epoch::from_str("2023-11-16T16:39:30.232000062 UTC").unwrap(),
                azimuth_deg: 171.0253271744456,
                elevation_deg: 24.777800273900453,
                range_km: 114548.0748997545,
                range_rate_km_s: 2.0308909733778924,
                obstructed_by: None,
                mask_deg: None,
                light_time: 382091249 * Unit::Nanosecond,
            },
            AzElRange {
                epoch: Epoch::from_str("2023-11-16T18:18:30.231999937 UTC").unwrap(),
                azimuth_deg: 195.44253883914308,
                elevation_deg: 24.63526601848747,
                range_km: 126569.46572408297,
                range_rate_km_s: 2.021336308601692,
                obstructed_by: None,
                mask_deg: None,
                light_time: 422190293 * Unit::Nanosecond,
            },
        ];

        let states = [
            CartesianState::new(
                58643.769881020,
                -61696.430010747,
                -36178.742480219,
                2.148654262,
                -1.202488371,
                -0.714016096,
                Epoch::from_str("2023-11-16T13:35:30.231999909 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                66932.786922851,
                -66232.181345574,
                -38873.607459037,
                2.040554622,
                -1.092315772,
                -0.649375769,
                Epoch::from_str("2023-11-16T14:41:30.231999930 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                74004.678508956,
                -69951.392953800,
                -41085.743778595,
                1.956605843,
                -1.011238479,
                -0.601766262,
                Epoch::from_str("2023-11-16T15:40:30.231999839 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                80796.571971532,
                -73405.942333285,
                -43142.412981359,
                1.882014733,
                -0.942231959,
                -0.561216138,
                Epoch::from_str("2023-11-16T16:39:30.232000062 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                91643.443331668,
                -78707.208988294,
                -46302.221669744,
                1.773134524,
                -0.846263432,
                -0.504774983,
                Epoch::from_str("2023-11-16T18:18:30.231999937 UTC").unwrap(),
                eme2k,
            ),
        ];

        for (sno, state) in states.iter().copied().enumerate() {
            // Rebuild the ground station at this new epoch
            let madrid = Orbit::try_latlongalt(
                latitude_deg,
                longitude_deg,
                height_km,
                state.epoch,
                iau_earth,
            )
            .unwrap();

            let aer = almanac
                .azimuth_elevation_range_sez(state, madrid, None, None)
                .unwrap();

            if sno == 0 {
                assert_eq!(
                    format!("{aer}"),
                    format!(
                        "{}: az.: 133.599987 deg    el.: 7.237567 deg    range: 91457.268016 km    range-rate: 2.198786 km/s    obstruction: none",
                        state.epoch
                    )
                );
            }

            let expect = gmat_ranges_km[sno];

            // The verification test was generated years ago using different data than in this test.
            // However, it's been validated in real-world cislunar operations, the best kind of validation.
            // Let's confirm that the data is not garbage compared to GMAT...
            assert!((aer.range_km - expect).abs() < 5.0);
            // ... and assert a regression check too
            assert_eq!(aer.epoch, regression_data[sno].epoch, "{sno} differ");
            assert_abs_diff_eq!(
                aer.azimuth_deg,
                regression_data[sno].azimuth_deg,
                epsilon = 1e-14
            );
            assert_abs_diff_eq!(
                aer.elevation_deg,
                regression_data[sno].elevation_deg,
                epsilon = 1e-14
            );
            assert_abs_diff_eq!(aer.range_km, regression_data[sno].range_km, epsilon = 1e-14);
            assert_abs_diff_eq!(
                aer.range_rate_km_s,
                regression_data[sno].range_rate_km_s,
                epsilon = 1e-14
            );
            assert_eq!(aer.mask_deg, regression_data[sno].mask_deg, "{sno} differ");
            assert_eq!(
                aer.obstructed_by, regression_data[sno].obstructed_by,
                "{sno} differ"
            );
            assert_eq!(
                aer.light_time, regression_data[sno].light_time,
                "{sno} differ"
            );
        }

        // Ensure that if the state are in another frame, the results are (nearly) identical.

        let states = states.map(|state| almanac.transform_to(state, EARTH_ITRF93, None).unwrap());

        for (sno, state) in states.iter().copied().enumerate() {
            // Rebuild the ground station at this new epoch
            let madrid = Orbit::try_latlongalt(
                latitude_deg,
                longitude_deg,
                height_km,
                state.epoch,
                iau_earth,
            )
            .unwrap();

            let aer = almanac
                .azimuth_elevation_range_sez(state, madrid, None, None)
                .unwrap();

            if sno == 0 {
                assert_eq!(
                    format!("{aer}"),
                    format!(
                        "{}: az.: 133.599987 deg    el.: 7.237567 deg    range: 91457.268016 km    range-rate: 2.198786 km/s    obstruction: none",
                        state.epoch
                    )
                );
            }

            let expect = gmat_ranges_km[sno];

            // The verification test was generated years ago using different data than in this test.
            // However, it's been validated in real-world cislunar operations, the best kind of validation.
            // Let's confirm that the data is not garbage compared to GMAT...
            assert!((aer.range_km - expect).abs() < 5.0);
            // ... and assert a regression check too, with some small error for the transformation
            assert!(
                (aer.range_km - regression_data[sno].range_km).abs() < 1e-10,
                "{sno}"
            );
            assert!(
                (aer.range_rate_km_s - regression_data[sno].range_rate_km_s).abs() < 1e-10,
                "{sno}"
            );
            assert!(
                (aer.elevation_deg - regression_data[sno].elevation_deg).abs() < 1e-10,
                "{sno}"
            );
            assert!(
                (aer.azimuth_deg - regression_data[sno].azimuth_deg).abs() < 1e-10,
                "{sno}"
            );
        }
    }

    /// Rebuild the GMAT Verif test using a location data type directly.
    ///
    /// For reference, the `gmat_verif` test below returns these values
    ///
    /// [anise/src/almanac/aer.rs:583:21] aer.range_km - expect = -0.28985930999624543
    /// [anise/src/almanac/aer.rs:583:21] aer.range_km - expect = -1.528660147159826
    /// [anise/src/almanac/aer.rs:583:21] aer.range_km - expect = -2.6448764982487774
    /// [anise/src/almanac/aer.rs:583:21] aer.range_km - expect = -3.600219391970313
    /// [anise/src/almanac/aer.rs:583:21] aer.range_km - expect = -4.453339810104808
    #[test]
    fn test_location_ids_and_names() {
        let loc1 = Location {
            latitude_deg: 10.0,
            longitude_deg: 20.0,
            height_km: 0.1,
            frame: EARTH_ITRF93.into(),
            terrain_mask: vec![],
            terrain_mask_ignored: true,
        };
        let loc2 = Location {
            latitude_deg: 30.0,
            longitude_deg: 40.0,
            height_km: 0.2,
            frame: EARTH_ITRF93.into(),
            terrain_mask: vec![],
            terrain_mask_ignored: true,
        };

        let mut dataset = LocationDataSet::default();
        dataset.push(loc1, Some(100), Some("Loc1")).unwrap();
        dataset.push(loc2, Some(200), Some("Loc2")).unwrap();

        let almanac = Almanac::default().with_location_data(dataset);

        assert_eq!(almanac.location_ids(), vec![100, 200]);
        assert_eq!(
            almanac.location_names(),
            vec!["Loc1".to_string(), "Loc2".to_string()]
        );
    }

    #[cfg(feature = "metaload")]
    #[test]
    fn gmat_verif_location() {
        use crate::prelude::MetaAlmanac;
        // Build the new location
        let dsn_madrid = Location {
            latitude_deg: 40.427_222,
            longitude_deg: 4.250_556,
            height_km: 0.834_939,
            frame: EARTH_ITRF93.into(),
            // Create a fake elevation mask to check that functionality
            terrain_mask: vec![
                TerrainMask {
                    azimuth_deg: 0.0,
                    elevation_mask_deg: 0.0,
                },
                TerrainMask {
                    azimuth_deg: 130.0,
                    elevation_mask_deg: 8.0,
                },
                TerrainMask {
                    azimuth_deg: 140.0,
                    elevation_mask_deg: 0.0,
                },
            ],
            // Ignore terrain mask for the test
            terrain_mask_ignored: false,
        };

        // Build a dataset with this single location
        let mut loc_data = LocationDataSet::default();
        loc_data
            .push(dsn_madrid, Some(123), Some("DSN Madrid"))
            .unwrap();

        let path = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut almanac =
            MetaAlmanac::new(path.join("../data/aer_regression.dhall").to_str().unwrap())
                .unwrap()
                .process(false)
                .unwrap()
                .load("../data/pck08.pca")
                .unwrap();
        almanac = almanac.with_location_data(loc_data);

        let eme2k = almanac.frame_info(EARTH_ICRS).unwrap();
        // Data from another test case
        // Now iterate the trajectory to generate the measurements.
        let gmat_ranges_km = [
            9.145_755_787_575_61e4,
            9.996_505_560_799_869e4,
            1.073_229_118_411_670_2e5,
            1.145_516_751_191_464_7e5,
            1.265_739_190_638_930_7e5,
        ];

        let states = [
            CartesianState::new(
                58643.769881020,
                -61696.430010747,
                -36178.742480219,
                2.148654262,
                -1.202488371,
                -0.714016096,
                Epoch::from_str("2023-11-16T13:35:30.231999909 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                66932.786922851,
                -66232.181345574,
                -38873.607459037,
                2.040554622,
                -1.092315772,
                -0.649375769,
                Epoch::from_str("2023-11-16T14:41:30.231999930 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                74004.678508956,
                -69951.392953800,
                -41085.743778595,
                1.956605843,
                -1.011238479,
                -0.601766262,
                Epoch::from_str("2023-11-16T15:40:30.231999839 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                80796.571971532,
                -73405.942333285,
                -43142.412981359,
                1.882014733,
                -0.942231959,
                -0.561216138,
                Epoch::from_str("2023-11-16T16:39:30.232000062 UTC").unwrap(),
                eme2k,
            ),
            CartesianState::new(
                91643.443331668,
                -78707.208988294,
                -46302.221669744,
                1.773134524,
                -0.846263432,
                -0.504774983,
                Epoch::from_str("2023-11-16T18:18:30.231999937 UTC").unwrap(),
                eme2k,
            ),
        ];

        for (sno, state) in states.iter().copied().enumerate() {
            let aer_from_name = almanac
                .azimuth_elevation_range_sez_from_location_name(state, "DSN Madrid", None, None)
                .unwrap();

            // IMPORTANT: We're getting much larger errors here but much less deviation than in the `gmat_verif` case.
            // Here, the first four errors are -5 km +/- 0.7 (and the last case is -2.6 km). In the other test, we vary
            // from 0.3 km to 5 km. I don't know the source of this.
            let expect = gmat_ranges_km[sno];
            assert!(dbg!(aer_from_name.range_km - expect).abs() < 5.1);

            // Check that we can fetch with the ID as well.
            let aer_from_id = almanac
                .azimuth_elevation_range_sez_from_location_id(state, 123, None, None)
                .unwrap();

            assert_eq!(aer_from_id, aer_from_name);

            if sno == 0 {
                assert!(aer_from_id.is_obstructed(), "terrain should be in the way");
            }
        }
    }

    #[test]
    fn aer_picard_matches_geometric_and_finite_diff_range_rate() {
        use crate::astro::Aberration;
        use crate::constants::celestial_objects::MARS_BARYCENTER;
        use crate::constants::frames::MOON_ICRS;

        let almanac = Almanac::new("../data/pck08.pca")
            .unwrap()
            .load("../data/de440s.bsp")
            .unwrap();
        let iau_earth = almanac.frame_info(IAU_EARTH_FRAME).unwrap();
        let moon_frame = almanac.frame_info(MOON_ICRS).unwrap();

        let epoch = Epoch::from_gregorian_utc_at_midnight(2025, 1, 1);
        let station =
            Orbit::try_latlongalt(40.427_222, 4.250_556, 0.834_939, epoch, iau_earth).unwrap();

        // Fast lunar orbiter evaluated analytically (Keplerian) around the Moon.
        let orbiter0 = Orbit::keplerian(1838.0, 0.01, 89.0, 30.0, 45.0, 10.0, epoch, moon_frame);
        let eval_orbiter = |epoch_eval: Epoch| {
            orbiter0
                .at_epoch(epoch_eval)
                .map_err(|e| crate::errors::AlmanacError::GenericError {
                    err: format!("{e}"),
                })
        };

        // 1. ab_corr = None must match azimuth_elevation_range_sez bit-for-bit.
        let aer_geom = almanac
            .azimuth_elevation_range_sez(orbiter0, station, Some(MOON_ICRS), None)
            .unwrap();
        let aer_picard_none = almanac
            .azimuth_elevation_range_sez_picard(station, eval_orbiter, Some(MOON_ICRS), None)
            .unwrap();
        assert_eq!(aer_picard_none, aer_geom);

        // 2. For both reception (CN) and transmit (XCN), verify range_rate_km_s matches central
        // finite difference of light-time range d/dt(range_km).
        let dt_s = 1.0;
        for ab_corr in [Aberration::CN, Aberration::XCN] {
            let aer = almanac
                .azimuth_elevation_range_sez_picard(station, eval_orbiter, None, ab_corr)
                .unwrap();

            let station_p = Orbit::try_latlongalt(
                40.427_222,
                4.250_556,
                0.834_939,
                epoch + Unit::Second * dt_s,
                iau_earth,
            )
            .unwrap();
            let station_m = Orbit::try_latlongalt(
                40.427_222,
                4.250_556,
                0.834_939,
                epoch - Unit::Second * dt_s,
                iau_earth,
            )
            .unwrap();

            let aer_p = almanac
                .azimuth_elevation_range_sez_picard(station_p, eval_orbiter, None, ab_corr)
                .unwrap();
            let aer_m = almanac
                .azimuth_elevation_range_sez_picard(station_m, eval_orbiter, None, ab_corr)
                .unwrap();

            let fd_range_rate = (aer_p.range_km - aer_m.range_km) / (2.0 * dt_s);
            assert_abs_diff_eq!(aer.range_rate_km_s, fd_range_rate, epsilon = 1e-6);
        }

        // 3. Stellar aberration (CN+S) preserves range/range-rate and shifts apparent angles.
        let eval_mars =
            |epoch_eval: Epoch| almanac.state_of(MARS_BARYCENTER, EARTH_ICRS, epoch_eval, None);
        let aer_cn = almanac
            .azimuth_elevation_range_sez_picard(station, eval_mars, None, Aberration::CN)
            .unwrap();
        let aer_cns = almanac
            .azimuth_elevation_range_sez_picard(station, eval_mars, None, Aberration::CN_S)
            .unwrap();
        assert_abs_diff_eq!(aer_cn.range_km, aer_cns.range_km, epsilon = 1e-12);
        assert_abs_diff_eq!(
            aer_cn.range_rate_km_s,
            aer_cns.range_rate_km_s,
            epsilon = 1e-12
        );
        let angular_shift_deg = ((aer_cn.azimuth_deg - aer_cns.azimuth_deg).powi(2)
            + (aer_cn.elevation_deg - aer_cns.elevation_deg).powi(2))
        .sqrt();
        assert!(
            angular_shift_deg > 1e-4 && angular_shift_deg < 0.05,
            "expected stellar aberration shift ~arcseconds, got {angular_shift_deg} deg"
        );

        // 4. Obstructing body check with Picard light-time: target placed behind the Moon along
        // the Earth-Moon line must be reported as obstructed by MOON_ICRS.
        let moon_wrt_earth = almanac
            .state_of(MOON_ICRS.ephemeris_id, EARTH_ICRS, epoch, None)
            .unwrap();
        let behind_moon_dir = moon_wrt_earth.r_hat();
        let behind_moon_km = behind_moon_dir * 3000.0;
        let eval_behind_moon = |epoch_eval: Epoch| {
            Ok(Orbit::new(
                behind_moon_km.x,
                behind_moon_km.y,
                behind_moon_km.z,
                0.0,
                0.0,
                0.0,
                epoch_eval,
                moon_frame,
            ))
        };
        let aer_occ = almanac
            .azimuth_elevation_range_sez_picard(
                station,
                eval_behind_moon,
                Some(MOON_ICRS),
                Aberration::CN,
            )
            .unwrap();
        assert_eq!(aer_occ.obstructed_by, Some(MOON_ICRS));
    }
}
