/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

// Credit: ChatGPT for 80% of the code to parse the file from the SPICE docs.

use core::fmt;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use log::{error, info, warn};

use crate::constants::celestial_objects::{
    EARTH, MERCURY, MERCURY_BARYCENTER, VENUS, VENUS_BARYCENTER,
};
use crate::constants::orientations::ICRS;
use crate::math::Matrix3;
use crate::math::rotation::{DCM, Quaternion, r1, r2, r3};
use crate::naif::kpl::Parameter;
use crate::naif::kpl::fk::FKItem;
use crate::naif::kpl::tpc::TPCItem;
use crate::structure::dataset::{DataSetError, DataSetType};
use crate::structure::metadata::Metadata;
use crate::structure::planetocentric::ellipsoid::Ellipsoid;
use crate::structure::planetocentric::phaseangle::PhaseAngle;
use crate::structure::planetocentric::{MAX_NUT_PREC_ANGLES, PlanetaryData};
use crate::structure::{EulerParameterDataSet, PlanetaryDataSet};

use super::{KPLItem, KPLValue};

// IERS Earth GM should be used in TT compatible reference systems (basically Earth orbiters).
// IERS defines it as 3.986004418e+05 km^3/s^2 as a TCG-compatible frame but the footnote recommends using ..4415
// for TT-compatible systems. This also matches the GM value of the EGM2008 gravity field.
// Source: https://www.iers.org/fileadmin/SharedDocs/Publikationen/EN/IERS/Publications/tn/TechnNote36/tn36_015.pdf
const IERS_EARTH_GM_KM3_S2: f64 = 398600.4415;

#[derive(Debug, PartialEq, Eq)]
enum BlockType {
    Comment,
    Data,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub keyword: String,
    pub value: String,
}

impl Assignment {
    pub fn to_value(&self) -> KPLValue {
        let value = &self.value;
        // Sanitize the input
        let value = value.
            // Remove parentheses
            // Convert remove the extra single quotes
            // there usually aren't commas, only sometimes
            replace(['(', ')', ',', '\''], "");

        let vec: Vec<&str> = value.split_whitespace().filter(|s| !s.is_empty()).collect();
        // If there are multiple items, we assume this is a vector
        if vec.len() > 1 {
            KPLValue::Matrix(
                vec.iter()
                    .map(|s| s.trim().replace("D", "E").parse::<f64>().unwrap_or(0.0))
                    .collect(),
            )
        } else if vec.is_empty() {
            // Return the original value as a string
            KPLValue::String(self.value.clone())
        } else {
            // We have exactly one item, let's try to convert it as an integer first
            if let Ok(as_int) = vec[0].parse::<i32>() {
                KPLValue::Integer(as_int)
            } else if let Ok(as_f64) = vec[0].trim().replace("D", "E").parse::<f64>() {
                KPLValue::Float(as_f64)
            } else {
                // Darn, let's default to string
                KPLValue::String(value.clone())
            }
        }
    }
}

pub fn parse_file<P: AsRef<Path> + fmt::Debug, I: KPLItem>(
    file_path: P,
    show_comments: bool,
) -> Result<HashMap<i32, I>, DataSetError> {
    let file = File::open(&file_path).map_err(|source| DataSetError::IO {
        action: "opening KPL file",
        source,
    })?;
    let mut reader = BufReader::new(file);
    parse_bytes(&mut reader, show_comments)
}

pub fn parse_bytes<R: BufRead, I: KPLItem>(
    reader: &mut R,
    show_comments: bool,
) -> Result<HashMap<i32, I>, DataSetError> {
    let mut block_type = BlockType::Comment;
    let mut assignments = vec![];

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => continue, // skip lines that can't be read (invalid UTF-8)
        };
        let tline = line.trim();

        if tline.starts_with("\\begintext") {
            block_type = BlockType::Comment;
            continue;
        } else if tline.starts_with("\\begindata") {
            block_type = BlockType::Data;
            continue;
        }

        if block_type == BlockType::Comment && show_comments {
            println!("{line}");
        } else if block_type == BlockType::Data {
            let parts: Vec<&str> = line.split('=').map(|s| s.trim()).collect();
            if parts.len() == 2 {
                let keyword = parts[0];
                let value = parts[1];
                let assignment = Assignment {
                    keyword: keyword.to_string(),
                    value: value.to_string(),
                };
                assignments.push(assignment);
            } else if let Some(mut assignment) = assignments.pop() {
                // This is a continuation of the previous line, so let's grab the data and append the value we're reading now.
                // We're adding the full line with all of the extra spaces because the parsing needs those delimiters to not bunch together all of the floats.
                assignment.value += &line;
                assignments.push(assignment);
            }
        }
    }
    // Now let's parse all of the assignments and put it into a pretty hash map.
    let mut map = HashMap::new();
    for item in assignments {
        let key = I::extract_key(&item);
        if key == -1 {
            // This is metadata
            continue;
        }
        let body_map = map.entry(key).or_insert_with(|| I::default());
        body_map.parse(item);
    }
    Ok(map)
}

/// Converts two KPL/TPC files, one defining the planetary constants as text, and the other defining the gravity parameters, into the PlanetaryDataSet equivalent ANISE file.
/// KPL/TPC files must be converted into "PCA" (Planetary Constant ANISE) files before being loaded into ANISE.
pub fn convert_tpc<P: AsRef<Path> + fmt::Debug>(
    pck: P,
    gm: P,
    use_iers_earth_gm: bool,
) -> Result<PlanetaryDataSet, DataSetError> {
    let gravity_data = parse_file::<_, TPCItem>(gm, false)?;
    let planetary_data = parse_file::<_, TPCItem>(pck, false)?;
    convert_tpc_items(planetary_data, gravity_data, use_iers_earth_gm)
}

/// SPICE allows the quadratic term of POLE_RA, POLE_DEC and PM to be omitted, in which case it is
/// zero (e.g. BODY616 in pck00011.tpc). The nutation/precession coefficients are appended to the
/// polynomial before it is handed to `PhaseAngle::maybe_new`, which can no longer tell where the
/// polynomial ends, so pad the polynomial to its three terms first.
fn pad_quadratic_term(coeffs: &mut Vec<f64>) {
    if !coeffs.is_empty() && coeffs.len() < 3 {
        coeffs.resize(3, 0.0);
    }
}

pub fn convert_tpc_items(
    mut planetary_data: HashMap<i32, TPCItem>,
    gravity_data: HashMap<i32, TPCItem>,
    use_iers_earth_gm: bool,
) -> Result<PlanetaryDataSet, DataSetError> {
    let mut dataset = PlanetaryDataSet::default();

    // The orientation of a planet or satellite reads the nutation and precession
    // angles of its system (`object_id / 100`). A system whose bodies have no
    // periodic terms, like Pluto's, defines nothing in the TPC, so add an empty
    // entry for it. It gets the system's gravity data below, like any other entry.
    let missing_systems: Vec<i32> = planetary_data
        .keys()
        .filter(|&&id| (101..1000).contains(&id) && ![MERCURY, VENUS].contains(&id))
        .map(|&id| id / 100)
        .filter(|system_id| !planetary_data.contains_key(system_id))
        .collect();
    for system_id in missing_systems {
        planetary_data.insert(
            system_id,
            TPCItem {
                body_id: Some(system_id),
                ..Default::default()
            },
        );
    }

    for (key, value) in gravity_data {
        if let Some(planet_data) = planetary_data.get_mut(&key) {
            for (gk, gv) in value.data {
                planet_data.data.insert(gk, gv);
            }
        }
    }

    // Now that planetary_data has everything, we'll create the planetary dataset in the ANISE ASN1 format.

    for (object_id, planetary_data) in planetary_data {
        match planetary_data.data.get(&Parameter::GravitationalParameter) {
            Some(mu_km3_s2_value) => {
                match mu_km3_s2_value {
                    KPLValue::Float(mu_km3_s2) => {
                        let mu_km3_s2 = if use_iers_earth_gm && object_id == EARTH {
                            IERS_EARTH_GM_KM3_S2
                        } else {
                            *mu_km3_s2
                        };
                        // Build the ellipsoid
                        let ellipsoid = match planetary_data.data.get(&Parameter::Radii) {
                            Some(radii_km) => match radii_km {
                                KPLValue::Float(radius_km) => {
                                    Some(Ellipsoid::from_sphere(*radius_km))
                                }
                                KPLValue::Matrix(radii_km) => match radii_km.len() {
                                    2 => Some(Ellipsoid::from_spheroid(radii_km[0], radii_km[1])),
                                    3 => Some(Ellipsoid {
                                        semi_major_equatorial_radius_km: radii_km[0],
                                        semi_minor_equatorial_radius_km: radii_km[1],
                                        polar_radius_km: radii_km[2],
                                    }),
                                    len => {
                                        return Err(DataSetError::Conversion {
                                            action: format!(
                                                "Radii matrix should be length 2 or 3 but was {len}"
                                            ),
                                        });
                                    }
                                },
                                _ => {
                                    return Err(DataSetError::Conversion {
                                        action: format!(
                                            "Radii should be float or matrix, got {radii_km:?}"
                                        ),
                                    });
                                }
                            },
                            None => None,
                        };

                        let mut constant = match planetary_data.data.get(&Parameter::PoleRa) {
                            Some(data) => {
                                match data {
                                    KPLValue::Matrix(pole_ra_data) => {
                                        let mut pole_ra_data = pole_ra_data.clone();
                                        pad_quadratic_term(&mut pole_ra_data);
                                        if let Some(coeffs) =
                                            planetary_data.data.get(&Parameter::NutPrecRa)
                                        {
                                            pole_ra_data.extend(coeffs.to_vec_f64().map_err(|_| {
                                            DataSetError::Conversion { action: format!("NutPrecRa coefficients must be a matrix but was {coeffs:?}") }
                                        })?);
                                        }
                                        let pola_ra = PhaseAngle::maybe_new(&pole_ra_data);

                                        let pole_dec_data = planetary_data
                                            .data
                                            .get(&Parameter::PoleDec)
                                            .ok_or(DataSetError::Conversion {
                                                action: "missing PoleDec parameter".to_owned(),
                                            })?;
                                        let mut pola_dec_data: Vec<f64> = pole_dec_data
                                            .to_vec_f64()
                                            .map_err(|_| DataSetError::Conversion {
                                                action: format!(
                                                "PoleDec must be a matrix but was {pole_dec_data:?}"
                                            ),
                                            })?;
                                        pad_quadratic_term(&mut pola_dec_data);
                                        if let Some(coeffs) =
                                            planetary_data.data.get(&Parameter::NutPrecDec)
                                        {
                                            pola_dec_data.extend(coeffs.to_vec_f64().map_err(|_| {
                                            DataSetError::Conversion { action: format!("NutPrecDec coefficients must be a matrix but was {coeffs:?}") }
                                        })?);
                                        }
                                        let pola_dec = PhaseAngle::maybe_new(&pola_dec_data);

                                        let prime_mer_data = planetary_data
                                            .data
                                            .get(&Parameter::PrimeMeridian)
                                            .ok_or(DataSetError::Conversion {
                                                action: "missing PrimeMeridian parameter"
                                                    .to_owned(),
                                            })?;
                                        let mut prime_mer_data: Vec<f64> = prime_mer_data
                                        .to_vec_f64()
                                        .map_err(|_| DataSetError::Conversion { action: format!("PrimeMeridian must be a matrix but was {prime_mer_data:?}") })?;
                                        pad_quadratic_term(&mut prime_mer_data);
                                        if let Some(coeffs) =
                                            planetary_data.data.get(&Parameter::NutPrecPm)
                                        {
                                            prime_mer_data.extend(coeffs.to_vec_f64().map_err(|_| DataSetError::Conversion { action: format!("NutPrecPm must be a matrix but was {coeffs:?}") })?);
                                        }
                                        let prime_mer = PhaseAngle::maybe_new(&prime_mer_data);

                                        let long_axis = match planetary_data
                                            .data
                                            .get(&Parameter::LongAxis)
                                        {
                                            Some(val) => match val {
                                                KPLValue::Float(data) => Some(*data),
                                                KPLValue::Matrix(data) => {
                                                    if data.is_empty() {
                                                        return Err(DataSetError::Conversion {
                                                            action: "long axis matrix is empty"
                                                                .to_string(),
                                                        });
                                                    }
                                                    Some(data[0])
                                                }
                                                _ => {
                                                    return Err(DataSetError::Conversion {
                                                        action: format!(
                                                            "long axis must be float or matrix, got {val:?}"
                                                        ),
                                                    });
                                                }
                                            },
                                            None => None,
                                        };

                                        PlanetaryData {
                                            object_id,
                                            parent_id: if [MERCURY, VENUS].contains(&object_id) {
                                                ICRS
                                            } else if object_id > 100 {
                                                object_id / 100
                                            } else {
                                                ICRS
                                            },
                                            mu_km3_s2,
                                            shape: ellipsoid,
                                            pole_right_ascension: pola_ra,
                                            pole_declination: pola_dec,
                                            prime_meridian: prime_mer,
                                            long_axis,
                                            ..Default::default()
                                        }
                                    }
                                    _ => {
                                        return Err(DataSetError::Conversion {
                                            action: format!(
                                                "expected Matrix as PoleRa parameter but got {data:?}"
                                            ),
                                        });
                                    }
                                }
                            }
                            None => {
                                // Assume not rotation data available
                                PlanetaryData {
                                    object_id,
                                    mu_km3_s2,
                                    shape: ellipsoid,
                                    parent_id: ICRS,
                                    ..Default::default()
                                }
                            }
                        };

                        // Add the nutation precession angles, which are defined for the system
                        if let Some(nut_prec_val) =
                            planetary_data.data.get(&Parameter::NutPrecAngles)
                        {
                            let nut_prec_data = nut_prec_val.to_vec_f64().map_err(|_| {
                                DataSetError::Conversion {
                                    action: format!(
                                        "NutPrecAngles must be a Matrix but was {nut_prec_val:?}"
                                    ),
                                }
                            })?;

                            let phase_deg = match planetary_data
                                .data
                                .get(&Parameter::MaxPhaseDegree)
                            {
                                Some(val) => {
                                    let max_deg =
                                        val.to_i32().map_err(|_| DataSetError::Conversion {
                                            action: format!(
                                                "MaxPhaseDegree must be an Integer but was {val:?}"
                                            ),
                                        })?;

                                    // The chunk size is this degree plus one, so the degree
                                    // has to be known good before the addition: the previous
                                    // zero check only ever caught -1, and it sat behind an
                                    // add that i32::MAX already overflowed.
                                    if max_deg < 1 || max_deg as usize + 1 > nut_prec_data.len() {
                                        return Err(DataSetError::Conversion {
                                            action: format!(
                                                "MaxPhaseDegree must be between 1 and {} but was {max_deg}",
                                                nut_prec_data.len().saturating_sub(1)
                                            ),
                                        });
                                    }

                                    max_deg as usize + 1
                                }
                                None => 2,
                            };

                            let mut coeffs = [PhaseAngle::<0>::default(); MAX_NUT_PREC_ANGLES];
                            let mut num = 0;
                            for (i, nut_prec) in nut_prec_data.chunks(phase_deg).enumerate() {
                                if i >= coeffs.len() {
                                    return Err(DataSetError::Conversion {
                                        action: format!(
                                            "Index {} exceeds the maximum number of nutation precession angles ({})",
                                            i,
                                            coeffs.len()
                                        ),
                                    });
                                }

                                if nut_prec.len() < 2 {
                                    return Err(DataSetError::Conversion {
                                        action: format!(
                                            "Expected nut prec data to be array of length 2 but was {}",
                                            nut_prec.len()
                                        ),
                                    });
                                }

                                coeffs[i] = PhaseAngle::<0> {
                                    offset_deg: nut_prec[0],
                                    rate_deg: nut_prec[1],
                                    // Present when MAX_PHASE_DEGREE is 2, e.g. Phobos' tidal term.
                                    accel_deg: nut_prec.get(2).copied().unwrap_or(0.0),
                                    ..Default::default()
                                };
                                num += 1;
                            }

                            constant.num_nut_prec_angles = num;
                            constant.nut_prec_angles = coeffs;
                        };

                        // Skip the DER serialization in full.
                        dataset.push(constant, Some(object_id), None)?;
                        info!("Added {object_id}");
                    }
                    _ => error!(
                        "skipping {object_id}: gravity data is {mu_km3_s2_value:?} (want float)"
                    ),
                }
            }
            None => {
                warn!("skipping {object_id}: no gravity data")
            }
        }
    }

    // Add Mercury and Venus aliases last so explicit barycenter entries take
    // precedence regardless of input order.
    for (body_id, system_id) in [(MERCURY, MERCURY_BARYCENTER), (VENUS, VENUS_BARYCENTER)] {
        if !dataset.lut.by_id.contains_key(&system_id)
            && let Some(&index) = dataset.lut.by_id.get(&body_id)
        {
            dataset
                .lut
                .append_id(system_id, index)
                .map_err(|source| DataSetError::DataSetLut {
                    action: "adding planetary system alias",
                    source,
                })?;
        }
    }

    if use_iers_earth_gm && dataset.get_by_id(EARTH).is_err() {
        warn!("use_iers_earth_gm was set, but Earth (ID {EARTH}) is not present in the dataset");
    }

    info!("added {} items", dataset.lut.by_id.len());

    dataset.set_crc32();
    dataset.metadata = Metadata::default();
    dataset.metadata.dataset_type = DataSetType::PlanetaryData;

    Ok(dataset)
}

/// Converts a KPL/FK file, that defines frame constants like fixed rotations, and frame name to ID mappings into the EulerParameterDataSet equivalent ANISE file.
/// KPL/FK files must be converted into "EPA" (Euler Parameter ANISE) files before being loaded into ANISE.
pub fn convert_fk<P: AsRef<Path> + fmt::Debug>(
    fk_file_path: P,
    show_comments: bool,
) -> Result<EulerParameterDataSet, DataSetError> {
    let assignments = parse_file::<_, FKItem>(fk_file_path, show_comments)?;
    convert_fk_items(assignments)
}

pub fn convert_fk_items(
    assignments: HashMap<i32, FKItem>,
) -> Result<EulerParameterDataSet, DataSetError> {
    let mut dataset = EulerParameterDataSet::default();
    let mut ids_to_update = Vec::new();

    // Add all of the data into the data set
    for (id, item) in assignments {
        // A class 4 (TK) frame is defined relative to the frame named in RELATIVE, whether it is
        // specified with ANGLES or with a MATRIX, so record both kinds for the parent fix up below.
        if (item.data.contains_key(&Parameter::Angles)
            || item.data.contains_key(&Parameter::Matrix))
            && let Some(class) = item.data.get(&Parameter::Class)
        {
            let class_val = class.to_i32().map_err(|_| DataSetError::Conversion {
                action: format!("Class must be an Integer but was {class:?}"),
            })?;
            if class_val == 4 {
                // This is a relative frame.
                let relative_to = item.data.get(&Parameter::Relative).ok_or(DataSetError::Conversion {
                    action: format!("frame {id} is class 4 relative to, but the RELATIVE_TO token was not found"),
                })?;
                let relative_to =
                    relative_to
                        .to_string()
                        .map_err(|_| DataSetError::Conversion {
                            action: format!("Relative must be a String but was {relative_to:?}"),
                        })?;

                // Always mark as something to update later.
                ids_to_update.push((id, relative_to.clone()));
            }
        }

        if !item.data.contains_key(&Parameter::Angles)
            && !item.data.contains_key(&Parameter::Matrix)
        {
            let mut warn = false;
            if let Some(class) = item.data.get(&Parameter::Class) {
                let class_val = class.to_i32().map_err(|_| DataSetError::Conversion {
                    action: format!("Class must be an Integer but was {class:?}"),
                })?;
                if class_val == 2 {
                    // BPC based frame, insert as-is.
                    // Class 2 need a BPC for the full rotation.
                    dataset.push(Quaternion::identity(id, id), Some(id), item.name.as_deref())?;
                } else {
                    warn = true;
                }
            } else {
                warn = true;
            }
            if warn {
                warn!("{id} contains neither angles nor matrix, cannot convert to Euler Parameter");
                continue;
            }
        } else if let Some(angles) = item.data.get(&Parameter::Angles) {
            let unit = item
                .data
                .get(&Parameter::Units)
                .ok_or(DataSetError::Conversion {
                    action: format!("no unit data for FK ID {id}"),
                })?;
            let mut angle_data = angles.to_vec_f64().map_err(|_| DataSetError::Conversion {
                action: format!("Angle data must be a Matrix but was {angles:?}"),
            })?;
            // Convert the angles data into degrees, using the angle units SPICE accepts for TK frames.
            let unit_str = unit.to_string().map_err(|_| DataSetError::Conversion {
                action: format!("Units must be a String but was {unit:?}"),
            })?;
            let units_per_deg = match unit_str.trim().to_ascii_uppercase().as_str() {
                "DEGREES" => 1.0,
                "RADIANS" => 1.0_f64.to_radians(),
                "ARCMINUTES" => 60.0,
                "ARCSECONDS" => 3600.0,
                "HOURANGLE" => 1.0 / 15.0,
                "MINUTEANGLE" => 4.0,
                "SECONDANGLE" => 240.0,
                _ => {
                    return Err(DataSetError::Conversion {
                        action: format!("unsupported angle units `{unit_str}` for FK ID {id}"),
                    });
                }
            };
            for item in &mut angle_data {
                *item /= units_per_deg;
            }
            // Build the quaternion from the Euler matrices
            let from = id;
            let to = item
                .data
                .get(&Parameter::Center)
                .ok_or(DataSetError::Conversion {
                    action: "missing Center parameter".to_owned(),
                })?;
            let to = to.to_i32().map_err(|_| DataSetError::Conversion {
                action: format!("Center parameter must be an Integer but was {to:?}"),
            })?;
            let mut dcm = Matrix3::identity();

            let axes = item
                .data
                .get(&Parameter::Axes)
                .ok_or(DataSetError::Conversion {
                    action: "Missing Axes parameter".to_owned(),
                })?;
            let axes = axes.to_vec_f64().map_err(|_| DataSetError::Conversion {
                action: format!("Axes must be a Matrix but was {axes:?}"),
            })?;

            if axes.len() != angle_data.len() {
                return Err(DataSetError::Conversion {
                    action: format!(
                        "Mismatch between axes length ({}) and angle_data length ({})",
                        axes.len(),
                        angle_data.len()
                    ),
                });
            }

            for (i, rot) in axes.iter().enumerate() {
                let this_dcm = if rot == &1.0 {
                    r1(angle_data[i].to_radians())
                } else if rot == &2.0 {
                    r2(angle_data[i].to_radians())
                } else {
                    r3(angle_data[i].to_radians())
                };
                dcm *= this_dcm;
            }
            // Convert to quaternion
            let q = DCM {
                rot_mat: dcm,
                to,
                from,
                rot_mat_dt: None,
            }
            .into();

            dataset.push(q, Some(id), item.name.as_deref())?;
        } else if let Some(matrix) = item.data.get(&Parameter::Matrix) {
            let mat_data = matrix.to_vec_f64().map_err(|_| DataSetError::Conversion {
                action: format!("Matrix parameter must be a Matrix but was {matrix:?}"),
            })?;
            if mat_data.len() != 9 {
                return Err(DataSetError::Conversion {
                    action: format!("Matrix data must be length 9 but was {}", mat_data.len()),
                });
            }
            let rot_mat = Matrix3::new(
                mat_data[0],
                mat_data[1],
                mat_data[2],
                mat_data[3],
                mat_data[4],
                mat_data[5],
                mat_data[6],
                mat_data[7],
                mat_data[8],
            );
            let center = item
                .data
                .get(&Parameter::Center)
                .ok_or(DataSetError::Conversion {
                    action: "missing Center parameter".to_owned(),
                })?;
            let to = center.to_i32().map_err(|_| DataSetError::Conversion {
                action: format!("Center parameter must be an Integer but was {center:?}"),
            })?;

            let dcm = DCM {
                from: id,
                to,
                rot_mat,
                rot_mat_dt: None,
            };

            dataset.push(dcm.into(), Some(id), item.name.as_deref())?;
        }
    }

    // Finally, let's update the frames of the IDs defined as relative.
    for (id, relative_to) in ids_to_update {
        let parent_idx = dataset
            .lut
            .by_name
            .get(&relative_to)
            .ok_or(DataSetError::Conversion {
                action: format!(
                    "frame {id} is class 4 relative to `{relative_to}`, but that frame is not found"
                ),
            })?;

        // The TK frame rotates into the RELATIVE frame itself, so its parent is that frame's ID
        // and not the frame that the RELATIVE frame is in turn defined against.
        let parent_id = dataset.data[(*parent_idx) as usize].from;

        // Modify this EP.
        let index = dataset.lut.by_id.get(&id).ok_or(DataSetError::Conversion {
            action: format!("frame {id} not found in dataset lookup table"),
        })?;
        // Grab the data
        let this_q = dataset
            .data
            .get_mut(*index as usize)
            .ok_or(DataSetError::Conversion {
                action: format!("frame {id} data index {} out of bounds", *index),
            })?;
        this_q.to = parent_id;
    }

    dataset.set_crc32();
    dataset.metadata = Metadata::default();
    dataset.metadata.dataset_type = DataSetType::EulerParameterData;

    Ok(dataset)
}

#[cfg(test)]
mod tpc_conversion_ut {
    use super::*;

    fn planetary_items_with_gravity(ids: &[i32]) -> HashMap<i32, TPCItem> {
        ids.iter()
            .copied()
            .map(|id| {
                let mut item = TPCItem {
                    body_id: Some(id),
                    ..Default::default()
                };
                item.data.insert(
                    Parameter::GravitationalParameter,
                    KPLValue::Float(f64::from(id)),
                );
                (id, item)
            })
            .collect()
    }

    #[rstest::rstest]
    #[case::aliases(&[199, 299, 399], [199, 299])]
    #[case::mercury_barycenter(&[1, 199, 299], [1, 299])]
    #[case::venus_barycenter(&[2, 199, 299], [199, 2])]
    #[case::both_barycenters(&[1, 2, 199, 299], [1, 2])]
    #[case::barycenters_without_planets(&[1, 2], [1, 2])]
    fn gh850_tpc_system_aliases(#[case] ids: &[i32], #[case] expected_ids: [i32; 2]) {
        let planetary = planetary_items_with_gravity(ids);
        let dataset = convert_tpc_items(planetary, HashMap::new(), false).unwrap();

        assert_eq!(dataset.data.len(), ids.len());
        for &id in ids {
            assert_eq!(dataset.get_by_id(id).unwrap().object_id, id);
        }
        for (system_id, expected_id) in [1, 2].into_iter().zip(expected_ids) {
            assert_eq!(dataset.get_by_id(system_id).unwrap().object_id, expected_id);
        }
        assert!(dataset.get_by_id(3).is_err());
    }

    #[test]
    fn gh850_skipped_barycenter_uses_body_alias() {
        let mut planetary = planetary_items_with_gravity(&[1, 199]);
        // A parsed barycenter without gravity data is skipped during conversion.
        planetary
            .get_mut(&1)
            .unwrap()
            .data
            .remove(&Parameter::GravitationalParameter);
        let dataset = convert_tpc_items(planetary, HashMap::new(), false).unwrap();

        assert_eq!(dataset.data.len(), 1);
        assert_eq!(
            dataset.get_by_id(1).unwrap(),
            dataset.get_by_id(199).unwrap()
        );
    }

    /// Builds the minimal TPC data for body 599 that reaches the nutation precession
    /// angle conversion, with the provided MAX_PHASE_DEGREE.
    fn tpc_items(max_phase_degree: i32) -> (HashMap<i32, TPCItem>, HashMap<i32, TPCItem>) {
        let mut planetary = TPCItem {
            body_id: Some(599),
            ..Default::default()
        };
        planetary.data.insert(
            Parameter::PoleRa,
            KPLValue::Matrix(vec![268.056595, -0.006499, 0.0]),
        );
        planetary.data.insert(
            Parameter::PoleDec,
            KPLValue::Matrix(vec![64.495303, 0.002413, 0.0]),
        );
        planetary.data.insert(
            Parameter::PrimeMeridian,
            KPLValue::Matrix(vec![284.95, 870.536642, 0.0]),
        );
        planetary.data.insert(
            Parameter::NutPrecAngles,
            KPLValue::Matrix(vec![73.32, 91472.9]),
        );
        planetary.data.insert(
            Parameter::MaxPhaseDegree,
            KPLValue::Integer(max_phase_degree),
        );

        let mut gravity = TPCItem {
            body_id: Some(599),
            ..Default::default()
        };
        gravity.data.insert(
            Parameter::GravitationalParameter,
            KPLValue::Float(126686531.9),
        );

        (
            HashMap::from([(599, planetary)]),
            HashMap::from([(599, gravity)]),
        )
    }

    #[test]
    fn reject_out_of_range_max_phase_degree() {
        // i32::MAX overflowed the `+ 1` that builds the chunk size, and the zero check
        // that followed it only ever rejected -1.
        for max_phase_degree in [i32::MAX, 0, -1, -5] {
            let (planetary, gravity) = tpc_items(max_phase_degree);
            assert!(
                convert_tpc_items(planetary, gravity, false).is_err(),
                "accepted MAX_PHASE_DEGREE of {max_phase_degree}"
            );
        }
    }

    #[test]
    fn accept_in_range_max_phase_degree() {
        let (planetary, gravity) = tpc_items(1);
        let dataset = convert_tpc_items(planetary, gravity, false).unwrap();
        assert_eq!(dataset.get_by_id(599).unwrap().num_nut_prec_angles, 1);
    }

    #[test]
    fn keep_quadratic_nut_prec_term() {
        // With MAX_PHASE_DEGREE = 2 each angle carries a T^2 coefficient, which was dropped.
        let (mut planetary, gravity) = tpc_items(2);
        planetary.get_mut(&599).unwrap().data.insert(
            Parameter::NutPrecAngles,
            KPLValue::Matrix(vec![
                190.72646643,
                15917.10818695,
                0.0,
                189.63271560,
                41215158.1842005,
                12.711923222,
            ]),
        );
        let dataset = convert_tpc_items(planetary, gravity, false).unwrap();
        let system = dataset.get_by_id(599).unwrap();
        assert_eq!(system.num_nut_prec_angles, 2);
        assert_eq!(system.nut_prec_angles[0].accel_deg, 0.0);
        assert_eq!(system.nut_prec_angles[1].offset_deg, 189.63271560);
        assert_eq!(system.nut_prec_angles[1].rate_deg, 41215158.1842005);
        assert_eq!(system.nut_prec_angles[1].accel_deg, 12.711923222);
    }

    #[test]
    fn keep_linear_only_orientation() {
        // pck00011.tpc gives Prometheus (616) a POLE_RA, POLE_DEC and PM without the quadratic term.
        let (mut planetary, gravity) = tpc_items(1);
        let body = planetary.get_mut(&599).unwrap();
        body.data
            .insert(Parameter::PoleRa, KPLValue::Matrix(vec![40.58, -0.036]));
        body.data
            .insert(Parameter::PoleDec, KPLValue::Matrix(vec![83.53, -0.004]));
        body.data.insert(
            Parameter::PrimeMeridian,
            KPLValue::Matrix(vec![296.14, 587.289]),
        );
        body.data
            .insert(Parameter::NutPrecRa, KPLValue::Matrix(vec![0.5]));
        let dataset = convert_tpc_items(planetary, gravity, false).unwrap();
        let body = dataset.get_by_id(599).unwrap();

        let pole_ra = body.pole_right_ascension.unwrap();
        assert_eq!(pole_ra.offset_deg, 40.58);
        assert_eq!(pole_ra.rate_deg, -0.036);
        assert_eq!(pole_ra.accel_deg, 0.0);
        assert_eq!(pole_ra.coeffs_count, 1);
        assert_eq!(pole_ra.coeffs[0], 0.5);

        let pole_dec = body.pole_declination.unwrap();
        assert_eq!(pole_dec.offset_deg, 83.53);
        assert_eq!(pole_dec.rate_deg, -0.004);

        let prime_mer = body.prime_meridian.unwrap();
        assert_eq!(prime_mer.offset_deg, 296.14);
        assert_eq!(prime_mer.rate_deg, 587.289);
        assert_eq!(prime_mer.accel_deg, 0.0);
    }

    #[test]
    fn vector_values_accept_d_exponent() {
        // SPICE text kernels allow the Fortran `D` exponent marker in vectors as well
        // as in single values.
        let assignment = Assignment {
            keyword: "BODY399_RADII".to_string(),
            value: "( 6378.1366D0 6.3781366D+03 6356.7519 )".to_string(),
        };
        assert_eq!(
            assignment.to_value(),
            KPLValue::Matrix(vec![6378.1366, 6378.1366, 6356.7519])
        );
    }

    #[test]
    fn use_iers_earth_gm_applies_with_and_without_pole_orientation() {
        let make_earth_items = |with_pole: bool| {
            let mut earth_pck = TPCItem {
                body_id: Some(EARTH),
                ..Default::default()
            };
            earth_pck.data.insert(
                Parameter::Radii,
                KPLValue::Matrix(vec![6378.1366, 6378.1366, 6356.7519]),
            );
            if with_pole {
                earth_pck
                    .data
                    .insert(Parameter::PoleRa, KPLValue::Matrix(vec![0.0, -0.641, 0.0]));
                earth_pck.data.insert(
                    Parameter::PoleDec,
                    KPLValue::Matrix(vec![90.0, -0.557, 0.0]),
                );
                earth_pck.data.insert(
                    Parameter::PrimeMeridian,
                    KPLValue::Matrix(vec![190.147, 360.9856235, 0.0]),
                );
            }
            let mut earth_gm = TPCItem {
                body_id: Some(EARTH),
                ..Default::default()
            };
            earth_gm.data.insert(
                Parameter::GravitationalParameter,
                KPLValue::Float(398600.435507023),
            );
            (
                HashMap::from([(EARTH, earth_pck)]),
                HashMap::from([(EARTH, earth_gm)]),
            )
        };

        // Without pole RA/DEC, use_iers_earth_gm = true must still override Earth GM.
        let (pck, gm) = make_earth_items(false);
        let ds_no_pole = convert_tpc_items(pck, gm, true).unwrap();
        assert_eq!(
            ds_no_pole.get_by_id(EARTH).unwrap().mu_km3_s2,
            IERS_EARTH_GM_KM3_S2
        );

        // With pole RA/DEC, use_iers_earth_gm = true overrides Earth GM.
        let (pck, gm) = make_earth_items(true);
        let ds_with_pole = convert_tpc_items(pck, gm, true).unwrap();
        assert_eq!(
            ds_with_pole.get_by_id(EARTH).unwrap().mu_km3_s2,
            IERS_EARTH_GM_KM3_S2
        );

        // With use_iers_earth_gm = false, original GM from the TPC is preserved.
        let (pck, gm) = make_earth_items(false);
        let ds_default = convert_tpc_items(pck, gm, false).unwrap();
        assert_eq!(
            ds_default.get_by_id(EARTH).unwrap().mu_km3_s2,
            398600.435507023
        );
    }
}
