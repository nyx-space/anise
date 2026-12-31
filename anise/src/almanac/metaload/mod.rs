/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

mod metaalmanac;
mod metafile;

pub use metaalmanac::MetaAlmanac;
pub use metafile::MetaFile;

use super::Almanac;

use crate::{
    errors::{AlmanacResult, MetaSnafu},
    prelude::InputOutputError,
};
use snafu::prelude::*;

#[cfg(feature = "python")]
use pyo3::prelude::*;

#[cfg(feature = "python")]
mod python;

#[derive(Debug, PartialEq, Snafu)]
#[snafu(visibility(pub(crate)))]
#[non_exhaustive]
pub enum MetaAlmanacError {
    #[snafu(display("could not create the cache folder for ANISE, please use a relative path"))]
    AppDirError,
    #[snafu(display("could not find a file path in {path}"))]
    MissingFilePath { path: String },
    #[snafu(display("IO error {source} when {what} with {path}"))]
    MetaIO {
        path: String,
        what: &'static str,
        source: InputOutputError,
    },
    #[snafu(display("fetching {uri} returned {error}"))]
    FetchError { error: String, uri: String },
    #[snafu(display("connection {uri} returned {error}"))]
    CnxError { uri: String, error: String },
    #[snafu(display("error parsing `{path}` as Dhall config: {err}"))]
    ParseDhall { path: String, err: String },
    #[snafu(display("error exporting as Dhall config (please file a bug): {err}"))]
    ExportDhall { err: String },
    #[snafu(display(
        "download to {desired} blocked while lock file `{desired}.lock` exists, please delete lock file"
    ))]
    PersistentLock { desired: String },
}

impl Almanac {
    /// Load from the provided MetaFile, downloading it if necessary.
    /// Set autodelete to true to automatically delete lock files. Lock files are important in multi-threaded loads.
    pub fn load_from_metafile(
        self,
        mut metafile: MetaFile,
        autodelete: bool,
    ) -> AlmanacResult<Self> {
        metafile.process(autodelete).context(MetaSnafu {
            fno: 0_usize,
            file: Box::new(metafile.clone()),
        })?;
        self.load(&metafile.uri)
    }

    /// Saves the current configuration to a MetaAlmanac for future reloading from the local file system.
    ///
    /// WARNING: If data was loaded from its raw bytes, or if a custom alias was used, then the MetaFile produced will not be usable.
    /// The alias used for each data type is expected to be a path. Further, all paths are ASSUMED to be loaded from the same directory.
    /// The Almanac does not resolve directories for you.
    pub fn to_metaalmanac(&self) -> MetaAlmanac {
        MetaAlmanac {
            files: self
                .list_kernels(None, None, None, None, None, None)
                .iter()
                .cloned()
                .map(|path| MetaFile {
                    uri: path,
                    crc32: None,
                })
                .collect::<Vec<MetaFile>>(),
        }
    }
}

#[cfg(feature = "python")]
#[pymethods]
impl Almanac {
    /// Load from the provided MetaFile, downloading it if necessary.
    /// Set autodelete to true to automatically delete lock files. Lock files are important in multi-threaded loads.
    ///
    ///
    /// :type metafile: MetaFile
    /// :type autodelete: bool
    /// :rtype: Almanac
    #[pyo3(name = "load_from_metafile")]
    fn py_load_from_metafile(
        &mut self,
        py: Python,
        metafile: MetaFile,
        autodelete: bool,
    ) -> AlmanacResult<Self> {
        py.detach(|| self.clone().load_from_metafile(metafile, autodelete))
    }

    /// Saves the current configuration to a MetaAlmanac for future reloading from the local file system.
    ///
    /// WARNING: If data was loaded from its raw bytes, or if a custom alias was used, then the MetaFile produced will not be usable.
    /// The alias used for each data type is expected to be a path. Further, all paths are ASSUMED to be loaded from the same directory.
    /// The Almanac does not resolve directories for you.
    /// :rtype: MetaAlmanac
    #[pyo3(name = "to_metaalmanac")]
    fn py_to_metaalmanac(&self) -> MetaAlmanac {
        self.to_metaalmanac()
    }
}

#[cfg(test)]
mod meta_test {
    use super::MetaAlmanac;
    use crate::almanac::metaload::MetaFile;
    use hifitime::Epoch;
    use std::path::Path;
    use std::{env, str::FromStr};

    #[test]
    fn test_meta_almanac() {
        let _ = pretty_env_logger::try_init();
        let default = MetaAlmanac::default();
        let mut meta = default.clone();
        println!("{meta:?}");

        let almanac = meta.process(true).unwrap();
        // Verify every pinned CRC32 matches the actual downloaded/cached file CRC32 so
        // MetaFile::process does not discard and re-download cached kernels on every run.
        for (orig, processed) in default.files.iter().zip(meta.files.iter()) {
            if let Some(expected_crc32) = orig.crc32 {
                assert_eq!(
                    processed.crc32,
                    Some(expected_crc32),
                    "pinned CRC32 mismatch for {} (got {:x?}, expected 0x{expected_crc32:08x})",
                    orig.uri,
                    processed.crc32
                );
            }
        }
        // Shows everything in this Almanac
        almanac.describe(None, None, None, None, None, None, None, None);
        let rtn_meta = almanac.to_metaalmanac();
        println!("{}", rtn_meta.to_dhall().unwrap());
        // Check that none of the URIs are epochs
        for file in rtn_meta.files {
            assert!(Epoch::from_str(&file.uri).is_err());
        }

        // Process again to confirm that the CRC check works
        assert!(meta.process(true).is_ok());
        // Test that loading from an invalid URI reports an error
        assert!(
            almanac
                .load_from_metafile(
                    MetaFile {
                        uri: "http://example.com/non/existing.pca".to_string(),
                        crc32: None
                    },
                    true
                )
                .is_err()
        );
    }

    #[test]
    fn default_downloads_use_authenticated_transport() {
        // The default kernels are fetched and then trusted (the Moon frame kernel and planetary
        // constants are loaded as data, and the GUI binary the Python bindings fetch is executed),
        // while the CRC32 pins are only warned on, not enforced. So every default URI must use a
        // transport that authenticates the source: https, never plain http.
        for file in MetaAlmanac::default().files {
            assert!(
                file.uri.starts_with("https://"),
                "default kernel uri is not fetched over https: {}",
                file.uri
            );
            assert!(
                !file.uri.contains("http://public-data.nyxspace.com"),
                "default kernel uri uses the plaintext nyxspace host: {}",
                file.uri
            );
        }
    }

    #[test]
    fn test_from_dhall() {
        let default = MetaAlmanac::default();

        println!("{}", default.dumps().unwrap());

        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/latest.dhall");
        let dhall = MetaAlmanac::new(path.to_str().unwrap()).unwrap();

        assert_eq!(dhall, default);

        // Try FromStr

        let from_str = MetaAlmanac::from_str(
            r#"
{ files =
  [ { crc32 = Some 0x7286750a
    , uri = "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/de440s.bsp"
    }
  , { crc32 = Some 0x706c81b1
    , uri = "https://public-data.nyxspace.com/kernels/anise/1.0.0/pck11_earth_iers_tt.pca"
    }
  , { crc32 = Some 0x7ca1c151
    , uri = "https://public-data.nyxspace.com/kernels/anise/1.0.0/moon_fk_de440_250416.epa"
    }
  , { crc32 = Some 0xcde5ca7d
    , uri = "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/moon_pa_de440_200625.bpc"
    }
  , { crc32 = None Natural
    , uri =
        "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/earth_latest_high_prec.bpc"
    }
  ]
}             "#,
        )
        .unwrap();

        assert_eq!(from_str, default);
    }

    #[test]
    fn test_default_crc32_matches_local_files() {
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
        for file in MetaAlmanac::default().files {
            if let Some(expected_crc32) = file.crc32 {
                let filename = file
                    .uri
                    .rsplit('/')
                    .next()
                    .expect("default URI must contain a filename");
                let local_path = data_dir.join(filename);
                let bytes = std::fs::read(&local_path)
                    .unwrap_or_else(|e| panic!("failed to read {}: {e}", local_path.display()));
                let computed = crc32fast::hash(&bytes);
                assert_eq!(
                    computed,
                    expected_crc32,
                    "filesystem CRC32 of {} is 0x{computed:08x}, but MetaAlmanac::default() pins 0x{expected_crc32:08x}",
                    local_path.display()
                );
            }
        }
    }

    #[test]
    fn from_dhall_rejects_imports() {
        // Environment variable imports are the supported way of configuring ANISE, so they
        // are still resolved when parsing a string.
        let meta = MetaAlmanac::from_dhall(
            "{ files = [ { crc32 = None Natural, uri = env:CARGO_MANIFEST_DIR as Text } ] }",
        )
        .unwrap();
        assert_eq!(meta.files[0].uri, env!("CARGO_MANIFEST_DIR"));

        // A Dhall string is data rather than a configuration file on disk, so it must not be
        // able to pull the host's files into the parsed value, nor reach out to the network:
        // the uri it yields is what `process` later requests.
        for repr in [
            "{ files = [ { crc32 = None Natural, uri = ./Cargo.toml as Text } ] }",
            "{ files = [ { crc32 = None Natural, uri = /etc/hosts as Text } ] }",
            "{ files = [ { crc32 = None Natural, uri = https://example.com/meta as Text } ] }",
        ] {
            assert!(MetaAlmanac::from_dhall(repr).is_err(), "{repr}");
        }
    }
}
