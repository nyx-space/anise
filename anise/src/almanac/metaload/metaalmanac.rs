/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use serde_derive::{Deserialize, Serialize};
use serde_dhall::StaticType;
use snafu::prelude::*;
use std::str::FromStr;
use url::Url;

#[cfg(feature = "python")]
use pyo3::prelude::*;

use crate::errors::{AlmanacResult, MetaSnafu};

use super::{Almanac, MetaAlmanacError, MetaFile};

/// A structure to set up an Almanac, with automatic downloading, local storage, checksum checking, and more.
///
/// # Behavior
/// If the URI is a local path, relative or absolute, nothing will be fetched from a remote. Relative paths are relative to the execution folder (i.e. the current working directory).
/// If the URI is a remote path, the MetaAlmanac will first check if the file exists locally. If it exists, it will check that the CRC32 checksum of this file matches that of the specs.
/// If it does not match, the file will be downloaded again. If no CRC32 is provided but the file exists, then the MetaAlmanac will fetch the remote file and overwrite the existing file.
/// The downloaded path will be stored in the "AppData" folder.
///
/// :type maybe_path: str, optional
/// :rtype: MetaAlmanac
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, StaticType)]
#[cfg_attr(feature = "python", pyclass(from_py_object))]
#[cfg_attr(feature = "python", pyo3(module = "anise"))]
pub struct MetaAlmanac {
    pub files: Vec<MetaFile>,
}

impl MetaAlmanac {
    /// Loads the provided path as a Dhall configuration file and processes each file.
    pub fn new(path: &str) -> Result<Self, MetaAlmanacError> {
        match serde_dhall::from_file(path).parse::<Self>() {
            Err(e) => Err(MetaAlmanacError::ParseDhall {
                path: path.to_string(),
                err: format!("{e}"),
            }),
            Ok(me) => Ok(me),
        }
    }

    /// Fetch all of the URIs and return a loaded Almanac
    /// When downloading the data, ANISE will create a temporarily lock file to prevent race conditions
    /// where multiple processes download the data at the same time. Set `autodelete` to true to delete
    /// this lock file if a dead lock is detected after 10 seconds. Set this flag to false if you have
    /// more than ten processes which may attempt to download files in parallel.
    pub fn process(&mut self, autodelete: bool) -> AlmanacResult<Almanac> {
        for (fno, file) in self.files.iter_mut().enumerate() {
            file.process(autodelete).context(MetaSnafu {
                fno,
                file: Box::new(file.clone()),
            })?;
        }
        // At this stage, all of the files are local files, so we can load them as is.
        let mut ctx = Almanac::default();
        for uri in &self.files {
            ctx = ctx.load(&uri.uri)?;
        }
        Ok(ctx)
    }

    /// Returns an Almanac loaded from the latest NAIF and Nyx Space data via the `default` MetaAlmanac.
    /// The MetaAlmanac will download the `de440s.bsp` file, the recommended PCK11 Earth IERS TT planetary constants (`pck11_earth_iers_tt.pca`), the Moon Frame Kernel (`moon_fk_de440_250416.epa`, built from `moon_de440_250416.tf`), the full Moon Principal Axis BPC (`moon_pa_de440_200625.bpc`), and the latest high precision Earth kernel from JPL.
    ///
    /// # File list
    /// - <https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/de440s.bsp>
    /// - <https://public-data.nyxspace.com/kernels/anise/1.0.0/pck11_earth_iers_tt.pca>
    /// - <https://public-data.nyxspace.com/kernels/anise/1.0.0/moon_fk_de440_250416.epa>
    /// - <https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/moon_pa_de440_200625.bpc>
    /// - <https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/earth_latest_high_prec.bpc>
    ///
    /// # Reproducibility
    ///
    /// Note that the `earth_latest_high_prec.bpc` file is updated daily (or so). As such,
    /// if queried at some future time, the Earth rotation parameters may have changed between two queries.
    pub fn latest() -> AlmanacResult<Almanac> {
        Self::default().process(true)
    }

    /// Loads this Meta Almanac from its Dhall string representation
    ///
    /// Only environment variable imports (`env:MY_VAR as Text`) are resolved: the string is data
    /// rather than a configuration file, so it must not be able to read files of the host nor
    /// reach the network.
    pub fn from_dhall(repr: &str) -> Result<Self, MetaAlmanacError> {
        crate::structure::dhall::check_imports(repr).map_err(|err| {
            MetaAlmanacError::ParseDhall {
                err,
                path: "from string representation".to_string(),
            }
        })?;
        serde_dhall::from_str(repr)
            .static_type_annotation()
            .parse::<Self>()
            .map_err(|e| MetaAlmanacError::ParseDhall {
                err: format!("{e}"),
                path: "from string representation".to_string(),
            })
    }

    /// Serializes the configurated Meta Almanac into a Dhall string
    pub fn to_dhall(&self) -> Result<String, MetaAlmanacError> {
        serde_dhall::serialize(&self)
            .static_type_annotation()
            .to_string()
            .map_err(|e| MetaAlmanacError::ExportDhall {
                err: format!("{e}"),
            })
    }
}

impl FromStr for MetaAlmanac {
    type Err = MetaAlmanacError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_dhall(s)
    }
}

#[cfg_attr(feature = "python", pymethods)]
impl MetaAlmanac {
    /// Dumps the configured Meta Almanac into a Dhall string. Equivalent to to_dhall().
    ///
    /// :rtype: str
    pub fn dumps(&self) -> Result<String, MetaAlmanacError> {
        self.to_dhall()
    }
}

/// By default, the MetaAlmanac will download the `de440s.bsp` file, the recommended PCK11 Earth IERS TT planetary constants (`pck11_earth_iers_tt.pca`), the Moon Frame Kernel (`moon_fk_de440_250416.epa`, built from `moon_de440_250416.tf`), the full Moon Principal Axis BPC (`moon_pa_de440_200625.bpc`), and the latest high precision Earth kernel from JPL.
///
/// # File list
/// - <https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/de440s.bsp>
/// - <https://public-data.nyxspace.com/kernels/anise/1.0.0/pck11_earth_iers_tt.pca>
/// - <https://public-data.nyxspace.com/kernels/anise/1.0.0/moon_fk_de440_250416.epa>
/// - <https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/moon_pa_de440_200625.bpc>
/// - <https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/earth_latest_high_prec.bpc>
///
/// # Reproducibility
///
/// Note that the `earth_latest_high_prec.bpc` file is updated daily (or so). As such,
/// if queried at some future time, the Earth rotation parameters may have changed between two queries.
impl Default for MetaAlmanac {
    fn default() -> Self {
        let nyx_cloud_stor =
            Url::parse("https://public-data.nyxspace.com/kernels/").expect("static URL is valid");
        let jpl_cloud_stor = Url::parse("https://naif.jpl.nasa.gov/pub/naif/generic_kernels/")
            .expect("static URL is valid");

        Self {
            files: vec![
                MetaFile {
                    uri: jpl_cloud_stor
                        .join("spk/planets/de440s.bsp")
                        .expect("static URL join is valid")
                        .to_string(),
                    crc32: Some(0x7286750a),
                },
                MetaFile {
                    uri: nyx_cloud_stor
                        .join("anise/1.0.0/pck11_earth_iers_tt.pca")
                        .expect("static URL join is valid")
                        .to_string(),
                    crc32: Some(0x706c81b1),
                },
                MetaFile {
                    uri: nyx_cloud_stor
                        .join("anise/1.0.0/moon_fk_de440_250416.epa")
                        .expect("static URL join is valid")
                        .to_string(),
                    crc32: Some(0x7ca1c151),
                },
                MetaFile {
                    uri: jpl_cloud_stor
                        .join("pck/moon_pa_de440_200625.bpc")
                        .expect("static URL join is valid")
                        .to_string(),
                    crc32: Some(0xcde5ca7d),
                },
                MetaFile {
                    uri: jpl_cloud_stor
                        .join("pck/earth_latest_high_prec.bpc")
                        .expect("static URL join is valid")
                        .to_string(),
                    crc32: None,
                },
            ],
        }
    }
}
