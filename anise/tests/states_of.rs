// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use anise::{
    constants::frames::{EARTH_ICRS, IAU_EARTH_FRAME, SSB_ICRS},
    prelude::{Aberration, Almanac, Epoch},
};

#[test]
fn states_of_empty_and_self_need_no_kernel() {
    let alm = Almanac::default();
    let epoch = Epoch::from_et_seconds(0.0);
    assert!(
        alm.states_of(&[], EARTH_ICRS, epoch, Aberration::CN_S)
            .unwrap()
            .is_empty()
    );
    let same = alm
        .states_of(&[399, 399], EARTH_ICRS, epoch, Aberration::CN_S)
        .unwrap();
    assert_eq!(same.len(), 2);
    for state in same {
        assert!(
            state
                .radius_km
                .iter()
                .chain(state.velocity_km_s.iter())
                .all(|x| *x == 0.0)
        );
    }
}

#[test]
fn states_of_preserves_duplicates_order_bits_and_first_error() {
    let alm = Almanac::new("../data/de440s.bsp")
        .unwrap()
        .load("../data/pck11.pca")
        .unwrap();
    let utc = Epoch::from_unix_seconds(1_767_225_600.25);
    let targets = [399, 301, 10, 301, 399, 0, 4, 301];
    for observer in [EARTH_ICRS, IAU_EARTH_FRAME, SSB_ICRS] {
        for epoch in [utc, Epoch::from_et_seconds(utc.to_et_seconds())] {
            for correction in [
                None,
                Aberration::LT,
                Aberration::LT_S,
                Aberration::CN,
                Aberration::CN_S,
                Aberration::XLT,
                Aberration::XLT_S,
                Aberration::XCN,
                Aberration::XCN_S,
            ] {
                let single = alm.states_of(&[301], observer, epoch, correction).unwrap();
                assert_eq!(single.len(), 1);
                let reference = alm.state_of(301, observer, epoch, correction).unwrap();
                assert_eq!(single[0].epoch, reference.epoch);
                assert!(single[0].frame.frame_match(reference.frame));
                for axis in 0..3 {
                    assert_eq!(
                        single[0].radius_km[axis].to_bits(),
                        reference.radius_km[axis].to_bits()
                    );
                    assert_eq!(
                        single[0].velocity_km_s[axis].to_bits(),
                        reference.velocity_km_s[axis].to_bits()
                    );
                }
                let states = alm
                    .states_of(&targets, observer, epoch, correction)
                    .unwrap();
                assert_eq!(targets.len(), states.len());
                for (state, target) in states.iter().zip(targets) {
                    let scalar = alm.state_of(target, observer, epoch, correction).unwrap();
                    assert_eq!(state.epoch, scalar.epoch);
                    assert!(state.frame.frame_match(scalar.frame));
                    for axis in 0..3 {
                        assert_eq!(
                            state.radius_km[axis].to_bits(),
                            scalar.radius_km[axis].to_bits()
                        );
                        assert_eq!(
                            state.velocity_km_s[axis].to_bits(),
                            scalar.velocity_km_s[axis].to_bits()
                        );
                    }
                }
                let err = alm
                    .states_of(&[301, 9999, 9998], observer, epoch, correction)
                    .unwrap_err();
                assert_eq!(
                    err,
                    alm.state_of(9999, observer, epoch, correction).unwrap_err()
                );
            }
        }
    }
}

#[test]
fn states_of_honors_kernel_precedence() {
    let original = Almanac::new("../data/de440s.bsp").unwrap();
    let epoch = Epoch::from_unix_seconds(1767225600.);
    // Change only the in-memory overlay's index so object 4 resolves to
    // another segment. Both physical kernels cover the selected time.
    let mut overlay = original.spk_data.get_index(0).unwrap().1.clone();
    let mut alternate = overlay.index[&5].clone();
    alternate[0].0.target_id = 4;
    overlay.index.insert(4, alternate);
    let a = original
        .clone()
        .with_spk_as(overlay, Some("test-overlay".to_owned()));
    let targets = [4, 301, 4];
    let got = a
        .states_of(&targets, EARTH_ICRS, epoch, Aberration::CN_S)
        .unwrap();
    assert_ne!(
        got[0].radius_km,
        original
            .state_of(4, EARTH_ICRS, epoch, Aberration::CN_S)
            .unwrap()
            .radius_km
    );
    for (i, id) in targets.into_iter().enumerate() {
        let expected = a.state_of(id, EARTH_ICRS, epoch, Aberration::CN_S).unwrap();
        for j in 0..3 {
            assert_eq!(
                got[i].radius_km[j].to_bits(),
                expected.radius_km[j].to_bits()
            );
            assert_eq!(
                got[i].velocity_km_s[j].to_bits(),
                expected.velocity_km_s[j].to_bits()
            );
        }
    }
}
