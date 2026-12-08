/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use anise::ephemerides::ephemeris::{
    Covariance, Ephemeris, EphemerisRecord, EphemerisSegment, LocalFrame,
};
use anise::math::{Matrix3, Matrix6, Vector3};
use anise::naif::daf::DafDataType;
use anise::prelude::{Frame, Orbit};
use anise::time::Epoch;
use std::collections::BTreeMap;

fn orbit(ecc: f64, inclination: f64) -> Orbit {
    let mut frame = Frame::new(399, 1);
    frame.mu_km3_s2 = Some(398600.4418);
    Orbit::try_keplerian(
        12000.0,
        ecc,
        inclination,
        31.0,
        47.0,
        23.0,
        Epoch::from_tdb_seconds(0.0),
        frame,
    )
    .unwrap()
}

fn frames() -> [LocalFrame; 14] {
    use LocalFrame::*;
    [
        Inertial,
        RIC,
        RCN,
        VNC,
        TNW,
        NTW,
        LVLH,
        EQW,
        PQW,
        RICInertial,
        VNCInertial,
        TNWInertial,
        NTWInertial,
        LVLHInertial,
    ]
}

#[test]
fn names_defaults_and_unknowns() {
    for frame in frames() {
        assert_eq!(frame.to_string().parse::<LocalFrame>().unwrap(), frame);
        assert_eq!(
            serde_yml::from_str::<LocalFrame>(&serde_yml::to_string(&frame).unwrap()).unwrap(),
            frame
        );
    }
    for name in ["RIC", "RTN", "RSW", "RSW_ROTATING"] {
        assert_eq!(name.parse::<LocalFrame>().unwrap(), LocalFrame::RIC);
    }
    assert_eq!("VNC".parse::<LocalFrame>().unwrap(), LocalFrame::VNC);
    assert_eq!("LVLH".parse::<LocalFrame>().unwrap(), LocalFrame::LVLH);
    assert_eq!("EQW".parse::<LocalFrame>().unwrap(), LocalFrame::EQW);
    for name in ["EQW_ROTATING", "PQW_ROTATING", "NSW", "unknown"] {
        assert!(name.parse::<LocalFrame>().is_err());
    }
}

#[test]
fn sana_axes_from_eutelsat_opm() {
    use anise::ephemerides::opm::Opm;

    let mut state = Opm::from_ccsds_opm_file("../data/tests/ccsds/opm/eutelsat_w4.opm")
        .unwrap()
        .orbit;
    // GM, Cartesian state and orbital elements from the GSOC OPM.
    state.frame.mu_km3_s2 = Some(398600.4415);
    let r = Vector3::new(6655.9942, -40218.5751, -82.9177).normalize();
    let v = Vector3::new(3.11548208, 0.47042605, -0.00101495).normalize();
    let (so, co) = 17.604721_f64.to_radians().sin_cos();
    let (sw, cw) = 218.242943_f64.to_radians().sin_cos();
    let (si, ci) = 0.117746_f64.to_radians().sin_cos();
    let w = Vector3::new(so * si, -co * si, ci);
    let ascending_node = Vector3::new(co, so, 0.0);
    let periapsis = Vector3::new(co * cw - so * sw * ci, so * cw + co * sw * ci, sw * si);
    for (frame, expected) in [
        (LocalFrame::NTW, [v.cross(&w), v, w]),
        (LocalFrame::LVLH, [w.cross(&r), -w, -r]),
        (
            LocalFrame::EQW,
            [ascending_node, w.cross(&ascending_node), w],
        ),
        (LocalFrame::PQW, [periapsis, w.cross(&periapsis), w]),
    ] {
        let dcm = state.dcm3x3_to_inertial(frame).unwrap();
        assert!(
            // The OPM's published Cartesian and Keplerian values are rounded.
            (dcm.rot_mat - Matrix3::from_columns(&expected)).norm() < 1e-6,
            "{frame}"
        );
    }
    let state = orbit(0.3, 42.0);
    for frame in frames() {
        let dcm = state.dcm_to_inertial(frame).unwrap();
        assert!((dcm.rot_mat.transpose() * dcm.rot_mat - Matrix3::identity()).norm() < 1e-12);
        assert!((dcm.rot_mat.determinant() - 1.0).abs() < 1e-12);
        assert_eq!(dcm.rot_mat_dt.is_some(), frame.is_rotating());
    }
}

#[test]
fn rotating_transport_is_not_quasi_inertial() {
    let state = orbit(0.3, 42.0);
    let rotating = state.dcm_to_inertial(LocalFrame::NTW).unwrap();
    let inertial = state.dcm_to_inertial(LocalFrame::NTWInertial).unwrap();
    assert_eq!(rotating.rot_mat, inertial.rot_mat);
    assert!(rotating.rot_mat_dt.unwrap().norm() > 1e-5);
    assert!((rotating.state_dcm() - inertial.state_dcm()).norm() > 1e-5);
    let record = EphemerisRecord {
        orbit: state,
        covar: Some(Covariance {
            matrix: Matrix6::identity(),
            local_frame: LocalFrame::Inertial,
        }),
    };
    for frame in frames() {
        let local = record.covar_in_frame(frame).unwrap().unwrap();
        let restored = EphemerisRecord {
            orbit: state,
            covar: Some(local),
        }
        .covar_in_frame(LocalFrame::Inertial)
        .unwrap()
        .unwrap();
        assert!((restored.matrix - Matrix6::identity()).norm() < 1e-10);
    }
    assert!(
        (record
            .covar_in_frame(LocalFrame::NTW)
            .unwrap()
            .unwrap()
            .matrix
            - record
                .covar_in_frame(LocalFrame::NTWInertial)
                .unwrap()
                .unwrap()
                .matrix)
            .norm()
            > 1e-5
    );
}

#[test]
fn singular_frames_return_errors() {
    assert!(orbit(0.3, 0.0).dcm_to_inertial(LocalFrame::EQW).is_err());
    assert!(orbit(0.0, 42.0).dcm_to_inertial(LocalFrame::PQW).is_err());
    let mut radial = orbit(0.3, 42.0);
    radial.velocity_km_s = radial.radius_km;
    for frame in [
        LocalFrame::NTW,
        LocalFrame::LVLH,
        LocalFrame::EQW,
        LocalFrame::PQW,
    ] {
        assert!(radial.dcm_to_inertial(frame).is_err());
    }
}

// The old CCSDS writer emitted RTN/TNW; an old reader must still understand
// those frames. RCN was an alias of RIC in the OPM writer and in the DCM API.
fn expected_ccsds_token(frame: LocalFrame) -> Option<&'static str> {
    use LocalFrame::*;
    match frame {
        RIC | RCN => Some("RTN"),
        TNW => Some("TNW"),
        RICInertial => Some("RSW_INERTIAL"),
        TNWInertial => Some("TNW_INERTIAL"),
        VNC => Some("VNC_ROTATING"),
        VNCInertial => Some("VNC_INERTIAL"),
        NTW => Some("NTW_ROTATING"),
        NTWInertial => Some("NTW_INERTIAL"),
        LVLH => Some("LVLH_ROTATING"),
        LVLHInertial => Some("LVLH_INERTIAL"),
        EQW => Some("EQW_INERTIAL"),
        PQW => Some("PQW_INERTIAL"),
        _ => None,
    }
}

fn expected_read_frame(frame: LocalFrame) -> LocalFrame {
    if frame == LocalFrame::RCN {
        LocalFrame::RIC
    } else {
        frame
    }
}

#[test]
fn oem_covariance_frame_roundtrip_preserves_semantics() {
    let state = orbit(0.3, 42.0);
    for (idx, frame) in frames().into_iter().enumerate() {
        let mut states = BTreeMap::new();
        states.insert(
            state.epoch,
            EphemerisRecord {
                orbit: state,
                covar: Some(Covariance {
                    matrix: Matrix6::identity(),
                    local_frame: frame,
                }),
            },
        );
        let next = state
            .at_epoch(state.epoch + anise::time::Unit::Second)
            .unwrap();
        states.insert(
            next.epoch,
            EphemerisRecord {
                orbit: next,
                covar: Some(Covariance {
                    matrix: Matrix6::identity(),
                    local_frame: frame,
                }),
            },
        );
        let ephemeris = Ephemeris {
            object_id: "test".into(),
            segments: vec![EphemerisSegment::from_state_data(
                DafDataType::Type9LagrangeUnequalStep,
                1,
                states,
            )],
        };
        let path =
            std::env::temp_dir().join(format!("anise-sana-{}-{idx}.oem", std::process::id()));
        ephemeris.write_ccsds_oem(&path, None, None).unwrap();
        if let Some(token) = expected_ccsds_token(frame) {
            let output = std::fs::read_to_string(&path).unwrap();
            let expected = format!("COV_REF_FRAME = {token}");
            assert!(output.lines().any(|line| line == expected), "{frame}");
        }
        let loaded = Ephemeris::from_ccsds_oem_file(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let covariance = loaded.segments[0]
            .state_data
            .values()
            .next()
            .unwrap()
            .covar
            .unwrap();
        assert_eq!(covariance.local_frame, expected_read_frame(frame));
        assert_eq!(
            state
                .dcm_to_inertial(covariance.local_frame)
                .unwrap()
                .state_dcm(),
            state.dcm_to_inertial(frame).unwrap().state_dcm()
        );
        assert_eq!(covariance.matrix, Matrix6::identity());
    }
}

#[test]
fn opm_covariance_and_maneuver_roundtrip_preserves_frame_selection() {
    use anise::ephemerides::opm::{Maneuver, Opm};
    use anise::time::Duration;
    for (idx, frame) in frames().into_iter().enumerate() {
        let mut opm = Opm::new(orbit(0.3, 42.0));
        opm.object_name = "frame-test".into();
        opm.object_id = "test".into();
        opm.covariance = Some(Covariance {
            matrix: Matrix6::identity(),
            local_frame: frame,
        });
        opm.add_maneuver(Maneuver {
            epoch_ignition: opm.orbit.epoch,
            duration: Duration::ZERO,
            delta_mass_kg: 0.0,
            ref_frame: frame,
            delta_v_km_s: Vector3::new(0.0, 0.0, 1.0),
        });
        let path =
            std::env::temp_dir().join(format!("anise-sana-{}-{idx}.opm", std::process::id()));
        opm.write_ccsds_opm(&path, None, None).unwrap();
        if let Some(token) = expected_ccsds_token(frame) {
            let output = std::fs::read_to_string(&path).unwrap();
            for key in ["COV_REF_FRAME", "MAN_REF_FRAME"] {
                let expected = format!("{key} = {token}");
                assert!(output.lines().any(|line| line == expected), "{frame}");
            }
        }
        let loaded = Opm::from_ccsds_opm_file(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(
            loaded.covariance.unwrap().local_frame,
            expected_read_frame(frame)
        );
        assert_eq!(loaded.maneuvers[0].ref_frame, expected_read_frame(frame));
    }
}
