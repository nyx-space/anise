/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use std::collections::HashMap;

use hifitime::Epoch;

#[cfg(feature = "python")]
use pyo3::prelude::*;
use snafu::ensure;

use crate::naif::BPC;
use crate::naif::daf::NAIFSummaryRecord;
use crate::naif::pck::BPCSummaryRecord;
use crate::orientations::{NoOrientationsLoadedSnafu, OrientationError};
use crate::{NaifId, naif::daf::DAFError};
use log::{error, warn};

use super::{Almanac, next_default_alias};

impl Almanac {
    pub fn from_bpc(bpc: BPC) -> Self {
        let me = Self::default();
        me.with_bpc(bpc)
    }

    /// Loads a new Binary Planetary Constants (BPC) kernel into a new context, using the system time as the alias. If the time is not availble, then 0 TAI is used.
    /// This new context is needed to satisfy the unloading of files. In fact, to unload a file, simply let the newly loaded context drop out of scope and Rust will clean it up.
    pub fn with_bpc(self, bpc: BPC) -> Self {
        self.with_bpc_as(bpc, None)
    }

    /// Loads a new Binary Planetary Constant (BPC) file into a new context, naming it with the provided alias or the current system time.
    /// To unload a file, call bpc_unload.
    pub fn with_bpc_as(mut self, bpc: BPC, alias: Option<String>) -> Self {
        let alias = alias.unwrap_or_else(|| next_default_alias("bpc"));
        if self.bpc_data.contains_key(&alias) {
            warn!("unloading BPC `{alias}`");
        }
        self.bpc_data.insert(alias, bpc);
        self
    }

    /// Unloads the BPC with the provided alias.
    /// **WARNING:** This causes the order of the loaded files to be perturbed, which may be an issue if several SPKs with the same IDs are loaded.
    pub fn bpc_unload(&mut self, alias: &str) -> Result<(), OrientationError> {
        if self.bpc_data.swap_remove(alias).is_none() {
            Err(OrientationError::AliasNotFound {
                alias: alias.to_string(),
                action: "unload BPC",
            })
        } else {
            Ok(())
        }
    }
    pub fn num_loaded_bpc(&self) -> usize {
        self.bpc_data.len()
    }

    /// Returns the summary given the name of the summary record if that summary has data defined at the requested epoch and the BPC where this name was found to be valid at that epoch.
    pub fn bpc_summary_from_name_at_epoch(
        &self,
        name: &str,
        epoch: Epoch,
    ) -> Result<(&BPCSummaryRecord, usize, Option<usize>, usize), OrientationError> {
        for (no, bpc) in self.bpc_data.values().rev().enumerate() {
            if let Ok((summary, daf_idx, idx_in_bpc)) = bpc.summary_from_name_at_epoch(name, epoch)
            {
                return Ok((summary, self.num_loaded_bpc() - no - 1, daf_idx, idx_in_bpc));
            }
        }

        // If we're reached this point, there is no relevant summary at this epoch.
        Err(OrientationError::BPC {
            action: "searching for BPC summary",
            source: DAFError::SummaryNameAtEpochError {
                kind: "BPC",
                name: name.to_string(),
                epoch,
            },
        })
    }

    /// Returns the summary given the id of the summary record if that summary has data defined at the requested epoch
    pub fn bpc_summary_at_epoch(
        &self,
        id: i32,
        epoch: Epoch,
    ) -> Result<(&BPCSummaryRecord, usize, Option<usize>, usize), OrientationError> {
        let epoch_et_s = epoch.to_et_seconds();
        for (no, bpc) in self.bpc_data.values().rev().enumerate() {
            if let Ok((summary, daf_idx, idx_in_bpc)) = bpc.summary_from_id_at_epoch(id, epoch_et_s)
            {
                // NOTE: We're iterating backward, so the correct BPC number is "total loaded" minus "current iteration".
                return Ok((summary, self.num_loaded_bpc() - no - 1, daf_idx, idx_in_bpc));
            }
        }

        // If the ID is not present at all, bpc_domain_and_gap will report it.
        let (start, end, has_gap) = self.bpc_domain_and_gap(id)?;
        let gap_str = if has_gap { " (with gaps)" } else { "" };
        error!(
            "Almanac: summary {id} valid from {start} to {end}{gap_str} but not at requested {epoch}"
        );
        // If we're reached this point, there is no relevant summary at this epoch.
        Err(OrientationError::BPC {
            action: "searching for SPK summary",
            source: DAFError::SummaryIdAtEpochError {
                kind: "BPC",
                id,
                epoch,
                start,
                end,
                has_gap,
            },
        })
    }

    /// Returns the summary given the name of the summary record.
    pub fn bpc_summary_from_name(
        &self,
        name: &str,
    ) -> Result<(&BPCSummaryRecord, usize, Option<usize>, usize), OrientationError> {
        for (no, bpc) in self.bpc_data.values().rev().enumerate() {
            if let Ok((summary, daf_idx, idx_in_bpc)) = bpc.summary_from_name(name) {
                return Ok((summary, self.num_loaded_bpc() - no - 1, daf_idx, idx_in_bpc));
            }
        }

        // If we're reached this point, there is no relevant summary at this epoch.
        Err(OrientationError::BPC {
            action: "searching for BPC summary",
            source: DAFError::SummaryNameError {
                kind: "BPC",
                name: name.to_string(),
            },
        })
    }

    /// Returns the summary given the name of the summary record if that summary has data defined at the requested epoch
    pub fn bpc_summary(
        &self,
        id: i32,
    ) -> Result<(&BPCSummaryRecord, usize, Option<usize>, usize), OrientationError> {
        for (no, bpc) in self.bpc_data.values().rev().enumerate() {
            if let Ok((summary, daf_idx, idx_in_bpc)) = bpc.summary_from_id(id) {
                // NOTE: We're iterating backward, so the correct BPC number is "total loaded" minus "current iteration".
                return Ok((summary, self.num_loaded_bpc() - no - 1, daf_idx, idx_in_bpc));
            }
        }

        // If we're reached this point, there is no relevant summary
        Err(OrientationError::BPC {
            action: "searching for BPC summary",
            source: DAFError::SummaryIdError { kind: "BPC", id },
        })
    }
}

#[cfg_attr(feature = "python", pymethods)]
impl Almanac {
    /// Returns a vector of the summaries whose ID matches the desired `id`, in the order in which they will be used, i.e. in reverse loading order.
    ///
    /// # Warning
    /// This function performs a memory allocation.
    ///
    /// :type id: int
    /// :rtype: typing.List
    pub fn bpc_summaries(&self, id: NaifId) -> Result<Vec<BPCSummaryRecord>, OrientationError> {
        let mut summaries = vec![];

        for bpc in self.bpc_data.values().rev() {
            for these_summaries in bpc.iter_summary_blocks().flatten() {
                for summary in these_summaries {
                    if summary.id() == id {
                        summaries.push(*summary);
                    }
                }
            }
        }

        if summaries.is_empty() {
            // If we're reached this point, there is no relevant summary
            Err(OrientationError::BPC {
                action: "searching for BPC summary",
                source: DAFError::SummaryIdError { kind: "BPC", id },
            })
        } else {
            Ok(summaries)
        }
    }

    /// Returns the applicable domain of the request id, i.e. start and end epoch that the provided id has loaded data.
    ///
    /// :type id: int
    /// :rtype: tuple[Epoch, Epoch]
    pub fn bpc_domain(&self, id: NaifId) -> Result<(Epoch, Epoch), OrientationError> {
        let (start, end, _) = self.bpc_domain_and_gap(id)?;
        Ok((start, end))
    }

    /// Returns the applicable domain of the request id and whether there is a gap in coverage.
    ///
    /// :type id: int
    /// :rtype: tuple[Epoch, Epoch, bool]
    pub(crate) fn bpc_domain_and_gap(
        &self,
        id: NaifId,
    ) -> Result<(Epoch, Epoch, bool), OrientationError> {
        let mut summaries = self.bpc_summaries(id)?;
        summaries.sort_by_key(|summary| summary.start_epoch());

        let start = summaries
            .first()
            .expect("summaries is non-empty")
            .start_epoch();
        let end = summaries
            .iter()
            .map(|s| s.end_epoch())
            .max()
            .expect("summaries is non-empty");

        let mut has_gap = false;
        let mut max_covered = summaries[0].end_epoch();
        for summary in summaries.iter().skip(1) {
            if summary.start_epoch() > max_covered {
                has_gap = true;
                break;
            }
            if summary.end_epoch() > max_covered {
                max_covered = summary.end_epoch();
            }
        }

        Ok((start, end, has_gap))
    }

    /// Returns a map of each loaded BPC ID to its domain validity.
    ///
    /// # Warning
    /// This function performs a memory allocation.
    ///
    /// :rtype: dict[int, tuple[Epoch, Epoch]]
    pub fn bpc_domains(&self) -> Result<HashMap<NaifId, (Epoch, Epoch)>, OrientationError> {
        ensure!(self.num_loaded_bpc() > 0, NoOrientationsLoadedSnafu);

        let mut domains = HashMap::new();
        for bpc in self.bpc_data.values().rev() {
            for these_summaries in bpc.iter_summary_blocks().flatten() {
                for summary in these_summaries {
                    let this_id = summary.id();
                    match domains.get_mut(&this_id) {
                        Some((cur_start, cur_end)) => {
                            if *cur_start > summary.start_epoch() {
                                *cur_start = summary.start_epoch();
                            }
                            if *cur_end < summary.end_epoch() {
                                *cur_end = summary.end_epoch();
                            }
                        }
                        None => {
                            domains.insert(this_id, (summary.start_epoch(), summary.end_epoch()));
                        }
                    }
                }
            }
        }

        Ok(domains)
    }
}

#[cfg(test)]
mod ut_almanac_bpc {
    use crate::prelude::{Almanac, Epoch};

    #[test]
    fn summaries_nothing_loaded() {
        let almanac = Almanac::default();

        let e = Epoch::now().unwrap();

        assert!(
            almanac.bpc_summary(0).is_err(),
            "empty Almanac should report an error"
        );
        assert!(
            almanac.bpc_summary_at_epoch(0, e).is_err(),
            "empty Almanac should report an error"
        );
        assert!(
            almanac.bpc_summary_from_name("invalid name").is_err(),
            "empty Almanac should report an error"
        );
        assert!(
            almanac
                .bpc_summary_from_name_at_epoch("invalid name", e)
                .is_err(),
            "empty Almanac should report an error"
        );
    }

    #[test]
    fn bpc_domain_gap_error_message() {
        use crate::naif::BPC;
        use crate::naif::daf::{FileRecord, SummaryRecord};
        use crate::naif::pck::BPCSummaryRecord;
        use bytes::Bytes;
        use zerocopy::IntoBytes;

        fn craft_bpc(start_et: f64, end_et: f64) -> BPC {
            let mut file_record = FileRecord::bpc("TEST");
            file_record.forward = 2;
            file_record.nd = 2;
            file_record.ni = 5;

            let mut bytes = Vec::new();
            bytes.extend_from_slice(file_record.as_bytes());
            bytes.resize(1024, 0);

            let summary_header = SummaryRecord {
                next_record: 0.0,
                prev_record: 0.0,
                num_summaries: 1.0,
            };
            let summary = BPCSummaryRecord {
                frame_id: 3000,
                start_epoch_et_s: start_et,
                end_epoch_et_s: end_et,
                ..Default::default()
            };

            let mut summary_record = Vec::new();
            summary_record.extend_from_slice(summary_header.as_bytes());
            summary_record.extend_from_slice(summary.as_bytes());
            summary_record.resize(1024, 0);
            bytes.extend(summary_record);

            bytes.extend(vec![0u8; 1024]);

            BPC::parse(Bytes::from(bytes)).unwrap()
        }

        let bpc1 = craft_bpc(0.0, 86400.0);
        let bpc2 = craft_bpc(864000.0, 950400.0);

        let almanac = Almanac::from_bpc(bpc1).with_bpc(bpc2);

        let query_epoch = Epoch::from_et_seconds(432000.0);
        let err = almanac.bpc_summary_at_epoch(3000, query_epoch).unwrap_err();
        let err_msg = format!("{err}");
        assert!(
            err_msg.contains("(with gaps)"),
            "Error message should indicate domain gap: {err_msg}"
        );
    }
}
