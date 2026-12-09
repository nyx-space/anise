/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use anise::ephemerides::ephemeris::LocalFrame;
use anise::math::{Matrix3, Vector6};
use anise::prelude::{Epoch, Frame, Orbit};
use approx::assert_abs_diff_eq;
use rstest::rstest;

#[rstest]
#[case(LocalFrame::NTW, Matrix3::new(0., 0., 1., 0.6, -0.8, 0., 0.8, 0.6, 0.))]
#[case(LocalFrame::LVLH, Matrix3::new(0., -1., 0., -1., 0., 0., 0., 0., -1.))]
#[case(LocalFrame::EQW, Matrix3::new(0., 0., 1., 1., 0., 0., 0., 1., 0.))]
#[case(LocalFrame::PQW, Matrix3::new(0., 0., 1., 3. / 10_f64.sqrt(), 1. / 10_f64.sqrt(), 0., -1. / 10_f64.sqrt(), 3. / 10_f64.sqrt(), 0.))]
fn local_frame_axes(#[case] frame: LocalFrame, #[case] expected: Matrix3) {
    let mut earth = Frame::new(399, 1);
    // Choose GM so the eccentricity vector is (0, 0.6, -0.2).
    earth.mu_km3_s2 = Some(560_000.);
    let orbit = Orbit::new(0., 0., 7000., 0., -8., 6., Epoch::from_tdb_seconds(0.), earth);

    let dcm = orbit.dcm3x3_to_inertial(frame).unwrap();
    assert_abs_diff_eq!(dcm.rot_mat, expected, epsilon = 1e-12);
}

#[test]
fn local_frame_transport() {
    let mut earth = Frame::new(399, 1);
    earth.mu_km3_s2 = Some(343_000.);
    let orbit = Orbit::new(7000., 0., 0., 0., 7., 0., Epoch::from_tdb_seconds(0.), earth);
    let offset = Vector6::new(1., 0., 0., 0., 0., 0.);

    // A 1 km radial offset in a circular orbit rotating at 0.001 rad/s.
    let rotating = orbit.dcm_to_inertial(LocalFrame::NTW).unwrap();
    assert_abs_diff_eq!(
        rotating.state_dcm() * offset,
        Vector6::new(1., 0., 0., 0., 0.001, 0.),
        epsilon = 1e-9
    );

    let inertial = orbit.dcm_to_inertial(LocalFrame::NTWInertial).unwrap();
    assert_abs_diff_eq!(inertial.state_dcm() * offset, offset, epsilon = 1e-12);
}

#[test]
fn undefined_local_frames() {
    let mut earth = Frame::new(399, 1);
    earth.mu_km3_s2 = Some(343_000.);
    let orbit = Orbit::new(7000., 0., 0., 0., 7., 0., Epoch::from_tdb_seconds(0.), earth);

    assert!(orbit.dcm3x3_to_inertial(LocalFrame::EQW).is_err());
    assert!(orbit.dcm3x3_to_inertial(LocalFrame::PQW).is_err());
}

#[test]
fn local_frame_names() {
    assert_eq!("RTN".parse::<LocalFrame>().unwrap(), LocalFrame::RIC);
    assert_eq!("NTW".parse::<LocalFrame>().unwrap(), LocalFrame::NTW);
    assert_eq!(
        "NTW_INERTIAL".parse::<LocalFrame>().unwrap(),
        LocalFrame::NTWInertial
    );
    assert!("NSW".parse::<LocalFrame>().is_err());
}
