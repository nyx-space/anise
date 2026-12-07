/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use anise::naif::daf::{
    NAIFDataSet, NAIFSummaryRecord, convert_daf_endianness,
    datatypes::{HermiteSetType13, Type2ChebyshevSet},
};
use anise::naif::{BPC, Endian, SPK};
use std::path::PathBuf;

// Construct both orders independently using Rust's explicit integer/f64 encoders.
fn fixture(big: bool, pck: bool, multiple: bool) -> Vec<u8> {
    let mut bytes = vec![0; if multiple { 7 * 1024 } else { 4 * 1024 }];
    bytes[..8].copy_from_slice(if pck { b"DAF/PCK " } else { b"DAF/SPK " });
    bytes[16..76].fill(b' ');
    bytes[96..104].copy_from_slice(b"COMMENTS");
    bytes[88..96].copy_from_slice(if big { b"BIG-IEEE" } else { b"LTL-IEEE" });
    fn u32_at(bytes: &mut [u8], at: usize, val: u32, big: bool) {
        bytes[at..at + 4].copy_from_slice(&if big {
            val.to_be_bytes()
        } else {
            val.to_le_bytes()
        });
    }
    fn f64_at(bytes: &mut [u8], at: usize, val: f64, big: bool) {
        bytes[at..at + 8].copy_from_slice(&if big {
            val.to_be_bytes()
        } else {
            val.to_le_bytes()
        });
    }
    for (at, val) in [
        (8, 2),
        (12, if pck { 5 } else { 6 }),
        (76, 2),
        (80, if multiple { 5 } else { 2 }),
        (84, if multiple { 778 } else { 394 }),
    ] {
        u32_at(&mut bytes, at, val, big);
    }
    for index in 0..if multiple { 2 } else { 1 } {
        let base = (1 + index * 3) * 1024;
        f64_at(
            &mut bytes,
            base,
            if index == 0 && multiple { 5.0 } else { 0.0 },
            big,
        );
        f64_at(
            &mut bytes,
            base + 8,
            if index == 1 { 2.0 } else { 0.0 },
            big,
        );
        f64_at(&mut bytes, base + 16, 1.0, big);
        f64_at(&mut bytes, base + 24, 0.0, big);
        f64_at(&mut bytes, base + 32, 10.0, big);
        let first = (385 + index * 384) as u32;
        let ints = if pck {
            vec![3000 + index as u32, 1, 2, first, first + 8]
        } else {
            vec![499 + index as u32, 0, 1, 2, first, first + 8]
        };
        for (i, value) in ints.into_iter().enumerate() {
            u32_at(&mut bytes, base + 40 + i * 4, value, big);
        }
        // A nonzero odd-NI padding word and unused bytes must not be swapped.
        if pck {
            bytes[base + 60..base + 64].copy_from_slice(b"PAD!");
        }
        bytes[base + 1024..base + 1024 + 40].fill(b' ');
        bytes[base + 1024..base + 1024 + 7].copy_from_slice(b"SEGMENT");
        for (i, value) in [5.0, 5.0, 1.0, 2.0, 3.0, 0.0, 10.0, 5.0, 1.0]
            .into_iter()
            .enumerate()
        {
            f64_at(&mut bytes, (first as usize - 1) * 8 + i * 8, value, big);
        }
    }
    bytes
}

#[test]
fn conversion_matches_independently_encoded_orders() {
    for pck in [false, true] {
        for multiple in [false, true] {
            let little = fixture(false, pck, multiple);
            let big = fixture(true, pck, multiple);
            assert_eq!(convert_daf_endianness(&little, Endian::Big).unwrap(), big);
            assert_eq!(
                convert_daf_endianness(&big, Endian::Little).unwrap(),
                little
            );
            assert_eq!(convert_daf_endianness(&big, Endian::Big).unwrap(), big);
            assert_eq!(
                convert_daf_endianness(&little, Endian::Little).unwrap(),
                little
            );
        }
    }
}

#[test]
fn direct_read_and_checksum_scrub_work_for_both_orders() {
    for big in [false, true] {
        for multiple in [false, true] {
            let source = fixture(big, false, multiple);
            let checksum = crc32fast::hash(&source);
            let bytes = bytes::Bytes::from(source.clone());
            let input_ptr = bytes.as_ptr();
            let spk = SPK::check_then_parse(bytes, checksum).unwrap();
            spk.scrub().unwrap();
            let native_big = cfg!(target_endian = "big");
            assert_eq!(
                spk.bytes.as_ref(),
                fixture(native_big, false, multiple).as_slice()
            );
            if big == native_big {
                assert_eq!(
                    spk.bytes.as_ptr(),
                    input_ptr,
                    "native input must stay zero-copy"
                );
                assert_eq!(spk.crc32(), checksum);
            }
            assert!(SPK::check_then_parse(source.into(), checksum.wrapping_add(1)).is_err());
            let summary = spk.data_summaries(None).unwrap()[0];
            let data = spk.nth_data::<Type2ChebyshevSet>(None, 0).unwrap();
            let (position, velocity) = data.evaluate(5.0, &summary).unwrap();
            assert_eq!(position.as_slice(), &[1.0, 2.0, 3.0]);
            assert_eq!(velocity.as_slice(), &[0.0, 0.0, 0.0]);
            assert_eq!(spk.index.len(), if multiple { 2 } else { 1 });
            let pck = BPC::parse(fixture(big, true, multiple).into()).unwrap();
            let summary = pck.data_summaries(None).unwrap()[0];
            let (angles, _) = pck
                .nth_data::<Type2ChebyshevSet>(None, 0)
                .unwrap()
                .evaluate(5.0, &summary)
                .unwrap();
            assert_eq!(angles.as_slice(), &[1.0, 2.0, 3.0]);
            assert_eq!(pck.index.len(), if multiple { 2 } else { 1 });
        }
    }
}

#[test]
fn floating_point_bits_are_preserved_without_numeric_conversion() {
    let mut source = fixture(false, false, false);
    let bits = [
        0x8000_0000_0000_0000u64,
        1,
        0x7ff8_1234_5678_9abc,
        0x7ff0_0000_0000_0000,
        0xfff0_0000_0000_0000,
    ];
    for (i, value) in bits.into_iter().enumerate() {
        source[3072 + i * 8..3080 + i * 8].copy_from_slice(&value.to_le_bytes());
    }
    let big = convert_daf_endianness(&source, Endian::Big).unwrap();
    for (i, value) in bits.into_iter().enumerate() {
        assert_eq!(&big[3072 + i * 8..3080 + i * 8], &value.to_be_bytes());
    }
    assert_eq!(
        convert_daf_endianness(&big, Endian::Little).unwrap(),
        source
    );
}

#[test]
fn malformed_containers_are_rejected_before_conversion() {
    let source = fixture(false, false, true);
    for len in [0, 95, 1023, 2048, 3072] {
        assert!(convert_daf_endianness(&source[..len], Endian::Big).is_err());
    }
    for (offset, bad) in [
        (8, 3u32),
        (12, 0),
        (76, 0),
        (80, 0),
        (84, 0),
        (1080, 0),
        (1084, u32::MAX),
    ] {
        let mut invalid = source.clone();
        invalid[offset..offset + 4].copy_from_slice(&bad.to_le_bytes());
        assert!(
            convert_daf_endianness(&invalid, Endian::Big).is_err(),
            "offset {offset}"
        );
    }
    for (offset, bad) in [
        (1024, 2.0),
        (1024, f64::NAN),
        (1040, 26.0),
        (1040, -1.0),
        (1040, 0.5),
        (4104, 0.0),
    ] {
        let mut invalid = source.clone();
        invalid[offset..offset + 8].copy_from_slice(&bad.to_le_bytes());
        assert!(
            convert_daf_endianness(&invalid, Endian::Big).is_err(),
            "offset {offset}"
        );
    }
    let mut overlap = source.clone();
    overlap[1080..1084].copy_from_slice(&129u32.to_le_bytes());
    overlap[1084..1088].copy_from_slice(&137u32.to_le_bytes());
    assert!(convert_daf_endianness(&overlap, Endian::Big).is_err());
}

#[test]
fn upstream_hermite_files_replay_in_both_orders() {
    let data = std::env::var_os("ANISE_DAF_TEST_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data"));
    for name in ["gmat-hermite.bsp", "gmat-hermite-big-endian.bsp"] {
        let original = std::fs::read(data.join(name)).unwrap();
        assert!(original.len() > 1024, "fetch Git LFS test fixtures first");
        let native = SPK::parse(original.clone().into()).unwrap();
        for order in [Endian::Little, Endian::Big] {
            let converted = convert_daf_endianness(&original, order).unwrap();
            let loaded = SPK::parse(converted.clone().into()).unwrap();
            for (a, b) in native
                .data_summaries(None)
                .unwrap()
                .iter()
                .zip(loaded.data_summaries(None).unwrap())
            {
                assert_eq!(a, b);
                if a.is_empty() {
                    continue;
                }
                let time = (a.start_epoch_et_s() + a.end_epoch_et_s()) / 2.0;
                let da = native
                    .data_from_name::<HermiteSetType13>("SPK_SEGMENT")
                    .unwrap();
                let db = loaded
                    .data_from_name::<HermiteSetType13>("SPK_SEGMENT")
                    .unwrap();
                assert_eq!(da.evaluate(time, a).unwrap(), db.evaluate(time, b).unwrap());
            }
            let source_order = if &original[88..96] == b"LTL-IEEE" {
                Endian::Little
            } else {
                Endian::Big
            };
            assert_eq!(
                convert_daf_endianness(&converted, source_order).unwrap(),
                original
            );
        }
    }
}
