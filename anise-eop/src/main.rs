/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

extern crate pretty_env_logger;

use std::env::{set_var, var};
use std::fs;
use std::path::{Path, PathBuf};

use anise_eop::{EopError, EopFormat, EopSeries, ItrfModel, build_earth_bpc};
use clap::{Parser, Subcommand};
use hifitime::Epoch;
use log::info;
use sha2::{Digest, Sha256};
use snafu::prelude::*;

const LOG_VAR: &str = "ANISE_LOG";

#[derive(Debug, Parser)]
#[clap(
    name = "anise-eop",
    author = "Rabotin, Nyx Space <https://nyxspace.com>",
    about = "Build high-precision ITRF2000 and ITRF2020 Earth BPC kernels from IERS finals2000A and IGN/IERS EOP C04 files"
)]
struct Cli {
    #[clap(subcommand)]
    action: Action,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Build a high-precision Earth BPC kernel from an IERS finals2000A or IGN/IERS EOP C04 file.
    Build {
        /// Path to the primary EOP input file (IERS finals2000A.all or IGN/IERS eopc04.1962-now).
        #[arg(short, long)]
        input: PathBuf,

        /// Terrestrial reference frame model / SOFA theory to build (`itrf00`/`itrf2000` or `itrf20`/`itrf2020`).
        #[arg(short, long, value_enum)]
        model: ItrfModel,

        /// Input file format (defaults to auto-detection of IERS finals2000A vs IGN/IERS eopc04).
        #[arg(short, long, value_enum, default_value_t = EopFormat::Auto)]
        format: EopFormat,

        /// Optional secondary EOP file (e.g. finals2000A.all) used only to append rapid/predicted
        /// points strictly after the primary file's last datum, without changing the last definitive date.
        #[arg(long)]
        extend_with: Option<PathBuf>,

        /// Explicit output BPC file path (mutually exclusive with --output-dir).
        #[arg(short, long, conflicts_with = "output_dir")]
        output: Option<PathBuf>,

        /// Output directory; automatically names the kernel `earth_itrf{2000|2020}_YYYYMMDD.bpc`
        /// using the last definitive (non-predictive) UTC date in the primary source.
        #[arg(long, conflicts_with = "output")]
        output_dir: Option<PathBuf>,

        /// When using --output-dir, also write `earth_itrf{2000|2020}_latest.bpc`.
        #[arg(long, requires = "output_dir")]
        also_latest: bool,

        /// Write SHA-256 and CRC32 checksum files into `sha2/<name>.bpc.txt` and `crc32/<name>.bpc.txt`
        /// alongside the output BPC file(s).
        #[arg(long)]
        write_checksums: bool,

        /// Optional UTC start date/epoch (e.g. `2000-01-01T00:00:00 UTC`); defaults to start of EOP file.
        #[arg(long)]
        start: Option<Epoch>,

        /// Optional UTC end date/epoch; defaults to end of EOP file.
        #[arg(long)]
        end: Option<Epoch>,

        /// Chebyshev polynomial degree per interval (default 15, sub-picoradian accuracy on 1-day intervals).
        #[arg(long, default_value_t = 15)]
        degree: usize,

        /// Interval length per Chebyshev record in seconds (default 86400 s = 1 day).
        #[arg(long, default_value_t = 86_400.0)]
        interval_s: f64,
    },
    /// Inspect an EOP file (IERS finals2000A or IGN/IERS eopc04) and print coverage & last definitive date.
    Inspect {
        /// Path to the EOP file.
        input: PathBuf,
        /// Input file format (defaults to auto-detection).
        #[arg(short, long, value_enum, default_value_t = EopFormat::Auto)]
        format: EopFormat,
    },
}

fn write_checksum_files(bpc_path: &Path, bpc_bytes: &[u8]) -> Result<(String, String), EopError> {
    let parent = bpc_path.parent().unwrap_or_else(|| Path::new("."));
    let fname = bpc_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| EopError::InvalidConfig {
            details: format!("invalid output filename: {}", bpc_path.display()),
        })?;

    let sha2_dir = parent.join("sha2");
    let crc32_dir = parent.join("crc32");
    fs::create_dir_all(&sha2_dir).context(anise_eop::eop::IoSnafu {
        action: format!("creating {}", sha2_dir.display()),
    })?;
    fs::create_dir_all(&crc32_dir).context(anise_eop::eop::IoSnafu {
        action: format!("creating {}", crc32_dir.display()),
    })?;

    let digest = Sha256::digest(bpc_bytes);
    let sha2_hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let crc32_hex = format!("{:08x}", crc32fast::hash(bpc_bytes));

    let sha2_path = sha2_dir.join(format!("{fname}.txt"));
    let crc32_path = crc32_dir.join(format!("{fname}.txt"));

    fs::write(&sha2_path, format!("{sha2_hex}  {fname}\n")).context(anise_eop::eop::IoSnafu {
        action: format!("writing {}", sha2_path.display()),
    })?;
    fs::write(&crc32_path, format!("{crc32_hex}  {fname}\n")).context(anise_eop::eop::IoSnafu {
        action: format!("writing {}", crc32_path.display()),
    })?;

    info!("Wrote SHA-256 ({sha2_hex}) -> {}", sha2_path.display());
    info!("Wrote CRC32   ({crc32_hex}) -> {}", crc32_path.display());

    Ok((sha2_hex, crc32_hex))
}

fn main() -> Result<(), EopError> {
    if var(LOG_VAR).is_err() {
        unsafe {
            set_var(LOG_VAR, "INFO");
        }
    }
    let _ = pretty_env_logger::try_init_custom_env(LOG_VAR);

    let cli = Cli::parse();
    match cli.action {
        Action::Inspect { input, format } => {
            let eop = EopSeries::from_file(&input, format)?;
            let first = eop.records.first().unwrap();
            let last = eop.records.last().unwrap();
            println!("Source:          {}", eop.source);
            println!("Format:          {:?}", eop.format);
            println!("Records:         {}", eop.records.len());
            println!(
                "First datum:     {:04}-{:02}-{:02} (MJD {:.2})",
                first.year, first.month, first.day, first.mjd_utc
            );
            println!(
                "Last datum:      {:04}-{:02}-{:02} (MJD {:.2})",
                last.year, last.month, last.day, last.mjd_utc
            );
            println!(
                "Last definitive: {:04}-{:02}-{:02} (MJD {:.2}) [{}]",
                eop.last_definitive_ymd.0,
                eop.last_definitive_ymd.1,
                eop.last_definitive_ymd.2,
                eop.last_definitive_mjd,
                eop.last_definitive_yyyymmdd()
            );
            Ok(())
        }
        Action::Build {
            input,
            model,
            format,
            extend_with,
            output,
            output_dir,
            also_latest,
            write_checksums,
            start,
            end,
            degree,
            interval_s,
        } => {
            let mut eop = EopSeries::from_file(&input, format)?;
            if let Some(ext_path) = extend_with {
                let ext = EopSeries::from_file(&ext_path, EopFormat::Auto)?;
                eop.extend_with(&ext);
            }

            let bpc = build_earth_bpc(&eop, model, start, end, degree, interval_s, None)?;
            let stamp = eop.last_definitive_yyyymmdd();
            let dated_name = format!("{}_{}.bpc", model.file_prefix(), stamp);

            let primary_path = match (output, &output_dir) {
                (Some(path), None) => path,
                (None, Some(dir)) => {
                    fs::create_dir_all(dir).context(anise_eop::eop::IoSnafu {
                        action: format!("creating output directory {}", dir.display()),
                    })?;
                    dir.join(&dated_name)
                }
                (None, None) => PathBuf::from(&dated_name),
                (Some(_), Some(_)) => unreachable!("clap conflicts_with enforces exclusivity"),
            };

            if let Some(parent) = primary_path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).context(anise_eop::eop::IoSnafu {
                    action: format!("creating parent directory {}", parent.display()),
                })?;
            }

            fs::write(&primary_path, &bpc.bytes).context(anise_eop::eop::IoSnafu {
                action: format!("writing BPC {}", primary_path.display()),
            })?;
            info!("Saved BPC -> {}", primary_path.display());

            if write_checksums {
                write_checksum_files(&primary_path, &bpc.bytes)?;
            }

            if also_latest && let Some(dir) = &output_dir {
                let latest_path = dir.join(format!("{}_latest.bpc", model.file_prefix()));
                fs::write(&latest_path, &bpc.bytes).context(anise_eop::eop::IoSnafu {
                    action: format!("writing latest BPC {}", latest_path.display()),
                })?;
                info!("Saved latest BPC -> {}", latest_path.display());
                if write_checksums {
                    write_checksum_files(&latest_path, &bpc.bytes)?;
                }
            }

            Ok(())
        }
    }
}
