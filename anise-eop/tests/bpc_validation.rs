/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use std::process::Command;

use anise::constants::frames::{EARTH_ITRF20, EARTH_ITRF93, GCRF};
use anise::constants::usual_planetary_constants::MEAN_EARTH_ANGULAR_VELOCITY_DEG_S;
use anise::math::rotation::Quaternion;
use anise::prelude::{Almanac, BPC, Epoch};
use anise_eop::{
    DEFAULT_VALIDATION_SAMPLES_PER_RECORD, EopFormat, EopSeries, VALIDATION_REFERENCE_MODEL,
    build_earth_bpc, celestial_to_terrestrial, validate_earth_bpc,
};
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
fn bpc_matches_direct_sofa_and_c04_agrees_with_bulletin_a() {
    let iers = EopSeries::from_file("tests/data/finals2000A_2022.all", EopFormat::Iers).unwrap();
    let ign = EopSeries::from_file("tests/data/eopc04_2022.txt", EopFormat::Ign).unwrap();

    // Build compact 10-day BPCs so debug builds stay fast while still exercising multi-day
    // Chebyshev fitting, 4-point Lagrange interpolation, and non-node evaluation.
    let start = Epoch::from_gregorian_utc_hms(2022, 1, 10, 0, 0, 0);
    let end = Epoch::from_gregorian_utc_hms(2022, 1, 20, 0, 0, 0);

    let bpc_iers = build_earth_bpc(&iers, Some(start), Some(end), 15, 86_400.0, None).unwrap();
    let bpc_ign = build_earth_bpc(&ign, Some(start), Some(end), 15, 86_400.0, None).unwrap();

    let almanac_iers = Almanac::from_bpc(bpc_iers);
    let almanac_ign = Almanac::from_bpc(bpc_ign);

    let q_start = Epoch::from_gregorian_utc_hms(2022, 1, 10, 3, 17, 42);
    let q_end = Epoch::from_gregorian_utc_hms(2022, 1, 19, 21, 5, 11);

    let mut max_dcm_err_iers = 0.0_f64;
    let mut max_dcm_err_ign = 0.0_f64;
    let mut max_dt_err = 0.0_f64;
    let mut max_bull_a_vs_c04_mas = 0.0_f64;

    for epoch in TimeSeries::inclusive(q_start, q_end, 7.hours() + 13.minutes()) {
        // ITRF20 from IERS Bulletin A (finals2000A) vs direct SOFA IAU 2006/2000A
        let dcm_iers = almanac_iers.rotate(GCRF, EARTH_ITRF20, epoch).unwrap();
        let sofa_iers = celestial_to_terrestrial(epoch, &iers);
        max_dcm_err_iers = max_dcm_err_iers.max((dcm_iers.rot_mat - sofa_iers).norm());

        // ITRF20 from Paris Observatory 20 C04 vs direct SOFA IAU 2006/2000A
        let dcm_ign = almanac_ign.rotate(GCRF, EARTH_ITRF20, epoch).unwrap();
        let sofa_ign = celestial_to_terrestrial(epoch, &ign);
        max_dcm_err_ign = max_dcm_err_ign.max((dcm_ign.rot_mat - sofa_ign).norm());

        // Verify Bulletin A (finals2000A) and 20 C04 agree closely in ITRF2020 (< 1 mas).
        let rel_dcm = (dcm_ign * dcm_iers.transpose()).unwrap();
        let (_, diff_rad) = Quaternion::from(rel_dcm).short().uvec_angle_rad();
        let diff_mas = diff_rad.to_degrees() * 3_600_000.0;
        max_bull_a_vs_c04_mas = max_bull_a_vs_c04_mas.max(diff_mas);

        // Compare analytical Chebyshev time derivative against central finite difference of SOFA.
        let dt = 0.5_f64;
        let sofa_plus = celestial_to_terrestrial(epoch + dt.seconds(), &iers);
        let sofa_minus = celestial_to_terrestrial(epoch - dt.seconds(), &iers);
        let sofa_dt = (sofa_plus - sofa_minus) / (2.0 * dt);
        let dt_err = (dcm_iers.rot_mat_dt.unwrap() - sofa_dt).norm();
        max_dt_err = max_dt_err.max(dt_err);

        // Verify Earth's sidereal angular velocity magnitude.
        let omega_deg_s = almanac_iers
            .angular_velocity_deg_s(EARTH_ITRF20, GCRF, epoch)
            .unwrap()
            .norm();
        assert!(
            (omega_deg_s - MEAN_EARTH_ANGULAR_VELOCITY_DEG_S).abs() < 1e-6,
            "unexpected angular velocity {omega_deg_s} deg/s at {epoch}"
        );
    }

    println!("Max DCM Frobenius error vs direct SOFA (finals2000A): {max_dcm_err_iers:.3e}");
    println!("Max DCM Frobenius error vs direct SOFA (eopc04):      {max_dcm_err_ign:.3e}");
    println!("Max dR/dt Frobenius error vs central-diff SOFA:       {max_dt_err:.3e}");
    println!(
        "Max Bulletin A vs 20 C04 ITRF2020 difference:         {max_bull_a_vs_c04_mas:.4} mas"
    );

    // Tolerance of 5e-11 rad (~0.01 mas / 0.3 micrometers on Earth's surface) accounts for
    // the 4-point piecewise cubic Lagrange stencil transition across 0h UTC inside a TDB-aligned day.
    assert!(
        max_dcm_err_iers < 5e-11,
        "ITRF20 (finals2000A) BPC DCM error too large: {max_dcm_err_iers:.3e}"
    );
    assert!(
        max_dcm_err_ign < 5e-11,
        "ITRF20 (eopc04) BPC DCM error too large: {max_dcm_err_ign:.3e}"
    );
    assert!(
        max_dt_err < 1e-12,
        "ITRF20 BPC derivative error too large: {max_dt_err:.3e}"
    );
    assert!(
        max_bull_a_vs_c04_mas < 1.0,
        "Bulletin A vs 20 C04 disagreement too large: {max_bull_a_vs_c04_mas:.4} mas"
    );
}

#[test]
fn bpc_is_continuous_across_leap_second() {
    let eop = EopSeries::from_file("tests/data/finals2000A_leap2016.all", EopFormat::Iers).unwrap();
    let bpc = build_earth_bpc(&eop, None, None, 15, 86_400.0, None).unwrap();
    let almanac = Almanac::from_bpc(bpc);

    // Step across the 2016-12-31 23:59:60 UTC leap second in 10-second increments.
    let start = Epoch::from_gregorian_utc_hms(2016, 12, 31, 23, 55, 0);
    let end = Epoch::from_gregorian_utc_hms(2017, 1, 1, 0, 5, 0);

    let mut max_err = 0.0_f64;
    for epoch in TimeSeries::inclusive(start, end, 10.seconds()) {
        let dcm = almanac.rotate(GCRF, EARTH_ITRF20, epoch).unwrap();
        let sofa = celestial_to_terrestrial(epoch, &eop);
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
fn compare_itrf20_against_naif_itrf93() {
    let naif_bpc_path = "../data/earth_latest_high_prec.bpc";
    if !std::path::Path::new(naif_bpc_path).exists() {
        eprintln!("Skipping NAIF ITRF93 comparison (missing {naif_bpc_path})");
        return;
    }

    let iers = EopSeries::from_file("tests/data/finals2000A_2022.all", EopFormat::Iers).unwrap();

    let fit_start = Epoch::from_gregorian_utc_hms(2022, 1, 4, 0, 0, 0);
    let fit_end = Epoch::from_gregorian_utc_hms(2022, 1, 20, 0, 0, 0);

    let bpc_20 =
        build_earth_bpc(&iers, Some(fit_start), Some(fit_end), 15, 86_400.0, None).unwrap();
    let bpc_93 = BPC::load(naif_bpc_path).unwrap();

    // Both Earth frames (3000 and 30020) coexist in the same Almanac without collision.
    let almanac = Almanac::from_bpc(bpc_93).with_bpc(bpc_20);

    let start = Epoch::from_gregorian_utc_hms(2022, 1, 5, 12, 0, 0);
    let end = Epoch::from_gregorian_utc_hms(2022, 1, 19, 12, 0, 0);

    let mut max_93_vs_20_mas = 0.0_f64;

    for epoch in TimeSeries::inclusive(start, end, 1.days()) {
        let (_, ang_93_20_rad) =
            Quaternion::from(almanac.rotate(EARTH_ITRF93, EARTH_ITRF20, epoch).unwrap())
                .short()
                .uvec_angle_rad();
        max_93_vs_20_mas = max_93_vs_20_mas.max(ang_93_20_rad.to_degrees() * 3_600_000.0);
    }

    println!("Max 2022 rotation angle ITRF93 vs ITRF20: {max_93_vs_20_mas:.4} mas");

    // ITRF93 vs ITRF2020 differ by ~6-7 mas in 2022 (~20 cm on Earth's surface), matching
    // Altamimi's official IGN Helmert transformation parameters.
    assert!(
        max_93_vs_20_mas > 1.0 && max_93_vs_20_mas < 25.0,
        "ITRF93 vs ITRF20 angular difference out of expected range: {max_93_vs_20_mas:.4} mas"
    );
}

#[test]
fn validate_earth_bpc_reports_accurate_metrics_and_handles_edge_cases() {
    let iers = EopSeries::from_file("tests/data/finals2000A_2022.all", EopFormat::Iers).unwrap();
    let start = Epoch::from_gregorian_utc_hms(2022, 1, 10, 0, 0, 0);
    let end = Epoch::from_gregorian_utc_hms(2022, 1, 20, 0, 0, 0);

    let bpc = build_earth_bpc(&iers, Some(start), Some(end), 15, 86_400.0, None).unwrap();

    // Reject samples_per_record < 2.
    assert!(validate_earth_bpc(&bpc, &iers, 1).is_err());

    let report = validate_earth_bpc(&bpc, &iers, DEFAULT_VALIDATION_SAMPLES_PER_RECORD).unwrap();
    assert_eq!(report.reference_model, VALIDATION_REFERENCE_MODEL);
    assert_eq!(report.num_records, 10);
    assert_eq!(
        report.samples_per_record,
        DEFAULT_VALIDATION_SAMPLES_PER_RECORD
    );
    assert_eq!(
        report.total_samples,
        10 * DEFAULT_VALIDATION_SAMPLES_PER_RECORD
    );
    assert!(report.rms_error_deg.is_finite() && report.rms_error_deg >= 0.0);
    assert!(report.p95_error_deg.is_finite() && report.p95_error_deg >= 0.0);
    assert!(report.max_error_deg.is_finite() && report.max_error_deg >= report.p95_error_deg);
    assert!(report.max_error_deg >= report.rms_error_deg);
    assert!(
        report.max_error_deg < 3e-9,
        "max fitting error unexpectedly large: {:.3e} deg",
        report.max_error_deg
    );
    assert!(
        report.max_surface_error_m < 5e-4,
        "max equatorial surface error unexpectedly large: {:.3e} m",
        report.max_surface_error_m
    );
    assert!(
        (report.max_surface_error_m - report.max_error_deg.to_radians() * 6_378_137.0).abs()
            < 1e-15
    );
    assert!(
        report.max_boundary_discontinuity_deg < 3e-9,
        "max boundary discontinuity unexpectedly large: {:.3e} deg",
        report.max_boundary_discontinuity_deg
    );
    assert!(report.max_boundary_discontinuity_epoch.is_some());
    assert!(
        report.max_boundary_rate_discontinuity_deg_s < 1e-10,
        "max boundary rate discontinuity unexpectedly large: {:.3e} deg/s",
        report.max_boundary_rate_discontinuity_deg_s
    );

    // Single-record BPC has no internal boundaries.
    let end_1d = Epoch::from_gregorian_utc_hms(2022, 1, 11, 0, 0, 0);
    let bpc_1d = build_earth_bpc(&iers, Some(start), Some(end_1d), 15, 86_400.0, None).unwrap();
    let report_1d = validate_earth_bpc(&bpc_1d, &iers, 5).unwrap();
    assert_eq!(report_1d.num_records, 1);
    assert_eq!(report_1d.total_samples, 5);
    assert_eq!(report_1d.max_boundary_discontinuity_deg, 0.0);
    assert!(report_1d.max_boundary_discontinuity_epoch.is_none());
    assert_eq!(report_1d.max_boundary_rate_discontinuity_deg_s, 0.0);
}

#[test]
fn cli_write_cmt_includes_expanded_notes_and_trailing_validation_section() {
    let out_dir = std::env::temp_dir().join(format!("anise_eop_cmt_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let bpc_path = out_dir.join("test_itrf2020.bpc");

    let status = Command::new(env!("CARGO_BIN_EXE_anise-eop"))
        .args([
            "build",
            "--input",
            "tests/data/finals2000A_2022.all",
            "--format",
            "iers",
            "--start",
            "2022-01-10T00:00:00 UTC",
            "--end",
            "2022-01-15T00:00:00 UTC",
            "--output",
            bpc_path.to_str().unwrap(),
            "--write-cmt",
        ])
        .status()
        .expect("failed to execute anise-eop binary");
    assert!(status.success(), "anise-eop build exited with {status}");

    let cmt_path = out_dir.join("test_itrf2020.comments.toml");
    let cmt = std::fs::read_to_string(&cmt_path).expect("missing .comments.toml");

    // Verify single [source] table with downloaded_on (no [[sources]] array).
    assert!(cmt.contains("[source]\n"), "missing [source] table");
    assert!(
        !cmt.contains("[[sources]]"),
        "unexpected [[sources]] array in .comments.toml"
    );
    assert!(
        cmt.contains("downloaded_on = \""),
        "missing downloaded_on in [source]"
    );

    // Verify explicit --downloaded-on flag (ISO 8601 Z input) is formatted in UTC.
    let explicit_bpc_path = out_dir.join("test_itrf2020_explicit.bpc");
    let explicit_status = Command::new(env!("CARGO_BIN_EXE_anise-eop"))
        .args([
            "build",
            "--input",
            "tests/data/finals2000A_2022.all",
            "--format",
            "iers",
            "--start",
            "2022-01-10T00:00:00 UTC",
            "--end",
            "2022-01-11T00:00:00 UTC",
            "--output",
            explicit_bpc_path.to_str().unwrap(),
            "--downloaded-on",
            "2026-12-23T06:00:00Z",
            "--write-cmt",
        ])
        .status()
        .expect("failed to execute anise-eop binary");
    assert!(explicit_status.success());
    let explicit_cmt =
        std::fs::read_to_string(out_dir.join("test_itrf2020_explicit.comments.toml")).unwrap();
    assert!(
        explicit_cmt.contains("downloaded_on = \"2026-12-23T06:00:00 UTC\""),
        "unexpected downloaded_on in explicit .comments.toml:\n{explicit_cmt}"
    );

    // Verify expanded [notes] sections.
    assert!(
        cmt.contains("## Methodology"),
        "missing Methodology heading"
    );
    assert!(
        cmt.contains("IAU 2006/2000A"),
        "missing IAU 2006/2000A detail"
    );
    assert!(
        cmt.contains("(dX, dY)"),
        "missing celestial pole offsets detail"
    );
    assert!(
        cmt.contains("## Intended Usage"),
        "missing Intended Usage heading"
    );
    assert!(cmt.contains("Doppler"), "missing Doppler mention");
    assert!(
        cmt.contains("## Limitations"),
        "missing Limitations heading"
    );
    assert!(
        cmt.contains("tectonic plate motion"),
        "missing tectonic plate motion caveat"
    );
    assert!(
        cmt.contains("solid Earth tides"),
        "missing solid Earth tides caveat"
    );
    assert!(
        cmt.contains("ocean loading"),
        "missing ocean loading caveat"
    );

    // Verify [validation] is the final TOML section and contains all expected keys.
    let notes_pos = cmt.find("[notes]").expect("missing [notes] section");
    let val_pos = cmt
        .find("[validation]")
        .expect("missing [validation] section");
    assert!(
        val_pos > notes_pos,
        "[validation] must appear after [notes]"
    );
    let val_section = &cmt[val_pos..];
    for key in [
        "reference_model =",
        "num_records = 5",
        "samples_per_record = 37",
        "total_samples = 185",
        "rms_error_deg =",
        "p95_error_deg =",
        "max_error_deg =",
        "max_error_epoch =",
        "max_surface_error_m =",
        "max_boundary_discontinuity_deg =",
        "max_boundary_discontinuity_epoch =",
        "max_boundary_rate_discontinuity_deg_s =",
    ] {
        assert!(
            val_section.contains(key),
            "missing `{key}` in [validation]:\n{val_section}"
        );
    }

    let _ = std::fs::remove_dir_all(&out_dir);
}
