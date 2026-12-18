// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
use anise::naif::{
    daf::{NAIFDataSet, datatypes::Type2ChebyshevSet},
    spk::summary::SPKSummaryRecord,
};
#[test]
fn type2_rejects_invalid_metadata_during_evaluation() {
    let summary = SPKSummaryRecord {
        start_epoch_et_s: 0.,
        end_epoch_et_s: 20.,
        ..Default::default()
    };
    for field in 0..2 {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut row = [10., 10., 1., 2., 3., 4., 5., 6., 0., 20., 8., 1.];
            row[field] = value;
            let data = Type2ChebyshevSet::from_f64_slice(&row).unwrap();
            for deriv in [true, false] {
                assert!(data.evaluate(12., &summary, deriv).is_err());
            }
            assert!(data.nth_record(0).is_err());
        }
    }
}
#[test]
fn type2_preserves_trimmed_origin_and_interval_radius() {
    let summary = SPKSummaryRecord {
        start_epoch_et_s: 3.,
        end_epoch_et_s: 38.,
        ..Default::default()
    };
    let row = [
        10., 11., 1., 2., 3., 4., 5., 6., 30., 11., 7., 8., 9., 10., 11., 12., 0., 20., 8., 2.,
    ];
    let data = Type2ChebyshevSet::from_f64_slice(&row).unwrap();
    let (p, v) = data.evaluate(20., &summary, true).unwrap();
    assert_eq!(p.as_slice(), &[-1., -1., -1.]);
    assert_eq!(v.as_slice(), &[0.8, 1., 1.2]);
    let (p2, v2) = data.evaluate(20., &summary, false).unwrap();
    assert_eq!(p, p2);
    assert_eq!(v2.as_slice(), &[0.; 3]);
    assert_eq!(data.nth_record(0).unwrap().radius.to_seconds(), 11.);
}
