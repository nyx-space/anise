/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use std::mem::size_of_val;

use anise::{
    constants::frames::{EARTH_ITRF93, EARTH_MOON_BARYCENTER_ICRS, MOON_ICRS},
    math::rotation::Quaternion,
    naif::{
        Endian,
        daf::{DAF, NAIFDataSet, datatypes::Type2ChebyshevSet},
        pck::BPCSummaryRecord,
        spk::summary::SPKSummaryRecord,
    },
    prelude::*,
};

#[test]
fn test_binary_pck_load() {
    let _ = pretty_env_logger::try_init();

    // Using the DE421 as demo because the correct data is in the DAF documentation
    let filename = "../data/earth_latest_high_prec.bpc";
    let bytes = std::fs::read(filename).unwrap();

    let mut high_prec = DAF::<BPCSummaryRecord>::parse(bytes.into()).unwrap();
    high_prec.set_crc32();

    assert_eq!(high_prec.crc32(), 0x97bca34c);
    assert!(high_prec.scrub().is_ok());

    let name_rcrd = high_prec.name_record(None).unwrap();
    let summary_size = high_prec.file_record().unwrap().summary_size();
    for idx in 0..name_rcrd.num_entries(summary_size) {
        let summary = &high_prec.data_summaries(None).unwrap()[idx];
        if summary.is_empty() {
            break;
        }
        let name = name_rcrd.nth_name(idx, summary_size);
        println!("{name} -> {summary:?}");
    }
}

#[test]
fn test_spk_load_bytes() {
    let _ = pretty_env_logger::try_init();

    // Using the DE421 as demo because the correct data is in the DAF documentation
    let bytes = std::fs::read("../data/de421.bsp").unwrap();

    let mut de421 = DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
    de421.set_crc32();

    assert_eq!(de421.crc32(), 0x5c78bc13);
    assert!(de421.scrub().is_ok());

    assert_eq!(de421.file_record().unwrap().nd, 2);
    assert_eq!(de421.file_record().unwrap().ni, 6);
    assert_eq!(
        de421.file_record().unwrap().identification().unwrap(),
        "SPK"
    );
    assert_eq!(
        de421.file_record().unwrap().internal_filename().unwrap(),
        "NIO2SPK"
    );
    assert_eq!(de421.file_record().unwrap().forward, 4);
    assert_eq!(de421.file_record().unwrap().backward, 4);
    assert_eq!(
        de421.file_record().unwrap().endianness().unwrap(),
        Endian::Little
    );
    assert_eq!(de421.daf_summary(None).unwrap().num_summaries(), 15);
    assert_eq!(de421.daf_summary(None).unwrap().next_record(), 0);
    assert_eq!(de421.daf_summary(None).unwrap().prev_record(), 0);

    println!("{}", de421.comments().unwrap().unwrap());

    // From Python jplephem, an inspection of the coefficients of the DE421 file shows the number of segments we should have.
    // // So let's add it here as a test.
    // // >>> from jplephem.spk import SPK
    // // >>> de421 = SPK.open('../anise.rs/data/de421.bsp')
    // // >>> [c.load_array()[2].shape[1] for c in de421.segments]
    let seg_len: &[usize] = &[
        7040, 3520, 3520, 1760, 1760, 1760, 1760, 1760, 1760, 3520, 14080, 14080, 1, 1, 1,
    ];

    let name_rcrd = de421.name_record(None).unwrap();
    let summary_size = de421.file_record().unwrap().summary_size();

    for (n, segment) in seg_len
        .iter()
        .enumerate()
        .take(de421.daf_summary(None).unwrap().num_summaries())
    {
        let name = name_rcrd.nth_name(n, summary_size);
        let summary = &de421.data_summaries(None).unwrap()[n];

        println!("{name} -> {summary}");
        // We know that the DE421 data is all in Type 2
        let data_set = de421.nth_data::<Type2ChebyshevSet>(None, n).unwrap();
        assert_eq!(data_set.num_records, *segment);
        if summary.target_id == 301 {
            assert_eq!(
                summary.start_idx, 944041,
                "Invalid start of coeff index for DE421"
            );
            assert!(
                (summary.start_epoch_et_s - -3169195200.0).abs() < 2e-16,
                "Invalid start time"
            );
            assert_eq!(
                data_set.interval_length,
                345600.0.seconds(),
                "Invalid interval length (in seconds) for DE421"
            );
            assert_eq!(data_set.rsize, 41, "Invalid rsize for DE421");
            assert_eq!(
                data_set.init_epoch,
                Epoch::from_et_seconds(-3169195200.0),
                "Invalid start time"
            );
        }
    }

    // Try to grab some data here!
    let data_set = de421.nth_data::<Type2ChebyshevSet>(None, 3).unwrap();
    println!("{data_set}");

    // Put this in a context
    let default_almanac = Almanac::default();
    assert_eq!(default_almanac.num_loaded_spk(), 0);
    let spice = default_almanac.with_spk(de421);
    assert_eq!(spice.num_loaded_spk(), 1);

    // Now load another DE file
    // NOTE: Rust has strict lifetime requirements, and the Spice Context is set up such that loading another dataset will return a new context with that data set loaded in it.
    {
        let bytes = std::fs::read("../data/de440.bsp").unwrap();
        let de440 = DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        let spice = spice.clone().with_spk(de440);

        // And another
        let bytes = std::fs::read("../data/de440s.bsp").unwrap();
        let de440 = DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        let spice = spice.with_spk(de440);

        println!("{}", size_of_val(&spice));
        assert_eq!(spice.num_loaded_spk(), 3);
        // assert_eq!(default_almanac.num_loaded_spk(), 0);
    }

    println!("{}", size_of_val(&spice));
}

#[test]
fn test_invalid_load() {
    let _ = pretty_env_logger::try_init();

    // Check that it doesn't fail if the file does not exist
    assert!(BPC::load("i_dont_exist.bpc").is_err());
    // Check that a file that's too small does not panic
    assert!(BPC::load("../.gitattributes").is_err());
}

#[test]
fn test_spk_mut_summary_name() {
    let _ = pretty_env_logger::try_init();

    let path = "../data/variable-seg-size-hermite.bsp";
    let output_path = "../target/rename-test.bsp";

    let mut my_spk = SPK::load(path).unwrap().to_mutable();

    let summary_size = my_spk.file_record().unwrap().summary_size();

    let mut name_rcrd = my_spk.name_record(None).unwrap();

    // Rename all summaries
    for sno in 0..my_spk.data_summaries(None).unwrap().len() {
        name_rcrd.set_nth_name(
            sno,
            summary_size,
            &format!("Renamed #{sno} (ANISE by Nyx Space)"),
        );
    }
    my_spk.set_name_record(name_rcrd).unwrap();

    my_spk.persist(output_path).unwrap();

    // Check that the written file is correct.
    let reloaded = SPK::load(output_path).unwrap();
    assert_eq!(
        reloaded
            .name_record(None)
            .unwrap()
            .nth_name(0, summary_size),
        "Renamed #0 (ANISE by Nyx Space)"
    );
}

#[test]
fn test_spk_truncate_cheby() {
    let _ = pretty_env_logger::try_init();

    let path = "../data/de440s.bsp";

    let my_spk = SPK::load(path).unwrap();

    // Check that we correctly throw an error if the nth data does not exist.
    assert!(my_spk.nth_data::<Type2ChebyshevSet>(None, 100).is_err());

    let idx = 10;

    let summary = my_spk.data_summaries(None).unwrap()[idx];
    let segment = my_spk.nth_data::<Type2ChebyshevSet>(None, idx).unwrap();

    let orig_init_epoch = segment.init_epoch;

    let new_start = summary.start_epoch() + Unit::Day * 16;

    let updated_segment = segment.truncate(&summary, Some(new_start), None).unwrap();

    assert!(
        updated_segment.init_epoch - orig_init_epoch <= Unit::Day * 16,
        "truncated too much data"
    );

    assert_ne!(
        updated_segment.init_epoch, orig_init_epoch,
        "truncated too little data"
    );

    // Now we can grab a mutable version of the SPK and modify it.
    let mut my_spk_trunc = my_spk.clone().to_mutable();
    assert!(
        my_spk_trunc
            .set_nth_data(idx, updated_segment, new_start, summary.end_epoch())
            .is_ok()
    );

    // Serialize the data into a new BSP and confirm that we've updated everything.
    let output_path = "../target/truncated-de440s.bsp";
    my_spk_trunc.persist(output_path).unwrap();

    let reloaded = SPK::load(output_path).unwrap();
    let summary = reloaded.data_summaries(None).unwrap()[idx];
    assert_eq!(summary.start_epoch(), new_start);

    // Verify the persisted file has valid, queryable ephemeris data.
    let almanac = Almanac::default().with_spk(reloaded);
    let query_epoch = new_start + Unit::Day * 1;
    let state = almanac
        .translate_geometric(MOON_ICRS, EARTH_MOON_BARYCENTER_ICRS, query_epoch)
        .unwrap();
    assert!(
        state.radius_km.norm() > 0.0,
        "expected non-zero position from truncated+persisted BSP"
    );

    // Test that we can remove segments all togethet
    let mut my_spk_rm = my_spk.clone().to_mutable();
    assert!(my_spk_rm.delete_nth_data(idx).is_ok());

    // Serialize the data into a new BSP and confirm that we've updated everything.
    let output_path = "../target/rm-de440s.bsp";
    my_spk_rm.persist(output_path).unwrap();

    let reloaded = SPK::load(output_path).unwrap();
    assert!(
        reloaded.summary_from_id(301).is_err(),
        "summary 301 not removed"
    );
}

#[test]
fn test_multisummary_daf_gh420() {
    use anise::naif::pretty_print::NAIFPrettyPrint;
    let _ = pretty_env_logger::try_init();

    let filename = "../data/earth_2025_250826_2125_predict.bpc";

    let large_daf = DAF::<BPCSummaryRecord>::load(filename).unwrap();

    let first_summary = large_daf.daf_summary(None).unwrap();

    assert!(!first_summary.is_final_record());

    let second_summary = large_daf
        .daf_summary(Some(first_summary.next_record()))
        .unwrap();

    assert!(second_summary.is_final_record());

    assert_eq!(second_summary.num_summaries(), 12);

    println!("{}", large_daf.describe_in(TimeScale::ET, None));

    // Check that we can query this ephem on the very last segment.
    let almanac = Almanac::from_bpc(large_daf);

    let (_, end_epoch) = almanac.bpc_domain(3000).unwrap();
    println!("{end_epoch:?}");
    assert!(end_epoch > Epoch::from_gregorian_utc_at_midnight(2125, 11, 22));

    let q: Quaternion = almanac
        .rotation_to_parent(EARTH_ITRF93, end_epoch)
        .unwrap()
        .into();
    println!("{q}");
}

#[test]
fn test_foreign_daf_crc32() {
    let filename = if cfg!(target_endian = "little") {
        "../data/gmat-hermite-big-endian.bsp"
    } else {
        "../data/gmat-hermite.bsp"
    };
    use anise::errors::IntegrityError;
    use anise::naif::daf::{DAFError, file_record::FileRecordError};

    let bytes = bytes::Bytes::from(std::fs::read(filename).unwrap());
    let file_crc = crc32fast::hash(&bytes);
    assert_eq!(
        SPK::check_then_parse(bytes.clone(), file_crc.wrapping_add(1)),
        Err(DAFError::DAFIntegrity {
            source: IntegrityError::ChecksumInvalid {
                expected: Some(file_crc.wrapping_add(1)),
                computed: file_crc,
            },
        })
    );
    assert!(matches!(
        SPK::check_then_parse(bytes.clone(), file_crc),
        Err(DAFError::FileRecord {
            source: FileRecordError::WrongEndian,
            ..
        })
    ));

    let daf = SPK::parse(bytes).unwrap();
    let resident_crc = daf.crc32();
    assert_ne!(file_crc, resident_crc);
    let native = daf.bytes;
    let native_ptr = native.as_ptr();
    let checked = SPK::check_then_parse(native, resident_crc).unwrap();
    assert_eq!(checked.bytes.as_ptr(), native_ptr);
    assert_eq!(checked.crc32, Some(resident_crc));
    assert!(checked.scrub().is_ok());

    let mut checked = checked.to_mutable();
    checked.bytes[0] ^= 1;
    assert!(checked.scrub().is_err());
}

#[test]
fn test_deep_impact_type8() {
    // NAIF Deep Impact archive, di_finalenc_nav_v1.bsp (BIG-IEEE).
    // Reference: BINGO conversion to LTL-IEEE, then SpiceyPy spkgeo(-140, et, "J2000", 1000093).
    let almanac = Almanac::default().with_spk(SPK::load("../data/di_finalenc_nav_v1.bsp").unwrap());
    let target = Frame::from_ephem_icrs(-140);
    let center = Frame::from_ephem_icrs(1000093);
    let reference: [(f64, [f64; 6]); 3] = [
        (
            173686107.0,
            [
                366904.96607056895,
                144121.68403897676,
                -184350.54751756287,
                -8.602558,
                -3.3705549999999995,
                4.311428,
            ],
        ),
        (
            173728849.0,
            [
                -785.585968496603,
                57.4268120068539,
                -71.50288686995113,
                -8.602557000000001,
                -3.3705560000000006,
                4.311428,
            ],
        ),
        (
            173771592.0,
            [
                -368484.1571086923,
                -144011.4910969958,
                184210.43735793568,
                -8.602520040474802,
                -3.3706429999999994,
                4.311329,
            ],
        ),
    ];
    for (et, expected) in reference {
        let state = almanac
            .translate_geometric(target, center, Epoch::from_et_seconds(et))
            .unwrap();
        for (actual, expected) in state
            .radius_km
            .iter()
            .chain(state.velocity_km_s.iter())
            .copied()
            .zip(expected)
        {
            assert!(
                (actual - expected).abs() <= 8.0 * f64::EPSILON * expected.abs().max(1.0),
                "{et}: {actual} != {expected}"
            );
        }
    }
}
