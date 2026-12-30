/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use hifitime::{Duration, Epoch, TimeUnits};
use snafu::ResultExt;

use super::Almanac;
use crate::{
    astro::Aberration,
    constants::{
        SPEED_OF_LIGHT_KM_S,
        celestial_objects::SUN,
        frames::{SSB_ICRS, SUN_J2000},
    },
    errors::{AlmanacError, AlmanacPhysicsSnafu, AlmanacResult, EphemerisSnafu},
    math::Vector3,
    prelude::Orbit,
};

/// Result of a single one-way light-time leg solved in `SSB_ICRS`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LightTimeLeg {
    /// Epoch when the signal departs the transmitter.
    pub start_epoch: Epoch,
    /// Epoch when the signal arrives at the receiver.
    pub end_epoch: Epoch,
    /// Transmitter position at `start_epoch` in `SSB_ICRS` (km).
    pub r_start_icrf_km: Vector3,
    /// Transmitter velocity at `start_epoch` in `SSB_ICRS` (km/s).
    pub v_start_icrf_km_s: Vector3,
    /// Receiver position at `end_epoch` in `SSB_ICRS` (km).
    pub r_end_icrf_km: Vector3,
    /// Receiver velocity at `end_epoch` in `SSB_ICRS` (km/s).
    pub v_end_icrf_km_s: Vector3,
    /// Converged one-way light time as a `Duration`.
    pub light_time: Duration,
}

impl LightTimeLeg {
    /// Geometric light-path distance between transmitter at `start_epoch` and receiver at `end_epoch` (km).
    pub fn range_km(&self) -> f64 {
        (self.r_start_icrf_km - self.r_end_icrf_km).norm()
    }
}

impl Almanac {
    /// Solves the one-way light-time problem using Picard fixed-point iteration as in JPL Moyer (2000).
    ///
    /// This solves the problem strictly in `SSB_ICRS` because the Solar System Barycenter is the
    /// inertial frame for light-time equations (consistent with [`Almanac::translate`]).
    ///
    /// # Arguments
    /// - `anchor`: The fixed endpoint `Orbit` whose epoch is known and held constant during the
    ///   iteration. Examples:
    ///   - **Downlink / reception (`transmit_mode == false`)**: the ground station state at the
    ///     signal reception epoch `epoch_rx`, while `eval_other` returns the geometric spacecraft
    ///     state at `epoch_tx = epoch_rx - tau`.
    ///   - **Uplink / transmission (`transmit_mode == true`)**: the ground station state at the
    ///     signal transmission epoch `epoch_tx`, while `eval_other` returns the geometric spacecraft
    ///     state at `epoch_rx = epoch_tx + tau`.
    ///   - **Two-way uplink leg (`transmit_mode == false`)**: the spacecraft state already solved
    ///     at the bounce epoch `epoch_bounce`, while `eval_other` returns the ground station state
    ///     at `epoch_tx = epoch_bounce - tau`.
    /// - `eval_other`: Callback returning the geometric (un-aberrated) `Orbit` of the moving
    ///   endpoint at a requested epoch.
    /// - `ab_corr`: Aberration configuration (as in the rest of the library).
    /// - `relativistic`: When `true`, adds PPN solar Shapiro time dilation (gamma = 1) inside the
    ///   fixed-point loop. Immediately returns an error if `SUN_J2000` planetary data (`mu_km3_s2`)
    ///   or Sun ephemeris is not loaded.
    pub fn solve_one_way_picard<F>(
        &self,
        anchor: Orbit,
        eval_other: F,
        ab_corr: Aberration,
        relativistic: bool,
    ) -> AlmanacResult<LightTimeLeg>
    where
        F: Fn(Epoch) -> AlmanacResult<Orbit>,
    {
        let sun_mu_km3_s2 = if relativistic {
            Some(
                self.frame_info(SUN_J2000)
                    .map_err(|e| AlmanacError::GenericError {
                        err: format!("{e} when fetching Sun frame data for Shapiro delay"),
                    })?
                    .mu_km3_s2()
                    .context(AlmanacPhysicsSnafu {
                        action: "Sun mu not defined",
                    })?,
            )
        } else {
            None
        };

        // Step 0: Anchor state in SSB_ICRS (true inertial frame)
        let anchor_icrf = self.transform_to(anchor, SSB_ICRS, None)?;
        let r_anchor_icrf_km = anchor_icrf.radius_km;
        let v_anchor_icrf_km_s = anchor_icrf.velocity_km_s;

        // Reception mode: signal arrives at anchor (epoch_other = anchor.epoch - tau).
        // Transmit mode:  signal departs anchor    (epoch_other = anchor.epoch + tau).
        let lt_sign = if ab_corr.transmit_mode { 1.0 } else { -1.0 };
        let num_it = if ab_corr.converged { 3 } else { 1 };

        let mut tau_s = 0.0_f64;
        let mut converged = false;
        let mut r_other_icrf_km = Vector3::zeros();
        let mut v_other_icrf_km_s = Vector3::zeros();

        for _ in 0..=num_it {
            let epoch_other = anchor.epoch + (lt_sign * tau_s).seconds();
            let other_orbit = eval_other(epoch_other)?;
            let other_icrf = self.transform_to(other_orbit, SSB_ICRS, None)?;

            r_other_icrf_km = other_icrf.radius_km;
            v_other_icrf_km_s = other_icrf.velocity_km_s;

            let dist_km = (r_other_icrf_km - r_anchor_icrf_km).norm();
            // Geometric transit time + optional Solar Shapiro time dilation
            let tau_geometric_s = dist_km / SPEED_OF_LIGHT_KM_S;
            let tau_shapiro_s = if let Some(sun_mu) = sun_mu_km3_s2 {
                // Shapiro delay requires heliocentric positions; evaluating the Sun at the leg midpoint
                // preserves ||r_other_sun_km|| + ||r_anchor_sun_km|| >= dist_km by the triangle inequality.
                let epoch_mid = anchor.epoch + (0.5 * lt_sign * tau_s).seconds();
                let r_sun_mid_km = self
                    .translate(SUN, SSB_ICRS, epoch_mid, false, None)
                    .context(EphemerisSnafu {
                        action: "fetching Sun position for Shapiro delay",
                    })?
                    .radius_km;
                let r_other_sun_km = r_other_icrf_km - r_sun_mid_km;
                let r_anchor_sun_km = r_anchor_icrf_km - r_sun_mid_km;
                shapiro_delay_s(&r_other_sun_km, &r_anchor_sun_km, dist_km, sun_mu)
            } else {
                0.0
            };

            let new_tau_s = tau_geometric_s + tau_shapiro_s;
            // Convergence is within one nanosecond, the max precision of hifitime's Duration
            converged = (new_tau_s - tau_s).abs() < 1e-9;
            tau_s = new_tau_s;
            if converged {
                break;
            }
        }

        // Keep epoch_other consistent with the final tau_s.
        let epoch_other = anchor.epoch + (lt_sign * tau_s).seconds();
        let light_time = tau_s.seconds();

        if !converged {
            let other_orbit = eval_other(epoch_other)?;
            let other_icrf = self.transform_to(other_orbit, SSB_ICRS, None)?;
            r_other_icrf_km = other_icrf.radius_km;
            v_other_icrf_km_s = other_icrf.velocity_km_s;
        }

        if ab_corr.transmit_mode {
            Ok(LightTimeLeg {
                start_epoch: anchor.epoch,
                end_epoch: epoch_other,
                r_start_icrf_km: r_anchor_icrf_km,
                v_start_icrf_km_s: v_anchor_icrf_km_s,
                r_end_icrf_km: r_other_icrf_km,
                v_end_icrf_km_s: v_other_icrf_km_s,
                light_time,
            })
        } else {
            Ok(LightTimeLeg {
                start_epoch: epoch_other,
                end_epoch: anchor.epoch,
                r_start_icrf_km: r_other_icrf_km,
                v_start_icrf_km_s: v_other_icrf_km_s,
                r_end_icrf_km: r_anchor_icrf_km,
                v_end_icrf_km_s: v_anchor_icrf_km_s,
                light_time,
            })
        }
    }
}

/// Shapiro delay is computed when relativistic corrections are enabled.
/// Signals passing near a massive object take slightly longer to travel to a target and longer to return than they
/// would if the mass of the object were not present. The time delay is caused by time dilation, which increases
/// the time it takes light to travel a given distance from the perspective of an outside observer.
pub(crate) fn shapiro_delay_s(
    r_start_sun_icrf_km: &Vector3,
    r_end_sun_icrf_km: &Vector3,
    rho_km: f64,
    sun_mu_km3_s2: f64,
) -> f64 {
    let num = r_start_sun_icrf_km.norm() + r_end_sun_icrf_km.norm() + rho_km;
    let denom = r_start_sun_icrf_km.norm() + r_end_sun_icrf_km.norm() - rho_km;

    if denom <= 0.0 || num <= 0.0 {
        return 0.0;
    }

    // PPN formulation (gamma = 1): 2 * mu / c^3 * ln(...)
    let factor = (2.0 * sun_mu_km3_s2) / SPEED_OF_LIGHT_KM_S.powi(3);
    factor * (num / denom).ln()
}

#[cfg(test)]
mod ut_light_time {
    use approx::assert_abs_diff_eq;
    use hifitime::{Epoch, Unit};

    use super::shapiro_delay_s;
    use crate::{
        astro::Aberration,
        constants::SPEED_OF_LIGHT_KM_S,
        constants::frames::SSB_ICRS,
        math::Vector3,
        prelude::{Almanac, Orbit},
    };

    #[test]
    fn one_way_picard_matches_exact_constant_velocity() {
        let almanac = Almanac::default();
        let epoch_0 = Epoch::from_gregorian_utc_at_midnight(2025, 1, 1);

        // Stationary observer at SSB origin; target at ~1 AU moving at (30, 20, 0) km/s.
        let obs = Orbit::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, epoch_0, SSB_ICRS);
        let r0 = Vector3::new(150_000_000.0, 0.0, 0.0);
        let v = Vector3::new(30.0, 20.0, 0.0);

        let eval_target = |epoch_eval: Epoch| {
            let dt = (epoch_eval - epoch_0).to_seconds();
            let pos = r0 + v * dt;
            Ok(Orbit::new(
                pos.x, pos.y, pos.z, v.x, v.y, v.z, epoch_eval, SSB_ICRS,
            ))
        };

        let c = SPEED_OF_LIGHT_KM_S;
        let v2 = v.norm_squared();
        let d0 = r0.x;
        let disc = (d0 * d0 * v.x * v.x + (c * c - v2) * d0 * d0).sqrt();

        // Exact analytical reception light-time: ||r0 - v*tau|| = c*tau
        let tau_rx_exact = (-d0 * v.x + disc) / (c * c - v2);
        let leg_rx = almanac
            .solve_one_way_picard(obs, eval_target, Aberration::CN.unwrap(), false)
            .unwrap();
        assert_abs_diff_eq!(
            leg_rx.light_time.to_seconds(),
            tau_rx_exact,
            epsilon = 1e-9 // Nanosecond precision
        );
        assert_eq!(leg_rx.end_epoch, epoch_0);
        assert_eq!(leg_rx.end_epoch - leg_rx.start_epoch, leg_rx.light_time);
        assert_abs_diff_eq!(leg_rx.range_km(), tau_rx_exact * c, epsilon = 1e-6);

        // Exact analytical transmit light-time: ||r0 + v*tau|| = c*tau
        let tau_tx_exact = (d0 * v.x + disc) / (c * c - v2);
        let leg_tx = almanac
            .solve_one_way_picard(obs, eval_target, Aberration::XCN.unwrap(), false)
            .unwrap();
        assert_abs_diff_eq!(leg_tx.light_time.to_seconds(), tau_tx_exact, epsilon = 1e-9);
        assert_eq!(leg_tx.start_epoch, epoch_0);
        assert_eq!(leg_tx.end_epoch - leg_tx.start_epoch, leg_tx.light_time);
        assert_abs_diff_eq!(leg_tx.range_km(), tau_tx_exact * c, epsilon = 1e-6);

        // Unconverged LT (1 correction step, matching SPICE LT) is accurate to ~microseconds at 1 AU,
        // and converged CN (3 steps) is strictly more accurate.
        let leg_lt = almanac
            .solve_one_way_picard(obs, eval_target, Aberration::LT.unwrap(), false)
            .unwrap();
        assert_abs_diff_eq!(leg_lt.light_time.to_seconds(), tau_rx_exact, epsilon = 1e-5);
        assert!(
            (leg_rx.light_time.to_seconds() - tau_rx_exact).abs()
                < (leg_lt.light_time.to_seconds() - tau_rx_exact).abs()
        );

        // Requesting relativistic Shapiro delay without loaded Sun planetary data must error immediately.
        assert!(
            almanac
                .solve_one_way_picard(obs, eval_target, Aberration::CN.unwrap(), true)
                .is_err()
        );
    }

    #[test]
    fn shapiro_delay_grazing_sun() {
        // Superior conjunction at ~1 AU grazing the solar limb (impact parameter ~R_sun):
        // one-way Shapiro delay is ~120 microseconds (~240 us round-trip, Viking benchmark).
        let au_km = 149_597_870.7;
        let r_sun_km = 695_700.0;
        let sun_mu_km3_s2 = 132_712_440_041.939_4;

        let r1_km = Vector3::new(-au_km, r_sun_km, 0.0);
        let r2_km = Vector3::new(au_km, r_sun_km, 0.0);
        let rho_km = (r2_km - r1_km).norm();
        let delay = Unit::Second * shapiro_delay_s(&r1_km, &r2_km, rho_km, sun_mu_km3_s2);

        assert!(
            delay > Unit::Microsecond * 110 && delay < Unit::Microsecond * 130,
            "expected ~120 us one-way Shapiro delay, got {delay}",
        );
    }
}
