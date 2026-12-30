/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */
use self::error::{DataDecodingSnafu, DataSetLutSnafu};
use super::{
    ANISE_VERSION,
    lookuptable::{LookUpTable, LutError},
    metadata::Metadata,
    semver::Semver,
};
use crate::{
    NaifId,
    errors::{DecodingError, IntegrityError},
    structure::dataset::error::DataSetIntegritySnafu,
};
use bytes::Bytes;
use core::fmt;
use der::{Decode, Encode, Reader, Writer, asn1::OctetString};
use log::error;
use snafu::prelude::*;
use std::fs::File;
use std::io::{Error as IOError, ErrorKind as IOErrorKind, Write};
use std::path::Path;
use std::path::PathBuf;

mod datatype;
mod error;
#[cfg(feature = "analysis")]
pub mod location_dhall;
mod pretty_print;
#[cfg(feature = "metaload")]
pub mod spacecraft_dhall;

pub use datatype::DataSetType;
pub use error::DataSetError;

/// The kind of data that can be encoded in a dataset
pub trait DataSetT: Clone + Default + Encode + for<'a> Decode<'a, Error = der::Error> {
    const NAME: &'static str;
}

/// A DataSet is the core structure shared by all ANISE binary data.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct DataSet<T: DataSetT> {
    pub metadata: Metadata,
    /// All datasets have LookUpTable (LUT) that stores the mapping between a key and its index in the ephemeris list.
    pub lut: LookUpTable,
    pub data_checksum: u32,
    /// The actual data from the dataset
    pub data: Vec<T>,
}

impl<T: DataSetT> DataSet<T> {
    /// Try to load an Anise file from a bytes struct
    pub fn try_from_bytes(bytes: Bytes) -> Result<Self, DataSetError> {
        match Self::from_der(&bytes) {
            Ok(ctx) => {
                // Check the full integrity on load of the file.
                ctx.check_integrity().context(DataSetIntegritySnafu {
                    action: "loading data set from bytes",
                })?;
                Ok(ctx)
            }
            Err(_) => {
                // If we can't load the file, let's try to load the version only to be helpful
                let semver_bytes = bytes
                    .get(0..5)
                    .ok_or(DecodingError::InaccessibleBytes {
                        start: 0,
                        end: 5,
                        size: bytes.len(),
                    })
                    .context(DataDecodingSnafu {
                        action: "checking data set version",
                    })?;
                match Semver::from_der(semver_bytes) {
                    Ok(file_version) => {
                        if file_version == ANISE_VERSION {
                            Err(DataSetError::DataDecoding {
                                action: "loading from bytes",
                                source: DecodingError::Obscure { kind: T::NAME },
                            })
                        } else {
                            Err(DataSetError::DataDecoding {
                                action: "checking data set version",
                                source: DecodingError::AniseVersion {
                                    got: file_version,
                                    exp: ANISE_VERSION,
                                },
                            })
                        }
                    }
                    Err(err) => {
                        error!("context bytes not in ANISE format");
                        Err(DataSetError::DataDecoding {
                            action: "loading SemVer",
                            source: DecodingError::DecodingDer { err },
                        })
                    }
                }
            }
        }
    }

    /// Forces to load an Anise file from a pointer of bytes.
    /// **Panics** if the bytes cannot be interpreted as an Anise file.
    pub fn from_bytes(bytes: Bytes) -> Self {
        Self::try_from_bytes(bytes).expect("failed to load ANISE data from bytes")
    }

    /// Compute the CRC32 of the underlying bytes
    pub fn crc32(&self) -> u32 {
        let bytes = self
            .build_data_seq()
            .expect("failed to encode data for CRC32 computation")
            .1;
        crc32fast::hash(bytes.as_bytes())
    }

    /// Sets the checksum of this data.
    /// NOTE: For this calculation, the data checksum field is set to u32::MAX;
    pub fn set_crc32(&mut self) {
        self.data_checksum = self.crc32();
    }

    pub fn check_integrity(&self) -> Result<(), IntegrityError> {
        // Ensure that the data is correctly decoded
        let computed = self.crc32();
        if computed == self.data_checksum {
            Ok(())
        } else {
            error!(
                "[integrity] expected hash {} but computed {computed}",
                self.data_checksum
            );
            Err(IntegrityError::ChecksumInvalid {
                expected: Some(self.data_checksum),
                computed,
            })
        }
    }

    /// Scrubs the data by computing the CRC32 of the bytes and making sure that it still matches the previously known hash
    pub fn scrub(&self) -> Result<(), IntegrityError> {
        if self.crc32() == self.data_checksum {
            Ok(())
        } else {
            // Compiler will optimize the double computation away
            Err(IntegrityError::ChecksumInvalid {
                expected: Some(self.data_checksum),
                computed: self.crc32(),
            })
        }
    }

    pub fn push(
        &mut self,
        item: T,
        id: Option<NaifId>,
        name: Option<&str>,
    ) -> Result<(), DataSetError> {
        let index = self.data.len() as u32;

        match id {
            Some(id) => {
                match name {
                    Some(name) => {
                        // Both an ID and a name
                        self.lut.append(id, name, index).context(DataSetLutSnafu {
                            action: "pushing data with ID and name",
                        })?;
                    }
                    None => {
                        // Only an ID and no name
                        self.lut.append_id(id, index).context(DataSetLutSnafu {
                            action: "pushing data with ID only",
                        })?;
                    }
                }
            }
            None => {
                if let Some(name) = name {
                    // Only a name
                    self.lut.append_name(name, index).context(DataSetLutSnafu {
                        action: "pushing data with name only",
                    })?;
                } else {
                    return Err(DataSetError::DataSetLut {
                        action: "pushing data",
                        source: LutError::NoKeyProvided,
                    });
                }
            }
        }

        self.data.push(item);

        Ok(())
    }

    /// Get a copy of the data with that ID, if that ID is in the lookup table
    pub fn get_by_id(&self, id: NaifId) -> Result<T, DataSetError> {
        if let Some(index) = self.lut.by_id.get(&id) {
            // Found the ID
            self.data
                .get(*index as usize)
                .cloned()
                .ok_or(LutError::InvalidIndex { index: *index })
                .context(DataSetLutSnafu {
                    action: "fetching by ID",
                })
        } else {
            Err(DataSetError::DataSetLut {
                action: "fetching by ID",
                source: LutError::UnknownId { id },
            })
        }
    }

    /// Mutates this dataset to change the value of the entry with that ID to the new provided value.
    /// This will return an error if the ID is not in the lookup table.
    /// Note that this function requires a new heap allocation to change the underlying dataset
    pub fn set_by_id(&mut self, id: NaifId, new_value: T) -> Result<(), DataSetError> {
        if let Some(index) = self.lut.by_id.get(&id) {
            *self
                .data
                .get_mut(*index as usize)
                .ok_or(LutError::InvalidIndex { index: *index })
                .context(DataSetLutSnafu {
                    action: "fetching by ID",
                })? = new_value;

            Ok(())
        } else {
            Err(DataSetError::DataSetLut {
                action: "setting by ID",
                source: LutError::UnknownId { id },
            })
        }
    }

    #[deprecated(since = "0.7.0", note = "use clear_by_id instead")]
    pub fn rm_by_id(&mut self, id: NaifId) -> Result<(), DataSetError> {
        self.clear_by_id(id)
    }

    /// Mutates this dataset to clear an entry by its ID.
    ///
    /// This clears the entry in the data vector by replacing it with its default value, and removes the ID from the look-up table.
    /// The corresponding name, if any, is also removed from the look-up table.
    /// This will return an error if the ID is not in the lookup table.
    pub fn clear_by_id(&mut self, id: NaifId) -> Result<(), DataSetError> {
        if let Some(index) = self.lut.by_id.swap_remove(&id) {
            *self
                .data
                .get_mut(index as usize)
                .ok_or(LutError::InvalidIndex { index })
                .context(DataSetLutSnafu {
                    action: "fetching by ID",
                })? = T::default();

            // Search the names for that same entry.
            for (name, name_index) in &self.lut.by_name.clone() {
                if name_index == &index {
                    self.lut.rmname(name).context(DataSetLutSnafu {
                        action: "removing by ID",
                    })?;
                    break;
                }
            }

            Ok(())
        } else {
            Err(DataSetError::DataSetLut {
                action: "removing by ID",
                source: LutError::UnknownId { id },
            })
        }
    }

    /// Get a copy of the data with that name, if that name is in the lookup table
    pub fn get_by_name(&self, name: &str) -> Result<T, DataSetError> {
        if let Some(index) = self.lut.by_name.get(name) {
            self.data
                .get(*index as usize)
                .cloned()
                .ok_or(LutError::InvalidIndex { index: *index })
                .context(DataSetLutSnafu {
                    action: "fetching by name",
                })
        } else {
            Err(DataSetError::DataSetLut {
                action: "fetching by name",
                source: LutError::UnknownName {
                    name: name.to_string(),
                },
            })
        }
    }

    /// Mutates this dataset to change the value of the entry with that name to the new provided value.
    /// This will return an error if the name is not in the lookup table.
    /// Note that this function requires a new heap allocation to change the underlying dataset
    pub fn set_by_name(&mut self, name: &str, new_value: T) -> Result<(), DataSetError> {
        if let Some(index) = self.lut.by_name.get(name) {
            *self
                .data
                .get_mut(*index as usize)
                .ok_or(LutError::InvalidIndex { index: *index })
                .context(DataSetLutSnafu {
                    action: "fetching by ID",
                })? = new_value;

            Ok(())
        } else {
            Err(DataSetError::DataSetLut {
                action: "setting by name",
                source: LutError::UnknownName {
                    name: name.to_string(),
                },
            })
        }
    }

    #[deprecated(since = "0.7.0", note = "use clear_by_name instead")]
    pub fn rm_by_name(&mut self, name: &str) -> Result<(), DataSetError> {
        self.clear_by_name(name)
    }

    /// Mutates this dataset to clear an entry by its name.
    ///
    /// This clears the entry in the data vector by replacing it with its default value, and removes the name from the look-up table.
    /// The corresponding ID, if any, is also removed from the look-up table.
    /// This will return an error if the name is not in the lookup table
    pub fn clear_by_name(&mut self, name: &str) -> Result<(), DataSetError> {
        if let Some(index) = self.lut.by_name.swap_remove(name) {
            *self
                .data
                .get_mut(index as usize)
                .ok_or(LutError::InvalidIndex { index })
                .context(DataSetLutSnafu {
                    action: "fetching by ID",
                })? = T::default();

            // Search the names for that same entry.
            for (id, id_index) in &self.lut.by_id.clone() {
                if id_index == &index {
                    self.lut.rmid(*id).context(DataSetLutSnafu {
                        action: "removing by name",
                    })?;
                    break;
                }
            }

            Ok(())
        } else {
            Err(DataSetError::DataSetLut {
                action: "removing by ID",
                source: LutError::UnknownName { name: name.into() },
            })
        }
    }

    /// Saves this dataset to the provided file
    /// If overwrite is set to false, and the filename already exists, this function will return an error.
    pub fn save_as(&self, filename: &PathBuf, overwrite: bool) -> Result<(), DataSetError> {
        use log::{info, warn};

        if Path::new(&filename).exists() {
            if !overwrite {
                return Err(DataSetError::IO {
                    source: IOError::new(
                        IOErrorKind::AlreadyExists,
                        "file exists and overwrite flag set to false",
                    ),
                    action: "creating data set file",
                });
            } else {
                warn!("[save_as] overwriting {}", filename.display());
            }
        }

        let mut buf = vec![];

        match File::create(filename) {
            Ok(mut file) => {
                if let Err(err) = self.encode_to_vec(&mut buf) {
                    return Err(DataSetError::DataDecoding {
                        action: "encoding data set",
                        source: DecodingError::DecodingDer { err },
                    });
                }
                if let Err(source) = file.write_all(&buf) {
                    Err(DataSetError::IO {
                        source,
                        action: "writing data set to file",
                    })
                } else {
                    info!("[OK] dataset saved to {}", filename.display());
                    Ok(())
                }
            }
            Err(source) => Err(DataSetError::IO {
                source,
                action: "creating data set file",
            }),
        }
    }

    /// Returns the length of the LONGEST of the two look up tables
    pub fn len(&self) -> usize {
        self.lut.len()
    }

    /// Returns whether this dataset is empty
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns this data as a data sequence, cloning all of the entries into this sequence.
    fn build_data_seq(&self) -> der::Result<(Vec<u32>, OctetString)> {
        let mut buf = Vec::new();
        let mut meta = Vec::with_capacity(self.data.len() + 1);
        meta.push(self.data.len() as u32);
        for data in &self.data {
            let mut this_buf = vec![];
            data.encode_to_vec(&mut this_buf)?;
            meta.push(this_buf.len() as u32);
            buf.extend_from_slice(&this_buf);
        }
        let bytes = OctetString::new(buf)?;
        Ok((meta, bytes))
    }
}

impl<T: DataSetT> Encode for DataSet<T> {
    fn encoded_len(&self) -> der::Result<der::Length> {
        let (bytes_meta, bytes) = self.build_data_seq()?;
        self.metadata.encoded_len()?
            + self.lut.encoded_len()?
            + self.data_checksum.encoded_len()?
            + bytes_meta.encoded_len()?
            + bytes.encoded_len()?
    }

    fn encode(&self, encoder: &mut impl Writer) -> der::Result<()> {
        // The DataSet is encoded as a sequence of fields:
        // 1.  metadata: The metadata of the dataset.
        // 2.  lut: The lookup table for the dataset.
        // 3.  data_checksum: The CRC32 checksum of the data.
        // 4.  bytes_meta: A sequence of u32 integers. The first integer is the number of data items.
        //     The subsequent integers are the encoded lengths of each data item.
        // 5.  bytes: The concatenated DER-encoded data items.
        let (bytes_meta, bytes) = self.build_data_seq()?;
        self.metadata.encode(encoder)?;
        self.lut.encode(encoder)?;
        self.data_checksum.encode(encoder)?;
        bytes_meta.encode(encoder)?;
        bytes.encode(encoder)
    }
}

impl<'a, T: DataSetT> Decode<'a> for DataSet<T> {
    type Error = der::Error;

    fn decode<D: Reader<'a>>(decoder: &mut D) -> der::Result<Self> {
        // The fields are decoded in the same order they were encoded.
        let metadata = decoder.decode()?;
        let lut: LookUpTable = decoder.decode()?;
        let crc32_checksum = decoder.decode()?;
        // Decode the metadata of the data items.
        let bytes_meta: Vec<u32> = decoder.decode()?;
        // Decode the concatenated data items.
        let der_octets: OctetString = decoder.decode()?;
        let bytes = der_octets.as_bytes();
        let actual_len = der_octets.len();

        let mut data = vec![];
        let mut idx = 0_usize;
        // The first element of bytes_meta is the number of data items.
        let num_items = *bytes_meta.first().ok_or_else(|| {
            der::Error::new(
                der::ErrorKind::Incomplete {
                    expected_len: der::Length::new(1),
                    actual_len: der::Length::ZERO,
                },
                der::Length::ZERO,
            )
        })? as usize;
        for meta_idx in 0..num_items {
            // The subsequent elements are the lengths of each data item.
            let next_len = *bytes_meta.get(meta_idx + 1).ok_or_else(|| {
                der::Error::new(
                    der::ErrorKind::Incomplete {
                        expected_len: der::Length::try_from(meta_idx + 2)
                            .unwrap_or(der::Length::MAX),
                        actual_len: der::Length::try_from(bytes_meta.len())
                            .unwrap_or(der::Length::MAX),
                    },
                    der::Length::ZERO,
                )
            })? as usize;
            // Decode each data item from its slice of the bytes.
            let next_idx = idx.checked_add(next_len).ok_or_else(|| {
                der::Error::new(
                    der::ErrorKind::Incomplete {
                        expected_len: der::Length::MAX,
                        actual_len,
                    },
                    der::Length::try_from(idx).unwrap_or(der::Length::MAX),
                )
            })?;
            let data_bytes = bytes.get(idx..next_idx).ok_or_else(|| {
                der::Error::new(
                    der::ErrorKind::Incomplete {
                        expected_len: der::Length::try_from(next_idx).unwrap_or(der::Length::MAX),
                        actual_len,
                    },
                    der::Length::try_from(idx).unwrap_or(der::Length::MAX),
                )
            })?;
            let this_data = T::from_der(data_bytes)?;
            data.push(this_data);
            idx = next_idx;
        }

        Ok(Self {
            metadata,
            lut,
            data_checksum: crc32_checksum,
            data,
        })
    }
}

impl<T: DataSetT> fmt::Display for DataSet<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} with {} ID mappings and {} name mappings",
            self.metadata.dataset_type,
            self.lut.by_id.len(),
            self.lut.by_name.len()
        )
    }
}

#[cfg(test)]
mod dataset_ut {
    use std::mem::size_of;

    use crate::math::rotation::Quaternion;
    use crate::structure::{
        SpacecraftDataSet,
        instrument::Instrument,
        location::Location,
        spacecraft::{DragData, Inertia, Mass, SRPData, SpacecraftData},
    };

    use super::{DataSet, DataSetT, Decode, Encode};

    #[test]
    fn gh850_nonplanetary_ids_are_independent() {
        fn check_ids<T: DataSetT>() {
            for ids in [[1, 2, 199, 299], [299, 199, 2, 1]] {
                for with_names in [false, true] {
                    let mut dataset = DataSet::<T>::default();
                    for (index, id) in ids.iter().enumerate() {
                        let name = format!("Entry {id}");
                        dataset
                            .push(T::default(), Some(*id), with_names.then_some(name.as_str()))
                            .unwrap();
                        assert_eq!(dataset.lut.by_id.len(), index + 1, "{}", T::NAME);
                    }
                    for (index, id) in ids.iter().enumerate() {
                        assert_eq!(dataset.lut.by_id[id], index as u32, "{}", T::NAME);
                    }
                }
            }
        }

        check_ids::<Location>();
        check_ids::<SpacecraftData>();
        check_ids::<Quaternion>();
        check_ids::<Instrument>();
    }

    #[test]
    fn zero_repr() {
        // For this test, we want a data set with zero entries allowed in the LUT.
        let repr = DataSet::<SpacecraftData>::default();

        let mut buf = vec![];
        repr.encode_to_vec(&mut buf).unwrap();
        assert_eq!(buf.len(), 81);

        let repr_dec = DataSet::from_der(&buf).unwrap();

        assert_eq!(repr, repr_dec);

        dbg!(repr);
        assert_eq!(core::mem::size_of::<DataSet<SpacecraftData>>(), 232);
    }

    #[test]
    fn malformed_data_item_length_returns_error() {
        let mut repr = DataSet::<SpacecraftData>::default();
        repr.push(SpacecraftData::default(), Some(-20), Some("spacecraft"))
            .unwrap();

        let (_, bytes) = repr.build_data_seq().unwrap();
        let len = bytes.as_bytes().len() as u32;

        // One item, with its length either missing or one byte too large.
        for (meta, expected, actual) in [(vec![1], 2, 1), (vec![1, len + 1], len + 1, len)] {
            let mut buf = vec![];
            repr.metadata.encode_to_vec(&mut buf).unwrap();
            repr.lut.encode_to_vec(&mut buf).unwrap();
            repr.data_checksum.encode_to_vec(&mut buf).unwrap();
            meta.encode_to_vec(&mut buf).unwrap();
            bytes.encode_to_vec(&mut buf).unwrap();

            let err = SpacecraftDataSet::from_der(&buf).unwrap_err();
            assert_eq!(
                err.kind(),
                der::ErrorKind::Incomplete {
                    expected_len: der::Length::new(expected),
                    actual_len: der::Length::new(actual),
                }
            );
        }
    }

    #[test]
    fn spacecraft_constants_lookup() {
        // Build some data first.
        let full_sc = SpacecraftData {
            srp_data: Some(SRPData {
                area_m2: 2.0,
                coeff_reflectivity: 1.8,
            }),
            inertia: Some(Inertia {
                orientation_id: -20,
                i_xx_kgm2: 120.0,
                i_yy_kgm2: 180.0,
                i_zz_kgm2: 220.0,
                i_xy_kgm2: 20.0,
                i_xz_kgm2: -15.0,
                i_yz_kgm2: 30.0,
            }),
            mass: Some(Mass::from_dry_and_prop_masses(150.0, 50.6)),
            drag_data: Some(DragData::default()),
        };
        let srp_sc = SpacecraftData {
            srp_data: Some(SRPData::default()),
            ..Default::default()
        };

        // Pack the data into the vector (encoding will likely always require allocation).
        let mut packed_buf = [0; 1000];

        let mut this_buf = vec![];
        full_sc.encode_to_vec(&mut this_buf).unwrap();
        let end_idx = this_buf.len();
        // Build this entry data.
        let full_sc_entry = 0..end_idx;

        // Copy into the packed buffer
        for (i, byte) in this_buf.iter().enumerate() {
            packed_buf[i] = *byte;
        }
        // Check that we can decode what we have copied so far
        let full_sc_dec = SpacecraftData::from_der(&packed_buf[full_sc_entry]).unwrap();
        assert_eq!(full_sc_dec, full_sc);
        // Encode the other entry
        let mut this_buf = vec![];
        srp_sc.encode_to_vec(&mut this_buf).unwrap();
        // Copy into the packed buffer
        for (i, byte) in this_buf.iter().enumerate() {
            packed_buf[i + end_idx] = *byte;
        }
        let srp_sc_entry = end_idx..end_idx + this_buf.len();
        // Check that we can decode the next entry
        let srp_sc_dec = SpacecraftData::from_der(&packed_buf[srp_sc_entry]).unwrap();
        assert_eq!(srp_sc_dec, srp_sc);
        // Build the dataset
        let mut dataset = DataSet::default();

        // Build the lookup table
        dataset
            .push(srp_sc, Some(-20), Some("SRP spacecraft"))
            .unwrap();
        dataset
            .push(full_sc, Some(-50), Some("Full spacecraft"))
            .unwrap();

        dataset.set_crc32();

        // And encode it.
        let mut buf = vec![];
        dataset.encode_to_vec(&mut buf).unwrap();

        let repr_dec = DataSet::<SpacecraftData>::from_der(&buf).unwrap();

        assert_eq!(dataset, repr_dec);

        assert!(repr_dec.check_integrity().is_ok());

        // Now that the data is valid, let's fetch the data back

        let full_sc_repr = repr_dec.get_by_id(-50).unwrap();
        assert_eq!(full_sc_repr, full_sc);

        let srp_repr = repr_dec.get_by_id(-20).unwrap();
        assert_eq!(srp_repr, srp_sc);

        // And check that we get an error if the data is wrong.
        assert!(repr_dec.get_by_id(0).is_err());

        // Check that we can modify it.
        let orig_dataset = dataset.clone();

        // Grab a copy of the original data
        let mut sc = dataset.get_by_name("SRP spacecraft").unwrap();
        sc.srp_data.as_mut().unwrap().coeff_reflectivity = 1.1;
        dataset.set_by_name("SRP spacecraft", sc).unwrap();
        // Ensure that we've modified only that entry
        assert_eq!(
            dataset.get_by_name("Full spacecraft").unwrap(),
            orig_dataset.get_by_name("Full spacecraft").unwrap(),
            "immutable value was modified"
        );
        // Ensure that we've modified the entry we wanted to modify
        assert_eq!(
            dataset
                .get_by_name("SRP spacecraft")
                .unwrap()
                .srp_data
                .unwrap()
                .coeff_reflectivity,
            1.1,
            "value was not modified"
        );
        assert!(dataset.set_by_name("Unavailable SC", sc).is_err());

        // Test renaming by name
        dataset
            .lut
            .rename("SRP spacecraft", "Renamed SRP spacecraft")
            .unwrap();
        // Calling this a second time will lead to an error
        assert!(
            dataset
                .lut
                .rename("SRP spacecraft", "Renamed SRP spacecraft")
                .is_err()
        );
        // Calling the original will lead to an error
        assert!(dataset.get_by_name("SRP spacecraft").is_err());
        // Check that we can fetch that data as we modified it.
        assert_eq!(
            dataset
                .get_by_name("Renamed SRP spacecraft")
                .unwrap()
                .srp_data
                .unwrap()
                .coeff_reflectivity,
            1.1,
            "value not reachable after rename"
        );
        // Finally remove that ID all together and make sure it is not reachable.
        assert!(dataset.lut.rmname("Renamed SRP spacecraft").is_ok());
        // Second call fails
        assert!(dataset.lut.rmname("Renamed SRP spacecraft").is_err());
        // Fetch fails
        assert!(dataset.get_by_name("Renamed SRP spacecraft").is_err());
    }

    #[test]
    fn spacecraft_constants_lookup_builder() {
        // Build some data first.
        let full_sc = SpacecraftData {
            srp_data: Some(SRPData {
                area_m2: 2.0,
                coeff_reflectivity: 1.8,
            }),
            inertia: Some(Inertia {
                orientation_id: -20,
                i_xx_kgm2: 120.0,
                i_yy_kgm2: 180.0,
                i_zz_kgm2: 220.0,
                i_xy_kgm2: 20.0,
                i_xz_kgm2: -15.0,
                i_yz_kgm2: 30.0,
            }),
            mass: Some(Mass::from_dry_and_prop_masses(150.0, 50.6)),
            drag_data: Some(DragData::default()),
        };
        let srp_sc = SpacecraftData {
            srp_data: Some(SRPData::default()),
            ..Default::default()
        };

        dbg!(size_of::<SpacecraftDataSet>());

        let mut dataset = DataSet::<SpacecraftData>::default();
        dataset
            .push(srp_sc, Some(-20), Some("SRP spacecraft"))
            .unwrap();

        dataset
            .push(full_sc, Some(-50), Some("Full spacecraft"))
            .unwrap();

        // Pushing without name as ID -51
        dataset.push(full_sc, Some(-51), None).unwrap();

        // Pushing without ID
        dataset
            .push(srp_sc, None, Some("ID less SRP spacecraft"))
            .unwrap();

        // Make sure to set the CRC32.
        dataset.set_crc32();
        // And encode it.

        let mut ebuf = vec![];
        dataset.encode_to_vec(&mut ebuf).unwrap();

        // assert_eq!(ebuf.len(), 506);

        let repr_dec = SpacecraftDataSet::from_bytes(ebuf.into());

        assert_eq!(dataset, repr_dec);

        assert!(repr_dec.check_integrity().is_ok());

        // Now that the data is valid, let's fetch the data back

        let full_sc_repr = repr_dec.get_by_id(-50).unwrap();
        assert_eq!(full_sc_repr, full_sc);

        let srp_repr = repr_dec.get_by_id(-20).unwrap();
        assert_eq!(srp_repr, srp_sc);

        // And check that we get an error if the data is wrong.
        assert!(repr_dec.get_by_id(0).is_err());

        // Check that we can set by ID
        let mut repr = dataset.get_by_id(-50).unwrap();
        repr.mass.as_mut().unwrap().dry_mass_kg = 100.5;
        dataset.set_by_id(-50, repr).unwrap();
        assert_eq!(
            dataset.get_by_id(-50).unwrap().mass.unwrap().dry_mass_kg,
            100.5,
            "value was not modified"
        );
        assert!(dataset.set_by_id(111, repr).is_err());
        // Test renaming by ID
        dataset.lut.reid(-50, -52).unwrap();
        // Calling this a second time will lead to an error
        assert!(dataset.lut.reid(-50, -52).is_err());
        // Calling the original will lead to an error
        assert!(dataset.get_by_id(-50).is_err());
        // Check that we can fetch that data as we modified it.
        assert_eq!(
            dataset.get_by_id(-52).unwrap().mass.unwrap().dry_mass_kg,
            100.5,
            "value not reachable after reid"
        );
        // Finally remove that ID all together and make sure it is not reachable.
        assert!(dataset.lut.rmid(-52).is_ok());
        // Second call fails
        assert!(dataset.lut.rmid(-52).is_err());
        // Fetch fails
        assert!(dataset.get_by_id(-52).is_err());

        // Remove by ID
        assert!(dataset.clear_by_id(-20).is_ok(), "could not remove by id");
        // Check that the associated name is no reachable
        assert!(
            dataset.get_by_name("SRP spacecraft").is_err(),
            "still reachable by name"
        );

        // Remove by name
        assert!(
            dataset.clear_by_name("Full spacecraft").is_ok(),
            "could not remove by name"
        );
        // Check that the associated name is no reachable
        assert!(dataset.get_by_id(-52).is_err(), "still reachable by id");
    }
}
