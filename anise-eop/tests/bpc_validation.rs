/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use anise::constants::frames::{EARTH_ITRF00, EARTH_ITRF20, EARTH_ITRF93, GCRF};
use anise::constants::usual_planetary_constants::MEAN_EARTH_ANGULAR_VELOCITY_DEG_S;
use anise::math::rotation::Quaternion;
use anise::prelude::{Almanac, BPC, Epoch};
use anise_eop::{EopFormat, EopSeries, ItrfModel, build_earth_bpc};
use hifitime::{TimeSeries, TimeUnits};

#[test]
fn parse_iers_and_ign_formats_and_definitive_cutoff() {
    let iers = EopSeries::from_file("tests/data/finals2000A_2022.all", EopFormat::Auto).unwrap();
    assert_eq!(iers.format, EopFormat::Iers);
    assert_eq!(iers.records.len(), 64);
    assert_eq!(iers.last_definitive_ymd, (2022, 3, 5));
    assert_eq!(iers.last_definitive_yyyymmdd(), "20220305");

    let ign = EopSeries::from_file("tests/data/eopc04_2022.txt", EopFormat::Auto).unwrap();
    assert_eq!(ign.format, EopFormat::Ign);
    assert_eq!(ign.records.len(), 64);
    assert_eq!(ign.last_definitive_ymd, (2022, 3, 5));
    assert_eq!(ign.last_definitive_yyyymmdd(), "20220305");

    // Verify IERS finals2000A definitive vs predictive ('I' vs 'P') detection.
    let sample_iers = concat!(
        "261209 61383.00 I  0.100000 0.000100  0.300000 0.000100  I -0.0500000 0.0000100  0.5000 0.0100  I     0.200    0.050    -0.100    0.050\n",
        "261210 61384.00 I  0.101000 0.000100  0.301000 0.000100  I -0.0505000 0.0000100  0.5000 0.0100  I     0.210    0.050    -0.110    0.050\n",
        "261211 61385.00 P  0.102000 0.000200  0.302000 0.000200  P -0.0510000 0.0000200                 P     0.220    0.060    -0.120    0.060\n",
        "261212 61386.00 P  0.103000 0.000300  0.303000 0.000300  P -0.0515000 0.0000300\n",
    );
    let parsed_iers =
        EopSeries::parse(sample_iers, EopFormat::Auto, "synthetic_finals".to_string()).unwrap();
    assert_eq!(parsed_iers.format, EopFormat::Iers);
    assert_eq!(parsed_iers.records.len(), 4);
    assert_eq!(parsed_iers.last_definitive_ymd, (2026, 12, 10));
    assert!(!parsed_iers.records[2].is_definitive);
    assert!(!parsed_iers.records[3].is_definitive);
    // Far prediction row with blank dX/dY defaults cleanly to 0.0.
    assert_eq!(parsed_iers.records[3].dx_rad, 0.0);
    assert_eq!(parsed_iers.records[3].dy_rad, 0.0);

    // Verify legacy 14 C04 16-column format is also accepted under IGN/Auto.
    let sample_c04_14 = concat!(
        "2022   1   1  59580   0.055000   0.265000  -0.1080000   0.0005000   0.000100  -0.000050   0.000030   0.000030   0.0000100   0.0000100   0.000100   0.000100\n",
        "2022   1   2  59581   0.054000   0.266000  -0.1085000   0.0005000   0.000110  -0.000040   0.000030   0.000030   0.0000100   0.0000100   0.000100   0.000100\n",
    );
    let parsed_c04_14 =
        EopSeries::parse(sample_c04_14, EopFormat::Auto, "legacy_c04".to_string()).unwrap();
    assert_eq!(parsed_c04_14.format, EopFormat::Ign);
    assert_eq!(parsed_c04_14.records.len(), 2);
    assert_eq!(parsed_c04_14.last_definitive_ymd, (2022, 1, 2));

    // Verify extend_with appends future points without altering last_definitive_ymd.
    let mut base = ign.clone();
    base.extend_with(&parsed_iers);
    assert_eq!(base.last_definitive_ymd, (2022, 3, 5));
    assert_eq!(base.records.len(), 64 + 4);
    assert!(!base.records.last().unwrap().is_definitive);
}

#[test]
fn bpc_matches_direct_sofa_for_itrf00_and_itrf20() {
    let iers = EopSeries::from_file("tests/data/finals2000A_2022.all", EopFormat::Iers).unwrap();
    let ign = EopSeries::from_file("tests/data/eopc04_2022.txt", EopFormat::Ign).unwrap();

    // Build compact 10-day BPCs so debug builds stay fast while still exercising multi-day
    // Chebyshev fitting, 4-point Lagrange interpolation, and non-node evaluation.
    let start = Epoch::from_gregorian_utc_hms(2022, 1, 10, 0, 0, 0);
    let end = Epoch::from_gregorian_utc_hms(2022, 1, 20, 0, 0, 0);

    let bpc_00 = build_earth_bpc(
        &iers,
        ItrfModel::Itrf00,
        Some(start),
        Some(end),
        15,
        86_400.0,
        None,
    )
    .unwrap();
    let bpc_20 = build_earth_bpc(
        &ign,
        ItrfModel::Itrf20,
        Some(start),
        Some(end),
        15,
        86_400.0,
        None,
    )
    .unwrap();

    let almanac = Almanac::from_bpc(bpc_00).with_bpc(bpc_20);

    let q_start = Epoch::from_gregorian_utc_hms(2022, 1, 10, 3, 17, 42);
    let q_end = Epoch::from_gregorian_utc_hms(2022, 1, 19, 21, 5, 11);

    let mut max_dcm_err_00 = 0.0_f64;
    let mut max_dcm_err_20 = 0.0_f64;
    let mut max_dt_err_20 = 0.0_f64;

    for epoch in TimeSeries::inclusive(q_start, q_end, 7.hours() + 13.minutes()) {
        // ITRF00 vs direct SOFA IAU 2000A
        let dcm00 = almanac.rotate(GCRF, EARTH_ITRF00, epoch).unwrap();
        let sofa00 = ItrfModel::Itrf00.celestial_to_terrestrial(epoch, &iers);
        let err00 = (dcm00.rot_mat - sofa00).norm();
        max_dcm_err_00 = max_dcm_err_00.max(err00);

        // ITRF20 vs direct SOFA IAU 2006/2000A
        let dcm20 = almanac.rotate(GCRF, EARTH_ITRF20, epoch).unwrap();
        let sofa20 = ItrfModel::Itrf20.celestial_to_terrestrial(epoch, &ign);
        let err20 = (dcm20.rot_mat - sofa20).norm();
        max_dcm_err_20 = max_dcm_err_20.max(err20);

        // Compare analytical Chebyshev time derivative against central finite difference of SOFA.
        let dt = 0.5_f64;
        let sofa_plus = ItrfModel::Itrf20.celestial_to_terrestrial(epoch + dt.seconds(), &ign);
        let sofa_minus = ItrfModel::Itrf20.celestial_to_terrestrial(epoch - dt.seconds(), &ign);
        let sofa_dt = (sofa_plus - sofa_minus) / (2.0 * dt);
        let dt_err = (dcm20.rot_mat_dt.unwrap() - sofa_dt).norm();
        max_dt_err_20 = max_dt_err_20.max(dt_err);

        // Verify Earth's sidereal angular velocity magnitude.
        let omega_deg_s = almanac
            .angular_velocity_deg_s(EARTH_ITRF20, GCRF, epoch)
            .unwrap()
            .norm();
        assert!(
            (omega_deg_s - MEAN_EARTH_ANGULAR_VELOCITY_DEG_S).abs() < 1e-6,
            "unexpected angular velocity {omega_deg_s} deg/s at {epoch}"
        );
    }

    println!("Max DCM Frobenius error vs direct SOFA IAU 2000A (ITRF00): {max_dcm_err_00:.3e}");
    println!("Max DCM Frobenius error vs direct SOFA IAU 2006A (ITRF20): {max_dcm_err_20:.3e}");
    println!("Max dR/dt Frobenius error vs central-diff SOFA   (ITRF20): {max_dt_err_20:.3e}");

    // Tolerance of 5e-11 rad (~0.01 mas / 0.3 micrometers on Earth's surface) accounts for
    // the 4-point piecewise cubic Lagrange stencil transition across 0h UTC inside a TDB-aligned day.
    assert!(
        max_dcm_err_00 < 5e-11,
        "ITRF00 BPC DCM error too large: {max_dcm_err_00:.3e}"
    );
    assert!(
        max_dcm_err_20 < 5e-11,
        "ITRF20 BPC DCM error too large: {max_dcm_err_20:.3e}"
    );
    assert!(
        max_dt_err_20 < 1e-12,
        "ITRF20 BPC derivative error too large: {max_dt_err_20:.3e}"
    );
}

#[test]
fn bpc_is_continuous_across_leap_second() {
    let eop = EopSeries::from_file("tests/data/finals2000A_leap2016.all", EopFormat::Iers).unwrap();
    let bpc = build_earth_bpc(&eop, ItrfModel::Itrf20, None, None, 15, 86_400.0, None).unwrap();
    let almanac = Almanac::from_bpc(bpc);

    // Step across the 2016-12-31 23:59:60 UTC leap second in 10-second increments.
    let start = Epoch::from_gregorian_utc_hms(2016, 12, 31, 23, 55, 0);
    let end = Epoch::from_gregorian_utc_hms(2017, 1, 1, 0, 5, 0);

    let mut max_err = 0.0_f64;
    for epoch in TimeSeries::inclusive(start, end, 10.seconds()) {
        let dcm = almanac.rotate(GCRF, EARTH_ITRF20, epoch).unwrap();
        let sofa = ItrfModel::Itrf20.celestial_to_terrestrial(epoch, &eop);
        max_err = max_err.max((dcm.rot_mat - sofa).norm());

        let omega_deg_s = almanac
            .angular_velocity_deg_s(EARTH_ITRF20, GCRF, epoch)
            .unwrap()
            .norm();
        assert!(
            (omega_deg_s - MEAN_EARTH_ANGULAR_VELOCITY_DEG_S).abs() < 1e-6,
            "leap-second discontinuity in angular velocity at {epoch}: {omega_deg_s} deg/s"
        );
    }

    println!("Max DCM error across 2016-12-31 leap second: {max_err:.3e}");
    assert!(
        max_err < 5e-11,
        "leap-second error too large: {max_err:.3e}"
    );
}

#[test]
fn compare_itrf00_itrf20_against_naif_itrf93() {
    let naif_bpc_path = "../data/earth_latest_high_prec.bpc";
    if !std::path::Path::new(naif_bpc_path).exists() {
        eprintln!("Skipping NAIF ITRF93 comparison (missing {naif_bpc_path})");
        return;
    }

    let iers = EopSeries::from_file("tests/data/finals2000A_2022.all", EopFormat::Iers).unwrap();
    let ign = EopSeries::from_file("tests/data/eopc04_2022.txt", EopFormat::Ign).unwrap();

    let fit_start = Epoch::from_gregorian_utc_hms(2022, 1, 4, 0, 0, 0);
    let fit_end = Epoch::from_gregorian_utc_hms(2022, 1, 20, 0, 0, 0);

    let bpc_00 = build_earth_bpc(
        &iers,
        ItrfModel::Itrf00,
        Some(fit_start),
        Some(fit_end),
        15,
        86_400.0,
        None,
    )
    .unwrap();
    let bpc_20 = build_earth_bpc(
        &ign,
        ItrfModel::Itrf20,
        Some(fit_start),
        Some(fit_end),
        15,
        86_400.0,
        None,
    )
    .unwrap();
    let bpc_93 = BPC::load(naif_bpc_path).unwrap();

    // All three frames (3000, 30000, 30020) coexist in the same Almanac without collision!
    let almanac = Almanac::from_bpc(bpc_93).with_bpc(bpc_00).with_bpc(bpc_20);

    let start = Epoch::from_gregorian_utc_hms(2022, 1, 5, 12, 0, 0);
    let end = Epoch::from_gregorian_utc_hms(2022, 1, 19, 12, 0, 0);

    let mut max_93_vs_20_mas = 0.0_f64;
    let mut max_93_vs_00_mas = 0.0_f64;
    let mut max_00_vs_20_mas = 0.0_f64;

    for epoch in TimeSeries::inclusive(start, end, 1.days()) {
        let (_, ang_93_20_rad) =
            Quaternion::from(almanac.rotate(EARTH_ITRF93, EARTH_ITRF20, epoch).unwrap())
                .short()
                .uvec_angle_rad();
        max_93_vs_20_mas = max_93_vs_20_mas.max(ang_93_20_rad.to_degrees() * 3_600_000.0);

        let (_, ang_93_00_rad) =
            Quaternion::from(almanac.rotate(EARTH_ITRF93, EARTH_ITRF00, epoch).unwrap())
                .short()
                .uvec_angle_rad();
        max_93_vs_00_mas = max_93_vs_00_mas.max(ang_93_00_rad.to_degrees() * 3_600_000.0);

        let (_, ang_00_20_rad) =
            Quaternion::from(almanac.rotate(EARTH_ITRF00, EARTH_ITRF20, epoch).unwrap())
                .short()
                .uvec_angle_rad();
        max_00_vs_20_mas = max_00_vs_20_mas.max(ang_00_20_rad.to_degrees() * 3_600_000.0);
    }

    println!("Max 2022 rotation angle ITRF93 vs ITRF20: {max_93_vs_20_mas:.4} mas");
    println!("Max 2022 rotation angle ITRF93 vs ITRF00: {max_93_vs_00_mas:.4} mas");
    println!("Max 2022 rotation angle ITRF00 vs ITRF20: {max_00_vs_20_mas:.4} mas");

    // ITRF93 vs modern ITRF2000/ITRF2020 differ by O(1-50 mas) (~cm to ~1 m at Earth's surface),
    // NOT arcseconds or degrees — confirming sign conventions, time scales, and frame bias are exact.
    assert!(
        max_93_vs_20_mas > 0.1 && max_93_vs_20_mas < 200.0,
        "ITRF93 vs ITRF20 angular difference out of expected range: {max_93_vs_20_mas:.4} mas"
    );
    assert!(
        max_93_vs_00_mas > 0.1 && max_93_vs_00_mas < 200.0,
        "ITRF93 vs ITRF00 angular difference out of expected range: {max_93_vs_00_mas:.4} mas"
    );
    // ITRF00 (IAU 2000A) and ITRF20 (IAU 2006/2000A) agree much more closely (~sub-mas to few mas).
    assert!(
        max_00_vs_20_mas > 0.001 && max_00_vs_20_mas < 10.0,
        "ITRF00 vs ITRF20 angular difference out of expected range: {max_00_vs_20_mas:.4} mas"
    );
}
