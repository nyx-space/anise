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

use anise::constants::orientations::{ECLIPJ2000, ITRF20};
use anise::prelude::NAIFSummaryRecord;
use anise_eop::{EARTH_ITRF20_FILE_PREFIX, EopError, EopFormat, EopSeries, build_earth_bpc};
use clap::{Parser, Subcommand};
use hifitime::Epoch;
use log::info;
use sha2::{Digest, Sha256};
use snafu::prelude::*;

const LOG_VAR: &str = "ANISE_LOG";
const DEFAULT_CONTACT: &str = "christopher.rabotin+anise-itrf2020@gmail.com";

#[derive(Debug, Parser)]
#[clap(
    name = "anise-eop",
    author = "Rabotin, Nyx Space <https://nyxspace.com>",
    about = "Build high-precision ITRF2020 Earth BPC kernels from IERS finals2000A (or IGN/IERS EOP C04) files"
)]
struct Cli {
    #[clap(subcommand)]
    action: Action,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Build a high-precision ITRF2020 Earth BPC kernel (frame ID 30020, IAU 2006/2000A CIO theory)
    /// from an IERS finals2000A or IGN/IERS EOP C04 file.
    Build {
        /// Path to the primary EOP input file (IERS finals2000A.all or IGN/IERS eopc04.1962-now).
        #[arg(short, long)]
        input: PathBuf,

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

        /// Output directory; automatically names the kernel `earth_itrf2020_YYYYMMDD.bpc`
        /// using the last definitive (non-predictive) UTC date in the primary source.
        #[arg(long, conflicts_with = "output")]
        output_dir: Option<PathBuf>,

        /// When using --output-dir, also write `earth_itrf2020_latest.bpc`.
        #[arg(long, requires = "output_dir")]
        also_latest: bool,

        /// Write a TOML `.comments.toml` commentary sidecar file next to each output BPC file containing
        /// metadata, coverage epochs, source provenance, checksums (SHA-256 & CRC32), and a
        /// Markdown description.
        #[arg(long)]
        write_cmt: bool,

        /// Optional source URL recorded in the `.cmt` file for the primary EOP input.
        #[arg(long)]
        source_url: Option<String>,

        /// Optional UTC download timestamp (ISO 8601) recorded in the `.cmt` file for the primary EOP input.
        #[arg(long)]
        source_downloaded_at: Option<String>,

        /// Optional contact email recorded in the `.cmt` metadata section.
        #[arg(long, default_value = DEFAULT_CONTACT)]
        contact: String,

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

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn toml_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[allow(clippy::too_many_arguments)]
fn write_comment_file(
    bpc_path: &Path,
    dated_filename: &str,
    bpc_bytes: &[u8],
    start_epoch: Epoch,
    stop_epoch: Epoch,
    eop: &EopSeries,
    primary_input: &Path,
    source_url: Option<&str>,
    source_downloaded_at: Option<&str>,
    extend_with: Option<&Path>,
    contact: &str,
    degree: usize,
    interval_s: f64,
    created_at_utc: &str,
) -> Result<PathBuf, EopError> {
    let parent = bpc_path.parent().unwrap_or_else(|| Path::new("."));
    let fname = bpc_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| EopError::InvalidConfig {
            details: format!("invalid output filename: {}", bpc_path.display()),
        })?;
    let stem = bpc_path
        .file_stem()
        .and_then(|n| n.to_str())
        .ok_or_else(|| EopError::InvalidConfig {
            details: format!("invalid output filename stem: {}", bpc_path.display()),
        })?;

    let sha2_hex = sha256_hex(bpc_bytes);
    let crc32_dec = crc32fast::hash(bpc_bytes);
    let crc32_hex = format!("{crc32_dec:08x}");

    let primary_bytes = fs::read(primary_input).context(anise_eop::eop::IoSnafu {
        action: format!("reading EOP input {} for SHA-256", primary_input.display()),
    })?;
    let primary_sha256 = sha256_hex(&primary_bytes);

    let (def_y, def_m, def_d) = eop.last_definitive_ymd;
    let last_definitive_utc = format!("{def_y:04}-{def_m:02}-{def_d:02}T00:00:00Z");

    let predict_stop_utc = eop
        .records
        .last()
        .map(|r| format!("{:04}-{:02}-{:02}T00:00:00Z", r.year, r.month, r.day))
        .unwrap_or_else(|| last_definitive_utc.clone());

    let mut out = format!(
        r#"[metadata]
schema_version = 1
filename = "{fname}"
dated_filename = "{dated_filename}"
created_by = "anise-eop (Nyx Space ANISE v{version})"
created_at_utc = "{created_at_utc}"
contact = "{contact}"
fortan_free_since = "2021"
fecit = "CBR — ante machinas-cogitantes, manu hominis, amore artis, ex nocte ad caelum navigandum."

[coverage]
frame_id = {frame_id}
frame_name = "ITRF20"
base_frame_id = {base_frame_id}
base_frame_name = "ECLIPJ2000"
start_epoch = "{start_epoch}"
stop_epoch = "{stop_epoch}"
last_definitive_utc = "{last_definitive_utc}"
predict_stop_utc = "{predict_stop_utc}"
chebyshev_degree = {degree}
interval_s = {interval_s:.1}

[checksums]
sha256 = "{sha2_hex}"
crc32 = "{crc32_hex}"
crc32_dec = {crc32_dec}

[[sources]]
name = "{source_name}"
format = "{source_format}"
source_sha256 = "{primary_sha256}"
"#,
        fname = toml_escape(fname),
        dated_filename = toml_escape(dated_filename),
        version = env!("CARGO_PKG_VERSION"),
        created_at_utc = toml_escape(created_at_utc),
        contact = toml_escape(contact),
        frame_id = ITRF20,
        base_frame_id = ECLIPJ2000,
        source_name = toml_escape(&eop.source),
        source_format = format!("{:?}", eop.format).to_lowercase(),
    );

    if let Some(url) = source_url {
        out.push_str(&format!("url = \"{}\"\n", toml_escape(url)));
    }
    if let Some(dl_at) = source_downloaded_at {
        out.push_str(&format!("downloaded_at_utc = \"{}\"\n", toml_escape(dl_at)));
    }

    if let Some(ext_path) = extend_with {
        let ext_bytes = fs::read(ext_path).context(anise_eop::eop::IoSnafu {
            action: format!("reading extension EOP {} for SHA-256", ext_path.display()),
        })?;
        let ext_sha256 = sha256_hex(&ext_bytes);
        let ext_name = eop.extension_source.as_deref().unwrap_or("extension");
        out.push_str(&format!(
            "\n[[sources]]\nname = \"{}\"\nrole = \"prediction_extension\"\nsource_sha256 = \"{}\"\n",
            toml_escape(ext_name),
            ext_sha256
        ));
    }

    out.push_str(&format!(
        r#"
[notes]
description = '''
# Earth ITRF2020 High-Precision BPC

Built with `anise-eop` from `{source_name}` using IAU 2006/2000A CIO-based precession-nutation theory (`SOFA xys06a + c2ixys + era00 + pom00 + c2tcio`), aligned to EOP 20 C04 / ITRF2020 per IERS Message No. 478.

- **Orientation frame:** `ITRF20` (NAIF ID `{frame_id}`) relative to `ECLIPJ2000` (NAIF ID `{base_frame_id}`)
- **Chebyshev fit:** degree `{degree}`, interval `{interval_s:.1}` s
- **Last definitive UTC date:** `{last_definitive_utc}`
- **Prediction stop UTC date:** `{predict_stop_utc}`

Note: IERS Bulletin A (`finals2000A.all`) updates definitive (`I`-flagged) entries weekly on Thursdays. Daily builds between bulletins may share the same `last_definitive_utc` and dated filename; compare `source_sha256` and `downloaded_at_utc` above to distinguish identical inputs from updated rapid/predicted values.
'''
"#,
        source_name = eop.source,
        frame_id = ITRF20,
        base_frame_id = ECLIPJ2000,
    ));

    let cmt_path = parent.join(format!("{stem}.comments.toml"));
    fs::write(&cmt_path, out).context(anise_eop::eop::IoSnafu {
        action: format!("writing {}", cmt_path.display()),
    })?;
    info!("Wrote commentary -> {}", cmt_path.display());

    Ok(cmt_path)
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
            format,
            extend_with,
            output,
            output_dir,
            also_latest,
            write_cmt,
            source_url,
            source_downloaded_at,
            contact,
            start,
            end,
            degree,
            interval_s,
        } => {
            let mut eop = EopSeries::from_file(&input, format)?;
            if let Some(ext_path) = &extend_with {
                let ext = EopSeries::from_file(ext_path, EopFormat::Auto)?;
                eop.extend_with(&ext);
            }

            let bpc = build_earth_bpc(&eop, start, end, degree, interval_s, None)?;
            let stamp = eop.last_definitive_yyyymmdd();
            let dated_name = format!("{EARTH_ITRF20_FILE_PREFIX}_{stamp}.bpc");
            let summary = bpc
                .data_summaries(None)
                .context(anise_eop::eop::BpcBuildSnafu)?;
            let (start_epoch, stop_epoch) = match (summary.first(), summary.last()) {
                (Some(first), Some(last)) => (first.start_epoch(), last.end_epoch()),
                _ => {
                    return Err(EopError::InvalidConfig {
                        details: "built BPC contains no data segments".to_string(),
                    });
                }
            };
            let created_at_utc = Epoch::now()
                .map(|e| e.to_rfc3339())
                .unwrap_or_else(|_| "unknown".to_string());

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

            if write_cmt {
                write_comment_file(
                    &primary_path,
                    &dated_name,
                    &bpc.bytes,
                    start_epoch,
                    stop_epoch,
                    &eop,
                    &input,
                    source_url.as_deref(),
                    source_downloaded_at.as_deref(),
                    extend_with.as_deref(),
                    &contact,
                    degree,
                    interval_s,
                    &created_at_utc,
                )?;
            }

            if also_latest && let Some(dir) = &output_dir {
                let latest_path = dir.join(format!("{EARTH_ITRF20_FILE_PREFIX}_latest.bpc"));
                fs::write(&latest_path, &bpc.bytes).context(anise_eop::eop::IoSnafu {
                    action: format!("writing latest BPC {}", latest_path.display()),
                })?;
                info!("Saved latest BPC -> {}", latest_path.display());
                if write_cmt {
                    write_comment_file(
                        &latest_path,
                        &dated_name,
                        &bpc.bytes,
                        start_epoch,
                        stop_epoch,
                        &eop,
                        &input,
                        source_url.as_deref(),
                        source_downloaded_at.as_deref(),
                        extend_with.as_deref(),
                        &contact,
                        degree,
                        interval_s,
                        &created_at_utc,
                    )?;
                }
            }

            Ok(())
        }
    }
}
