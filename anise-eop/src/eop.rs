/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use std::fs;
use std::path::Path;

use anise::constants::ARCSEC_TO_RAD;
use clap::ValueEnum;
use hifitime::Epoch;
use log::{info, warn};
use snafu::prelude::*;

/// Input EOP file format supported by `anise-eop`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
pub enum EopFormat {
    /// Automatically detect whether the file is IERS `finals2000A` or IGN/IERS `eopc04`.
    Auto,
    /// IERS Rapid Service / Bulletin A fixed-width format (`finals2000A.all`, `finals2000A.data`).
    Iers,
    /// IGN / Paris Observatory IERS EOP C04 format (`eopc04.1962-now`, 20 C04 and legacy 14 C04).
    Ign,
}

#[derive(Debug, Snafu)]
#[snafu(visibility(pub))]
pub enum EopError {
    #[snafu(display("I/O error while {action}: {source}"))]
    Io {
        action: String,
        source: std::io::Error,
    },
    #[snafu(display(
        "could not detect EOP format for `{source_name}` (expected IERS finals2000A or IGN/IERS eopc04)"
    ))]
    UnknownFormat { source_name: String },
    #[snafu(display("EOP source `{source_name}` contained fewer than 2 valid records ({count})"))]
    InsufficientRecords { source_name: String, count: usize },
    #[snafu(display(
        "EOP source `{source_name}` contained no definitive (non-predictive) records"
    ))]
    NoDefinitiveRecords { source_name: String },
    #[snafu(display("invalid BPC build configuration: {details}"))]
    InvalidConfig { details: String },
    #[snafu(display("generated BPC failed DAF parsing: {source}"))]
    BpcBuild { source: anise::naif::daf::DAFError },
}

/// Single daily Earth Orientation Parameter sample stored in continuous TAI/ET scales.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct EopRecord {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub mjd_utc: f64,
    /// Continuous TAI seconds past J1900 used as the interpolation independent variable.
    pub tai_s: f64,
    /// Ephemeris Time (TDB) seconds past J2000.
    pub et_s: f64,
    /// Polar motion x coordinate (radians).
    pub xp_rad: f64,
    /// Polar motion y coordinate (radians).
    pub yp_rad: f64,
    /// Continuous UT1 - TAI offset in seconds: `(UT1 - UTC) - (TAI - UTC)`.
    /// Storing UT1 relative to TAI eliminates leap-second discontinuities during interpolation.
    pub ut1_minus_tai_s: f64,
    /// Celestial Pole Offset dX (radians).
    pub dx_rad: f64,
    /// Celestial Pole Offset dY (radians).
    pub dy_rad: f64,
    /// True for observed/final IERS or C04 data, false for Bulletin A predictions.
    pub is_definitive: bool,
}

/// Parsed, chronologically ordered Earth Orientation Parameter time series.
#[derive(Clone, Debug)]
pub struct EopSeries {
    pub records: Vec<EopRecord>,
    /// Calendar date (YYYY, MM, DD) in UTC of the last definitive (non-predictive) datum.
    pub last_definitive_ymd: (i32, u8, u8),
    pub last_definitive_mjd: f64,
    pub format: EopFormat,
    pub source: String,
    pub extension_source: Option<String>,
}

impl EopSeries {
    /// Reads and deserializes an EOP file from disk (supports both IERS `finals2000A` and IGN `eopc04`).
    pub fn from_file<P: AsRef<Path>>(path: P, format: EopFormat) -> Result<Self, EopError> {
        let path_ref = path.as_ref();
        let contents = fs::read_to_string(path_ref).context(IoSnafu {
            action: format!("reading EOP file {}", path_ref.display()),
        })?;
        let source = path_ref
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        Self::parse(&contents, format, source)
    }

    /// Deserializes either an IERS `finals2000A` file or an IGN / Paris Observatory `eopc04` file.
    pub fn parse(contents: &str, format: EopFormat, source: String) -> Result<Self, EopError> {
        // Resolve the format if Auto was requested.
        let detected_format = match format {
            EopFormat::Iers | EopFormat::Ign => format,
            EopFormat::Auto => {
                let mut guess = None;
                for line in contents.lines().take(100) {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    // IGN / Paris Observatory EOP C04 files have `#` headers or mention `C04`,
                    // or start data rows with a 4-digit year followed by 16 or 21 numeric fields.
                    if trimmed.starts_with('#') || trimmed.contains("C04") {
                        guess = Some(EopFormat::Ign);
                        break;
                    }
                    let first_tok = if trimmed.contains(';') {
                        trimmed.split(';').next().unwrap_or("").trim()
                    } else {
                        trimmed.split_whitespace().next().unwrap_or("")
                    };
                    if first_tok.len() == 4
                        && let Ok(yr) = first_tok.parse::<i32>()
                        && (1900..=2200).contains(&yr)
                    {
                        let col_count = if trimmed.contains(';') {
                            trimmed.split(';').count()
                        } else {
                            trimmed.split_whitespace().count()
                        };
                        if col_count >= 10 {
                            guess = Some(EopFormat::Ign);
                            break;
                        }
                    }
                    // IERS finals2000A fixed-width lines have I/P flags at 0-based byte 16 and 57.
                    if line.len() >= 68 {
                        let b = line.as_bytes();
                        let pm_flag = b[16] as char;
                        let ut1_flag = b[57] as char;
                        if (pm_flag == 'I' || pm_flag == 'P')
                            && (ut1_flag == 'I' || ut1_flag == 'P')
                        {
                            guess = Some(EopFormat::Iers);
                            break;
                        }
                    }
                }
                guess.ok_or_else(|| EopError::UnknownFormat {
                    source_name: source.clone(),
                })?
            }
        };

        let mut records = Vec::new();

        match detected_format {
            EopFormat::Iers => {
                // Official IERS `readme.finals2000A` fixed-width specification (1-based -> 0-based):
                //   cols   8-15 (7..15):   MJD UTC (F8.2)
                //   col      17 (16):      Bulletin A polar motion flag ('I' or 'P')
                //   cols  19-27 (18..27):  Bulletin A PM-x (arcsec)
                //   cols  38-46 (37..46):  Bulletin A PM-y (arcsec)
                //   col      58 (57):      Bulletin A UT1-UTC flag ('I' or 'P')
                //   cols  59-68 (58..68):  Bulletin A UT1-UTC (s)
                //   cols  98-106 (97..106):  Bulletin A dX w.r.t. IAU2000A (mas)
                //   cols 117-125 (116..125): Bulletin A dY w.r.t. IAU2000A (mas)
                //   cols 135-144 (134..144): Bulletin B PM-x (arcsec, optional)
                //   cols 145-154 (144..154): Bulletin B PM-y (arcsec, optional)
                //   cols 155-165 (154..165): Bulletin B UT1-UTC (s, optional)
                //   cols 166-175 (165..175): Bulletin B dX (mas, optional)
                //   cols 176-185 (175..185): Bulletin B dY (mas, optional)
                for line in contents.lines() {
                    if line.len() < 68 {
                        continue;
                    }
                    let Ok(mjd_utc) = line[7..15].trim().parse::<f64>() else {
                        continue;
                    };

                    let pm_flag = line.as_bytes()[16] as char;
                    let ut1_flag = line.as_bytes()[57] as char;

                    let Ok(mut pm_x_arcsec) = line[18..27].trim().parse::<f64>() else {
                        continue;
                    };
                    let Ok(mut pm_y_arcsec) = line[37..46].trim().parse::<f64>() else {
                        continue;
                    };
                    let Ok(mut ut1_utc_s) = line[58..68].trim().parse::<f64>() else {
                        continue;
                    };

                    // Bulletin A dX/dY are in milliarcseconds and may be blank in far predictions.
                    let mut dx_mas = line
                        .get(97..106)
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .unwrap_or(0.0);
                    let mut dy_mas = line
                        .get(116..125)
                        .and_then(|s| s.trim().parse::<f64>().ok())
                        .unwrap_or(0.0);

                    // Prefer IERS Bulletin B (final) values whenever populated.
                    let mut has_bulletin_b = false;
                    if let (Some(bx_s), Some(by_s), Some(but_s)) =
                        (line.get(134..144), line.get(144..154), line.get(154..165))
                        && let (Ok(bx), Ok(by), Ok(but)) = (
                            bx_s.trim().parse::<f64>(),
                            by_s.trim().parse::<f64>(),
                            but_s.trim().parse::<f64>(),
                        )
                    {
                        pm_x_arcsec = bx;
                        pm_y_arcsec = by;
                        ut1_utc_s = but;
                        has_bulletin_b = true;
                        if let (Some(bdx_s), Some(bdy_s)) = (line.get(165..175), line.get(175..185))
                            && let (Ok(bdx), Ok(bdy)) =
                                (bdx_s.trim().parse::<f64>(), bdy_s.trim().parse::<f64>())
                        {
                            dx_mas = bdx;
                            dy_mas = bdy;
                        }
                    }

                    let is_definitive = has_bulletin_b || (pm_flag == 'I' && ut1_flag == 'I');
                    let epoch = Epoch::from_mjd_utc(mjd_utc);
                    let (year, month, day, _, _, _, _) = epoch.to_gregorian_utc();
                    let tai_minus_utc_s =
                        (epoch.to_tai_duration() - epoch.to_utc_duration()).to_seconds();

                    records.push(EopRecord {
                        year,
                        month,
                        day,
                        mjd_utc,
                        tai_s: epoch.to_tai_seconds(),
                        et_s: epoch.to_et_seconds(),
                        xp_rad: pm_x_arcsec * ARCSEC_TO_RAD,
                        yp_rad: pm_y_arcsec * ARCSEC_TO_RAD,
                        ut1_minus_tai_s: ut1_utc_s - tai_minus_utc_s,
                        dx_rad: dx_mas * 1e-3 * ARCSEC_TO_RAD,
                        dy_rad: dy_mas * 1e-3 * ARCSEC_TO_RAD,
                        is_definitive,
                    });
                }
            }
            EopFormat::Ign => {
                // IGN / Paris Observatory IERS EOP C04 format:
                //   20 C04 (ITRF2020, 21 columns, ASCII or semicolon CSV):
                //     YR MM DD HH MJD x(") y(") UT1-UTC(s) dX(") dY(") xrt yrt LOD [8 errors]
                //   14 C04 / legacy (16 columns):
                //     YR MM DD MJD x(") y(") UT1-UTC(s) LOD dX(") dY(") [6 errors]
                for line in contents.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty()
                        || trimmed.starts_with('#')
                        || !trimmed.as_bytes()[0].is_ascii_digit()
                    {
                        continue;
                    }
                    let cols: Vec<&str> = if trimmed.contains(';') {
                        trimmed.split(';').map(|s| s.trim()).collect()
                    } else {
                        trimmed.split_whitespace().collect()
                    };
                    if cols.len() < 10 {
                        continue;
                    }
                    let Ok(yr_check) = cols[0].parse::<i32>() else {
                        continue;
                    };
                    if !(1900..=2200).contains(&yr_check) {
                        continue;
                    }

                    // Distinguish 20 C04 (col 3 is hour 0/12, col 4 is MJD >= 30000) from
                    // legacy 14 C04 (col 3 is MJD >= 30000).
                    let Ok(col3) = cols[3].parse::<f64>() else {
                        continue;
                    };
                    let (mjd_utc, pm_x_arcsec, pm_y_arcsec, ut1_utc_s, dx_arcsec, dy_arcsec) =
                        if col3 < 24.0 && cols.len() >= 10 {
                            let (Ok(mjd), Ok(px), Ok(py), Ok(ut1), Ok(dx), Ok(dy)) = (
                                cols[4].parse::<f64>(),
                                cols[5].parse::<f64>(),
                                cols[6].parse::<f64>(),
                                cols[7].parse::<f64>(),
                                cols[8].parse::<f64>(),
                                cols[9].parse::<f64>(),
                            ) else {
                                continue;
                            };
                            (mjd, px, py, ut1, dx, dy)
                        } else {
                            let (Ok(px), Ok(py), Ok(ut1), Ok(dx), Ok(dy)) = (
                                cols[4].parse::<f64>(),
                                cols[5].parse::<f64>(),
                                cols[6].parse::<f64>(),
                                cols[8].parse::<f64>(),
                                cols[9].parse::<f64>(),
                            ) else {
                                continue;
                            };
                            (col3, px, py, ut1, dx, dy)
                        };

                    let epoch = Epoch::from_mjd_utc(mjd_utc);
                    let (year, month, day, _, _, _, _) = epoch.to_gregorian_utc();
                    let tai_minus_utc_s =
                        (epoch.to_tai_duration() - epoch.to_utc_duration()).to_seconds();

                    records.push(EopRecord {
                        year,
                        month,
                        day,
                        mjd_utc,
                        tai_s: epoch.to_tai_seconds(),
                        et_s: epoch.to_et_seconds(),
                        xp_rad: pm_x_arcsec * ARCSEC_TO_RAD,
                        yp_rad: pm_y_arcsec * ARCSEC_TO_RAD,
                        ut1_minus_tai_s: ut1_utc_s - tai_minus_utc_s,
                        dx_rad: dx_arcsec * ARCSEC_TO_RAD,
                        dy_rad: dy_arcsec * ARCSEC_TO_RAD,
                        is_definitive: true,
                    });
                }
            }
            EopFormat::Auto => unreachable!(),
        }

        if records.len() < 2 {
            return Err(EopError::InsufficientRecords {
                source_name: source,
                count: records.len(),
            });
        }

        records.sort_by(|a, b| a.mjd_utc.total_cmp(&b.mjd_utc));
        records.dedup_by(|b, a| (a.mjd_utc - b.mjd_utc).abs() < 1e-9);

        let last_def = records
            .iter()
            .rev()
            .find(|r| r.is_definitive)
            .ok_or_else(|| EopError::NoDefinitiveRecords {
                source_name: source.clone(),
            })?;

        let last_definitive_ymd = (last_def.year, last_def.month, last_def.day);
        let last_definitive_mjd = last_def.mjd_utc;

        info!(
            "Loaded {} EOP records from `{source}` ({detected_format:?}); span MJD {:.2}..={:.2}; last definitive: {:04}-{:02}-{:02}",
            records.len(),
            records.first().unwrap().mjd_utc,
            records.last().unwrap().mjd_utc,
            last_definitive_ymd.0,
            last_definitive_ymd.1,
            last_definitive_ymd.2,
        );

        Ok(Self {
            records,
            last_definitive_ymd,
            last_definitive_mjd,
            format: detected_format,
            source,
            extension_source: None,
        })
    }

    /// Appends rapid/predicted records strictly after this series' last MJD without changing
    /// `last_definitive_ymd` (which always reflects the primary definitive source).
    pub fn extend_with(&mut self, extension: &EopSeries) {
        let Some(last_mjd) = self.records.last().map(|r| r.mjd_utc) else {
            return;
        };
        let mut added = 0usize;
        for rec in &extension.records {
            if rec.mjd_utc > last_mjd + 1e-6 {
                let mut predicted = *rec;
                predicted.is_definitive = false;
                self.records.push(predicted);
                added += 1;
            }
        }
        if added > 0 {
            self.extension_source = Some(extension.source.clone());
            info!(
                "Extended `{}` with {added} rapid/predicted records from `{}` (now ends at MJD {:.2})",
                self.source,
                extension.source,
                self.records.last().unwrap().mjd_utc
            );
        } else {
            warn!(
                "Extension `{}` had no records after MJD {last_mjd:.2}",
                extension.source
            );
        }
    }

    /// Formats the last definitive date as `YYYYMMDD` for file naming.
    pub fn last_definitive_yyyymmdd(&self) -> String {
        let (y, m, d) = self.last_definitive_ymd;
        format!("{y:04}{m:02}{d:02}")
    }

    /// Interpolates `(xp_rad, yp_rad, ut1_minus_tai_s, dx_rad, dy_rad)` at `epoch`
    /// using 4-point cubic Lagrange interpolation over continuous TAI seconds
    /// (falling back to linear interpolation if fewer than 4 records exist).
    pub fn interpolate(&self, epoch: Epoch) -> (f64, f64, f64, f64, f64) {
        let n = self.records.len();
        let t = epoch.to_tai_seconds();

        // Clamp to boundary records if queried marginally outside endpoints.
        if t <= self.records[0].tai_s {
            let r = &self.records[0];
            return (r.xp_rad, r.yp_rad, r.ut1_minus_tai_s, r.dx_rad, r.dy_rad);
        }
        if t >= self.records[n - 1].tai_s {
            let r = &self.records[n - 1];
            return (r.xp_rad, r.yp_rad, r.ut1_minus_tai_s, r.dx_rad, r.dy_rad);
        }

        // Find first index with tai_s > t; interval is [idx - 1, idx].
        let idx = self.records.partition_point(|r| r.tai_s <= t);

        if n < 4 {
            let r0 = &self.records[idx - 1];
            let r1 = &self.records[idx];
            let alpha = (t - r0.tai_s) / (r1.tai_s - r0.tai_s);
            return (
                r0.xp_rad + alpha * (r1.xp_rad - r0.xp_rad),
                r0.yp_rad + alpha * (r1.yp_rad - r0.yp_rad),
                r0.ut1_minus_tai_s + alpha * (r1.ut1_minus_tai_s - r0.ut1_minus_tai_s),
                r0.dx_rad + alpha * (r1.dx_rad - r0.dx_rad),
                r0.dy_rad + alpha * (r1.dy_rad - r0.dy_rad),
            );
        }

        // Centered 4-point window [start..start+4], clamped to [0..n].
        let start = idx.saturating_sub(2).min(n - 4);
        let w = &self.records[start..start + 4];
        let mut xp = 0.0;
        let mut yp = 0.0;
        let mut ut1_tai = 0.0;
        let mut dx = 0.0;
        let mut dy = 0.0;

        for (i, wi) in w.iter().enumerate() {
            let ti = wi.tai_s;
            let mut basis = 1.0;
            for (j, wj) in w.iter().enumerate() {
                if i != j {
                    basis *= (t - wj.tai_s) / (ti - wj.tai_s);
                }
            }
            xp += basis * wi.xp_rad;
            yp += basis * wi.yp_rad;
            ut1_tai += basis * wi.ut1_minus_tai_s;
            dx += basis * wi.dx_rad;
            dy += basis * wi.dy_rad;
        }

        (xp, yp, ut1_tai, dx, dy)
    }
}
