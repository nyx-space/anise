/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */
use crate::errors::DecodingError;
use bytes::Bytes;
use core::fmt;
use core::str::FromStr;
use der::{Decode, Encode, Reader, Writer, asn1::Utf8StringRef};
use hifitime::Epoch;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::{ANISE_VERSION, dataset::DataSetType, semver::Semver};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
    /// The ANISE version number. Can be used for partial decoding to determine whether a file is compatible with a library.
    pub anise_version: Semver,
    /// The type of dataset encoded in the rest of the structure
    pub dataset_type: DataSetType,
    /// Date time of the creation of this file.
    pub creation_date: Epoch,
    /// Originator of the file, either an organization, a person, a tool, or a combination thereof
    pub provenance: String,
}

impl Metadata {
    /// Only decode the anise version and dataset type
    pub fn decode_header(bytes: &[u8]) -> Result<Self, DecodingError> {
        let anise_version =
            Semver::from_der(bytes.get(..5).ok_or(DecodingError::InaccessibleBytes {
                start: 0,
                end: 5,
                size: bytes.len(),
            })?)
            .map_err(|err| DecodingError::DecodingDer { err })?;
        let dataset_type = DataSetType::from_der(bytes.get(5..8).ok_or({
            DecodingError::InaccessibleBytes {
                start: 5,
                end: 8,
                size: bytes.len(),
            }
        })?)
        .map_err(|err| DecodingError::DecodingDer { err })?;
        let me = Self {
            anise_version,
            dataset_type,
            ..Default::default()
        };
        Ok(me)
    }

    pub fn from_bytes(buf: Bytes) -> Self {
        Self::from_der(&buf).expect("failed to decode Metadata from bytes")
    }
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            anise_version: ANISE_VERSION,
            dataset_type: DataSetType::NotApplicable,
            creation_date: Epoch::now().expect("system clock should be available"),
            provenance: "Nyx Space ANISE".to_string(),
        }
    }
}

impl Encode for Metadata {
    fn encoded_len(&self) -> der::Result<der::Length> {
        self.anise_version.encoded_len()?
            + self.dataset_type.encoded_len()?
            + Utf8StringRef::new(&format!("{}", self.creation_date))?.encoded_len()?
            + Utf8StringRef::new(&self.provenance)?.encoded_len()?
    }

    fn encode(&self, encoder: &mut impl Writer) -> der::Result<()> {
        self.anise_version.encode(encoder)?;
        self.dataset_type.encode(encoder)?;
        Utf8StringRef::new(&format!("{}", self.creation_date))?.encode(encoder)?;
        Utf8StringRef::new(&self.provenance)?.encode(encoder)
    }
}

impl<'a> Decode<'a> for Metadata {
    type Error = der::Error;

    fn decode<R: Reader<'a>>(decoder: &mut R) -> der::Result<Self> {
        let anise_version = decoder.decode()?;
        let dataset_type = decoder.decode()?;
        let raw_epoch = decoder.decode::<Utf8StringRef<'a>>()?.to_string();
        let creation_date = catch_unwind(AssertUnwindSafe(|| Epoch::from_str(&raw_epoch)))
            .map_err(|_| {
                der::Error::new(
                    der::ErrorKind::Value {
                        tag: der::Tag::Utf8String,
                    },
                    der::Length::ONE,
                )
            })?
            .map_err(|_| {
                der::Error::new(
                    der::ErrorKind::Value {
                        tag: der::Tag::Utf8String,
                    },
                    der::Length::ONE,
                )
            })?;
        let originator = decoder.decode::<Utf8StringRef<'a>>()?.to_string();
        Ok(Self {
            anise_version,
            dataset_type,
            creation_date,
            provenance: originator,
        })
    }
}

impl fmt::Display for Metadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ANISE version {}", self.anise_version)?;
        writeln!(
            f,
            "Provenance: {}",
            if self.provenance.is_empty() {
                "(not set)"
            } else {
                &self.provenance
            }
        )?;
        writeln!(f, "Creation date: {}", self.creation_date)
    }
}

#[cfg(test)]
mod metadata_ut {

    use super::{DataSetType, Metadata, Semver};
    use der::{Decode, Encode, asn1::Utf8StringRef};

    #[test]
    fn meta_encdec_min_repr() {
        // A minimal representation of a planetary constant.
        let repr = Metadata::default();

        let mut buf = vec![];
        repr.encode_to_vec(&mut buf).unwrap();

        let repr_dec = Metadata::from_der(&buf).unwrap();

        assert_eq!(repr, repr_dec);

        assert_eq!(
            format!("{repr}"),
            format!(
                r#"ANISE version ANISE version 0.10.0
Provenance: Nyx Space ANISE
Creation date: {}
"#,
                repr_dec.creation_date
            )
        );
    }

    #[test]
    fn meta_invalid() {
        let repr = Metadata::default();

        let mut buf = vec![];
        repr.encode_to_vec(&mut buf).unwrap();

        // Check that we can decode the header only
        assert!(Metadata::decode_header(&buf).is_ok());
        // Check that reducing the number of bytes prevents decoding the header
        assert!(
            Metadata::decode_header(&buf[..7]).is_err(),
            "should not have enough for dataset"
        );
        assert!(
            Metadata::decode_header(&buf[..4]).is_err(),
            "should not have enough for version"
        );
    }

    #[test]
    fn meta_invalid_epoch_does_not_panic() {
        let mut buf = Vec::new();
        Semver::default().encode_to_vec(&mut buf).unwrap();
        DataSetType::NotApplicable.encode_to_vec(&mut buf).unwrap();
        Utf8StringRef::new("not-a-valid-epoch")
            .unwrap()
            .encode_to_vec(&mut buf)
            .unwrap();
        Utf8StringRef::new("Nyx Space ANISE")
            .unwrap()
            .encode_to_vec(&mut buf)
            .unwrap();

        assert!(
            Metadata::from_der(&buf).is_err(),
            "malformed metadata epoch should decode as an error"
        );
    }

    #[test]
    fn meta_with_orig() {
        let repr = Metadata {
            provenance: "Nyx Space Origin".to_string(),
            ..Default::default()
        };

        let mut buf = vec![];
        repr.encode_to_vec(&mut buf).unwrap();

        let repr_dec = Metadata::from_der(&buf).unwrap();

        assert_eq!(repr, repr_dec);
    }
}
