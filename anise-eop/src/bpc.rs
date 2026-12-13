/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use std::f64::consts::{PI, TAU};

use anise::constants::orientations::{ECLIPJ2000, ITRF00, ITRF20, J2000_TO_ECLIPJ2000_ANGLE_RAD};
use anise::math::Matrix3;
use anise::math::rotation::r1;
use anise::naif::BPC;
use anise::naif::daf::{FileRecord, NAIFRecord, NameRecord, RCRD_LEN, SummaryRecord};
use anise::naif::pck::BPCSummaryRecord;
use clap::ValueEnum;
use hifitime::{Epoch, TimeUnits, Unit};
use log::info;
use rayon::prelude::*;
use snafu::ResultExt;
use zerocopy::IntoBytes;

use crate::eop::{BpcBuildSnafu, EopError, EopSeries};

/// DAF Type 2 (Chebyshev triplet) data type code for PCK/BPC segments.
const PCK_TYPE2_CHEBYSHEV: i32 = 2;
/// Number of 8-byte double-precision words per 1024-byte DAF record.
const WORDS_PER_RECORD: usize = RCRD_LEN / core::mem::size_of::<f64>();
/// Number of usable comment characters per 1024-byte NAIF DAF comment record.
const COMMENT_CHARS_PER_RECORD: usize = 1000;

/// Earth Terrestrial Reference Frame model and corresponding SOFA CIO precession-nutation theory.
#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
pub enum ItrfModel {
    /// ITRF2000 frame (`ITRF00`, ID 30000) using SOFA IAU 2000A CIO-based precession-nutation (`xys00a`).
    #[value(alias = "itrf2000")]
    Itrf00,
    /// ITRF2020 frame (`ITRF20`, ID 30020) using SOFA IAU 2006/2000A CIO-based precession-nutation (`xys06a`).
    #[value(alias = "itrf2020")]
    Itrf20,
}

impl ItrfModel {
    pub const fn frame_id(self) -> i32 {
        match self {
            Self::Itrf00 => ITRF00,
            Self::Itrf20 => ITRF20,
        }
    }

    pub const fn frame_name(self) -> &'static str {
        match self {
            Self::Itrf00 => "ITRF00",
            Self::Itrf20 => "ITRF20",
        }
    }

    pub const fn file_prefix(self) -> &'static str {
        match self {
            Self::Itrf00 => "earth_itrf2000",
            Self::Itrf20 => "earth_itrf2020",
        }
    }

    pub const fn theory_description(self) -> &'static str {
        match self {
            Self::Itrf00 => {
                "IAU 2000A CIO-based precession-nutation (SOFA xys00a + c2ixys + era00 + pom00 + c2tcio)"
            }
            Self::Itrf20 => {
                "IAU 2006/2000A CIO-based precession-nutation (SOFA xys06a + c2ixys + era00 + pom00 + c2tcio)"
            }
        }
    }

    /// Computes the exact GCRS (ICRS) -> ITRS 3x3 rotation matrix using SOFA CIO-based routines
    /// with interpolated EOP corrections (`xp`, `yp`, `UT1-TAI`, `dX`, `dY`).
    pub fn celestial_to_terrestrial(self, epoch: Epoch, eop: &EopSeries) -> Matrix3 {
        // Two-part TT Julian Date (matches ANISE's sofa_tt_jd_parts convention).
        let jde_tt = epoch.to_jde_tt_duration();
        let tt1 = jde_tt.to_unit(Unit::Day).trunc();
        let tt2 = (jde_tt - Unit::Day * tt1).to_unit(Unit::Day);

        // Interpolate EOPs on continuous TAI seconds (no leap-second jumps).
        let (xp_rad, yp_rad, ut1_minus_tai_s, dx_rad, dy_rad) = eop.interpolate(epoch);

        // Two-part UT1 Julian Date: UT1 = TAI + (UT1 - TAI).
        let jde_ut1 = epoch.to_jde_tai_duration() + ut1_minus_tai_s.seconds();
        let ut1a = jde_ut1.to_unit(Unit::Day).trunc();
        let ut1b = (jde_ut1 - Unit::Day * ut1a).to_unit(Unit::Day);

        // CIP coordinates (X, Y) and CIO locator s from the requested IAU model.
        let (x_model, y_model, s) = match self {
            Self::Itrf00 => sofars::pnp::xys00a(tt1, tt2),
            Self::Itrf20 => sofars::pnp::xys06a(tt1, tt2),
        };

        // Apply observed celestial pole offsets dX, dY (in radians).
        let rc2i = sofars::pnp::c2ixys(x_model + dx_rad, y_model + dy_rad, s);
        let era = sofars::erst::era00(ut1a, ut1b);
        let sp = sofars::pnp::sp00(tt1, tt2);
        let rpom = sofars::pnp::pom00(xp_rad, yp_rad, sp);
        let rc2t = sofars::pnp::c2tcio(&rc2i, era, &rpom);

        // SOFA returns row-major [[f64; 3]; 3]; nalgebra::Matrix3::new is also row-major.
        Matrix3::new(
            rc2t[0][0], rc2t[0][1], rc2t[0][2], rc2t[1][0], rc2t[1][1], rc2t[1][2], rc2t[2][0],
            rc2t[2][1], rc2t[2][2],
        )
    }
}

/// Builds a NAIF/ANISE Type 2 Chebyshev Binary Planetary Constants (BPC) kernel from an `EopSeries`.
///
/// The inertial base frame stored in the BPC is `ECLIPJ2000` (NAIF ID 17) rather than `ICRS` (ID 1)
/// to stay ~23.44 deg away from the Z-X-Z Euler angle gimbal lock singularity at dec = 0, matching
/// NAIF's own high-precision Earth BPC design.
pub fn build_earth_bpc(
    eop: &EopSeries,
    model: ItrfModel,
    start_epoch: Option<Epoch>,
    end_epoch: Option<Epoch>,
    degree: usize,
    interval_length_s: f64,
    extra_comment: Option<&str>,
) -> Result<BPC, EopError> {
    if degree == 0 || degree > 30 {
        return Err(EopError::InvalidConfig {
            details: format!("Chebyshev degree must be between 1 and 30 (got {degree})"),
        });
    }
    if !interval_length_s.is_finite() || interval_length_s <= 0.0 {
        return Err(EopError::InvalidConfig {
            details: format!(
                "interval length must be finite and positive (got {interval_length_s})"
            ),
        });
    }

    let first_et_s = eop.records.first().unwrap().et_s;
    let last_et_s = eop.records.last().unwrap().et_s;

    let start_et_s = match start_epoch {
        Some(ep) => ep.to_et_seconds().max(first_et_s),
        None => first_et_s,
    };
    let req_end_et_s = match end_epoch {
        Some(ep) => ep.to_et_seconds().min(last_et_s),
        None => last_et_s,
    };

    if req_end_et_s <= start_et_s {
        return Err(EopError::InvalidConfig {
            details: format!(
                "effective BPC coverage is empty: start {} >= end {}",
                Epoch::from_et_seconds(start_et_s),
                Epoch::from_et_seconds(req_end_et_s)
            ),
        });
    }

    // Use full equal-length intervals strictly inside the EOP domain (no extrapolation).
    let span_s = req_end_et_s - start_et_s;
    let num_records = (span_s / interval_length_s).floor() as usize;
    if num_records == 0 {
        return Err(EopError::InvalidConfig {
            details: format!(
                "coverage span ({span_s:.1} s) is smaller than one interval ({interval_length_s:.1} s)"
            ),
        });
    }
    let actual_end_et_s = start_et_s + (num_records as f64) * interval_length_s;

    let num_coeffs = degree + 1;
    let rsize = 2 + 3 * num_coeffs;
    let radius_s = 0.5 * interval_length_s;

    // Precompute Chebyshev-Gauss quadrature nodes in ascending time order (tau from -1 to +1)
    // so phase unwrapping of RA and twist across each interval is strictly monotonic.
    let num_nodes = (degree + 16).max(32);
    let mut taus = Vec::with_capacity(num_nodes);
    let mut cos_table = vec![0.0; num_coeffs * num_nodes];
    for m in 0..num_nodes {
        let theta = PI * ((num_nodes - 1 - m) as f64 + 0.5) / (num_nodes as f64);
        taus.push(theta.cos());
        for j in 0..num_coeffs {
            cos_table[j * num_nodes + m] = ((j as f64) * theta).cos();
        }
    }

    // ANISE composes ICRS -> ECLIPJ2000 (R1(+eps0)) -> ITRF (R_bpc).
    // Therefore R_bpc = R_c2t * R1(-eps0) so that R_bpc * R1(+eps0) = R_c2t.
    let r1_neg_eps0 = r1(-J2000_TO_ECLIPJ2000_ANGLE_RAD);
    let inv_m = 1.0 / (num_nodes as f64);
    let two_inv_m = 2.0 / (num_nodes as f64);

    info!(
        "Fitting {} Type 2 Chebyshev records (degree {degree}, interval {interval_length_s:.0} s) for {} (ID {})...",
        num_records,
        model.frame_name(),
        model.frame_id()
    );

    // Fit every daily Chebyshev record in parallel.
    let record_blocks: Vec<Vec<f64>> = (0..num_records)
        .into_par_iter()
        .map(|rec_idx| {
            let midpoint_et_s = start_et_s + (rec_idx as f64 + 0.5) * interval_length_s;
            let mut ra_vals = Vec::with_capacity(num_nodes);
            let mut dec_vals = Vec::with_capacity(num_nodes);
            let mut twist_vals = Vec::with_capacity(num_nodes);

            for &tau in &taus {
                let epoch = Epoch::from_et_seconds(midpoint_et_s + radius_s * tau);
                let rc2t = model.celestial_to_terrestrial(epoch, eop);
                let m = rc2t * r1_neg_eps0;

                // Extract Z-X-Z Euler angles for ANISE/SPICE convention:
                //   M = R3(twist) * R1(dec) * R3(ra)
                //   M[2,0] = sin(dec)*sin(ra),  M[2,1] = -sin(dec)*cos(ra),  M[2,2] = cos(dec)
                //   M[0,2] = sin(twist)*sin(dec), M[1,2] = cos(twist)*sin(dec)
                let dec = m[(2, 0)].hypot(m[(2, 1)]).atan2(m[(2, 2)]);
                let mut ra = m[(2, 0)].atan2(-m[(2, 1)]);
                let mut twist = m[(0, 2)].atan2(m[(1, 2)]);

                // Continuously unwrap RA and twist to avoid +/-pi branch jumps inside the interval.
                if let Some(&prev_ra) = ra_vals.last() {
                    let mut diff = ra - prev_ra;
                    while diff > PI {
                        ra -= TAU;
                        diff -= TAU;
                    }
                    while diff < -PI {
                        ra += TAU;
                        diff += TAU;
                    }
                }
                if let Some(&prev_twist) = twist_vals.last() {
                    let mut diff = twist - prev_twist;
                    while diff > PI {
                        twist -= TAU;
                        diff -= TAU;
                    }
                    while diff < -PI {
                        twist += TAU;
                        diff += TAU;
                    }
                }

                ra_vals.push(ra);
                dec_vals.push(dec);
                twist_vals.push(twist);
            }

            let mut rec = Vec::with_capacity(rsize);
            rec.push(midpoint_et_s);
            rec.push(radius_s);

            for series in [&ra_vals, &dec_vals, &twist_vals] {
                for j in 0..num_coeffs {
                    let row_off = j * num_nodes;
                    let mut sum = 0.0;
                    for m in 0..num_nodes {
                        sum += series[m] * cos_table[row_off + m];
                    }
                    let coeff = if j == 0 { sum * inv_m } else { sum * two_inv_m };
                    rec.push(coeff);
                }
            }

            rec
        })
        .collect();

    // Flatten all records plus the 4-double Type 2 footer.
    let total_words = num_records * rsize + 4;
    let mut seg_doubles = Vec::with_capacity(total_words);
    for block in record_blocks {
        seg_doubles.extend_from_slice(&block);
    }
    seg_doubles.push(start_et_s);
    seg_doubles.push(interval_length_s);
    seg_doubles.push(rsize as f64);
    seg_doubles.push(num_records as f64);

    // Build DAF comment area (1000 usable ASCII bytes per 1024-byte record, NUL line separators,
    // EOT (0x04) terminator for full NAIF SPICE + ANISE compatibility).
    let (def_y, def_m, def_d) = eop.last_definitive_ymd;
    let mut comment_lines = vec![
        format!(
            "Binary High-Precision Earth PCK File ({}) - Nyx Space ANISE",
            model.frame_name()
        ),
        "================================================================".to_string(),
        String::new(),
        format!("Primary EOP source:        {}", eop.source),
        format!("EOP input format:          {:?}", eop.format),
    ];
    if let Some(ext) = &eop.extension_source {
        comment_lines.push(format!("Prediction extension:      {ext}"));
    }
    comment_lines.extend([
        format!("UTC last definitive datum: {def_y:04}-{def_m:02}-{def_d:02}T00:00:00 UTC"),
        format!(
            "ET Start time:             {}",
            Epoch::from_et_seconds(start_et_s)
        ),
        format!(
            "ET Stop time:              {}",
            Epoch::from_et_seconds(actual_end_et_s)
        ),
        String::new(),
        format!(
            "Frame ID:                  {} ({})",
            model.frame_id(),
            model.frame_name()
        ),
        format!("Inertial base frame ID:    {ECLIPJ2000} (ECLIPJ2000)"),
        format!("Theory:                    {}", model.theory_description()),
        format!(
            "Chebyshev fit:             degree {degree}, interval {interval_length_s:.1} s, {num_records} records"
        ),
    ]);
    if let Some(extra) = extra_comment {
        comment_lines.push(String::new());
        comment_lines.push(extra.to_string());
    }

    let mut comment_stream = Vec::new();
    for line in &comment_lines {
        comment_stream.extend_from_slice(line.as_bytes());
        comment_stream.push(0x00);
    }
    comment_stream.push(0x04);

    let num_comment_records = comment_stream.len().div_ceil(COMMENT_CHARS_PER_RECORD);
    let mut comment_bytes = Vec::with_capacity(num_comment_records * RCRD_LEN);
    for chunk in comment_stream.chunks(COMMENT_CHARS_PER_RECORD) {
        let mut rcrd = [0u8; RCRD_LEN];
        rcrd[..chunk.len()].copy_from_slice(chunk);
        comment_bytes.extend_from_slice(&rcrd);
    }

    // DAF record numbering (1-based):
    //   Record 1:                    FileRecord
    //   Records 2..=1+C:             Comment records (C = num_comment_records)
    //   Record 2+C (fwrd = bwrd):    SummaryRecord + BPCSummaryRecord
    //   Record 3+C:                  NameRecord
    //   Record 4+C..:                Type 2 Chebyshev segment data
    let fwrd = (2 + num_comment_records) as u32;
    let first_data_word = ((fwrd as usize) + 1) * WORDS_PER_RECORD + 1;
    let last_data_word = first_data_word + seg_doubles.len() - 1;
    let free_addr = last_data_word + 1;

    let internal_name = format!("Nyx Space ANISE {} Earth BPC", model.frame_name());
    let mut file_rcrd = FileRecord::bpc(&internal_name);
    file_rcrd.forward = fwrd;
    file_rcrd.backward = fwrd;
    file_rcrd.free_addr = u32::try_from(free_addr).map_err(|_| EopError::InvalidConfig {
        details: "DAF free_addr exceeds u32".to_string(),
    })?;

    let summary_header = SummaryRecord {
        next_record: 0.0,
        prev_record: 0.0,
        num_summaries: 1.0,
    };
    let bpc_summary = BPCSummaryRecord {
        start_epoch_et_s: start_et_s,
        end_epoch_et_s: actual_end_et_s,
        frame_id: model.frame_id(),
        inertial_frame_id: ECLIPJ2000,
        data_type_i: PCK_TYPE2_CHEBYSHEV,
        start_idx: i32::try_from(first_data_word).map_err(|_| EopError::InvalidConfig {
            details: "BPC start_idx exceeds i32".to_string(),
        })?,
        end_idx: i32::try_from(last_data_word).map_err(|_| EopError::InvalidConfig {
            details: "BPC end_idx exceeds i32".to_string(),
        })?,
        unused: 0,
    };

    let mut summary_rcrd_bytes = [0u8; RCRD_LEN];
    summary_rcrd_bytes[..SummaryRecord::SIZE].copy_from_slice(summary_header.as_bytes());
    summary_rcrd_bytes[SummaryRecord::SIZE..SummaryRecord::SIZE + BPCSummaryRecord::SIZE]
        .copy_from_slice(bpc_summary.as_bytes());

    let mut name_record = NameRecord::blank();
    let seg_name = format!("Earth PCK, {} Frame (Nyx Space)", model.frame_name());
    name_record.set_nth_name(0, file_rcrd.summary_size(), &seg_name);

    let data_bytes = seg_doubles.as_bytes();
    let total_raw_len = (1 + num_comment_records + 2) * RCRD_LEN + data_bytes.len();
    let padded_len = total_raw_len.div_ceil(RCRD_LEN) * RCRD_LEN;

    let mut out_bytes = Vec::with_capacity(padded_len);
    out_bytes.extend_from_slice(file_rcrd.as_bytes());
    out_bytes.extend_from_slice(&comment_bytes);
    out_bytes.extend_from_slice(&summary_rcrd_bytes);
    out_bytes.extend_from_slice(name_record.as_bytes());
    out_bytes.extend_from_slice(data_bytes);
    out_bytes.resize(padded_len, 0);

    // Parse back through ANISE's BPC parser to guarantee structural validity and build the index.
    let mut bpc = BPC::parse(out_bytes.into()).context(BpcBuildSnafu)?;
    bpc.set_crc32();

    info!(
        "Built {} BPC ({} bytes, CRC32 0x{:08X}), coverage {} .. {}",
        model.frame_name(),
        bpc.bytes.len(),
        bpc.crc32(),
        Epoch::from_et_seconds(start_et_s),
        Epoch::from_et_seconds(actual_end_et_s),
    );

    Ok(bpc)
}
