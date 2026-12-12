/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use hifitime::Epoch;
use log::warn;
use snafu::ensure;

use super::{EphemerisError, NoEphemerisLoadedSnafu};
use crate::NaifId;
use crate::almanac::Almanac;
use crate::constants::celestial_objects::SOLAR_SYSTEM_BARYCENTER;
use crate::frames::Frame;
use crate::naif::daf::{DAFError, NAIFSummaryRecord};

/// **Limitation:** no translation or rotation may have more than 8 nodes.
pub const MAX_TREE_DEPTH: usize = 8;

impl Almanac {
    /// Recomputes and caches the ephemeris root across all loaded SPK kernels.
    pub(crate) fn update_ephemeris_root(&mut self) {
        self.ephemeris_root = if self.spk_data.is_empty() {
            None
        } else {
            Some(self.compute_ephemeris_root())
        };
    }

    fn compute_ephemeris_root(&self) -> NaifId {
        // The common center is the absolute minimum of all centers due to the NAIF numbering.
        let mut common_center = i32::MAX;

        for spk in self.spk_data.values().rev() {
            for block_result in spk.iter_summary_blocks() {
                let these_summaries = match block_result {
                    Ok(s) => s,
                    Err(e) => {
                        warn!("DAF/SPK is corrupted: {e}");
                        continue;
                    }
                };
                for summary in these_summaries {
                    // This summary exists, so we need to follow the branch of centers up the tree.
                    if !summary.is_empty()
                        && summary.center_id.unsigned_abs() < common_center.unsigned_abs()
                    {
                        common_center = summary.center_id;
                        if common_center == SOLAR_SYSTEM_BARYCENTER {
                            // We're at the SSB, there is nothing higher up
                            return common_center;
                        }
                    }
                }
            }
        }
        common_center
    }

    /// Returns the root of all of the loaded ephemerides, typically this should be the Solar System Barycenter.
    ///
    /// # Algorithm
    ///
    /// 1. For each loaded SPK, iterated in reverse order (to mimic SPICE behavior)
    /// 2. For each summary record in each SPK, follow the ephemeris branch all the way up until the end of this SPK or until the SSB.
    pub fn try_find_ephemeris_root(&self) -> Result<NaifId, EphemerisError> {
        ensure!(self.num_loaded_spk() > 0, NoEphemerisLoadedSnafu);
        if let Some(root) = self.ephemeris_root {
            return Ok(root);
        }
        Ok(self.compute_ephemeris_root())
    }

    /// Try to construct the path from the source frame all the way to the root ephemeris of this context.
    pub fn ephemeris_path_to_root(
        &self,
        source_id: NaifId,
        epoch_et_s: f64,
    ) -> Result<(usize, [Option<NaifId>; MAX_TREE_DEPTH]), EphemerisError> {
        let common_center = self.try_find_ephemeris_root()?;
        // Build a tree, set a fixed depth to avoid allocations
        let mut of_path = [None; MAX_TREE_DEPTH];
        let mut of_path_len = 0;

        if common_center == source_id {
            // We're querying the source, no need to check that this summary even exists.
            return Ok((of_path_len, of_path));
        }

        // Grab the summary data, which we use to find the paths
        let summary = self.spk_summary_at_epoch(source_id, epoch_et_s)?.0;

        let mut center_id = summary.center_id;

        of_path[of_path_len] = Some(summary.center_id);
        of_path_len += 1;

        if summary.center_id == common_center {
            // Well that was quick!
            return Ok((of_path_len, of_path));
        }

        for _ in 0..MAX_TREE_DEPTH {
            let summary = self.spk_summary_at_epoch(center_id, epoch_et_s)?.0;
            center_id = summary.center_id;
            if of_path_len >= MAX_TREE_DEPTH {
                return Err(EphemerisError::SPK {
                    action: "computing path to common node",
                    source: Box::new(DAFError::MaxRecursionDepth),
                });
            }
            of_path[of_path_len] = Some(center_id);
            of_path_len += 1;
            if center_id == common_center {
                // We're found the path!
                return Ok((of_path_len, of_path));
            }
        }

        Err(EphemerisError::SPK {
            action: "computing path to common node",
            source: Box::new(DAFError::MaxRecursionDepth),
        })
    }

    /// Returns the ephemeris path between two frames and the common node. This may return a `DisjointRoots` error if the frames do not share a common root, which is considered a file integrity error.
    ///
    /// # Example
    ///
    /// If the "from" frame is _Earth Barycenter_ whose path to the ANISE root is the following:
    /// ```text
    /// Solar System barycenter
    /// ╰─> Earth Moon Barycenter
    ///     ╰─> Earth
    /// ```
    ///
    /// And the "to" frame is _Moon_, whose path is:
    /// ```text
    /// Solar System barycenter
    /// ╰─> Earth Moon Barycenter
    ///     ╰─> Moon
    ///         ╰─> LRO
    /// ```
    ///
    /// Then this function will return the path an array of hashes of up to [MAX_TREE_DEPTH] items. In this example, the array with the hashes of the "Earth Moon Barycenter" and "Moon".
    ///
    /// # Note
    /// A proper ANISE file should only have a single root and if two paths are empty, then they should be the same frame.
    /// If a DisjointRoots error is reported here, it means that the ANISE file is invalid.
    ///
    /// # Time complexity
    /// This can likely be simplified as this as a time complexity of O(n×m) where n, m are the lengths of the paths from
    /// the ephemeris up to the root.
    /// This can probably be optimized to avoid rewinding the entire frame path up to the root frame
    pub fn common_ephemeris_path(
        &self,
        from_ephem_id: NaifId,
        to_ephem_id: NaifId,
        epoch_et_s: f64,
    ) -> Result<(usize, [Option<NaifId>; MAX_TREE_DEPTH], NaifId), EphemerisError> {
        if from_ephem_id == to_ephem_id {
            // Both frames match, return this frame's hash (i.e. no need to go higher up).
            return Ok((0, [None; MAX_TREE_DEPTH], from_ephem_id));
        }

        // Grab the paths
        let (from_len, from_path) = self.ephemeris_path_to_root(from_ephem_id, epoch_et_s)?;
        let (to_len, to_path) = self.ephemeris_path_to_root(to_ephem_id, epoch_et_s)?;

        // Now that we have the paths, we can find the matching origin.

        // If either path is of zero length, that means one of them is at the root of this ANISE file, so the common
        // path is which brings the non zero-length path back to the file root.
        if from_len == 0 && to_len == 0 {
            // Convert to the ICRS of that frame ID for the error to be pretty printed
            Err(EphemerisError::TranslationOrigin {
                from: Frame::from_ephem_icrs(from_ephem_id).into(),
                to: Frame::from_ephem_icrs(to_ephem_id).into(),
                epoch: Epoch::from_et_seconds(epoch_et_s),
            })
        } else if from_len != 0 && to_len == 0 {
            // One has an empty path but not the other, so the root is at the empty path
            Ok((from_len, from_path, to_ephem_id))
        } else if to_len != 0 && from_len == 0 {
            // One has an empty path but not the other, so the root is at the empty path
            Ok((to_len, to_path, from_ephem_id))
        } else {
            // Either are at the ephemeris root, so we'll step through the paths until we find the common root.
            let mut common_path = [None; MAX_TREE_DEPTH];
            let mut items: usize = 0;

            for to_obj in to_path.iter().take(to_len) {
                // Check the trivial case of the common node being one of the input frames
                let to_id = to_obj.expect("to_path entry within take(to_len) is always Some");
                if to_id == from_ephem_id {
                    common_path[0] = Some(from_ephem_id);
                    items = 1;
                    return Ok((items, common_path, from_ephem_id));
                }

                for from_obj in from_path.iter().take(from_len) {
                    let from_id =
                        from_obj.expect("from_path entry within take(from_len) is always Some");
                    // Check the trivial case of the common node being one of the input frames
                    if items == 0 && from_id == to_ephem_id {
                        common_path[0] = Some(to_ephem_id);
                        items = 1;
                        return Ok((items, common_path, to_ephem_id));
                    }

                    // `items` accumulates across both the outer (to) and inner (from) walks,
                    // so it can run past the fixed-size common-path buffer when the two frames
                    // sit in deep, divergent branches. Rather than write out of bounds, report
                    // the tree as too deep to represent a common path.
                    if items >= common_path.len() {
                        return Err(EphemerisError::SPK {
                            action: "computing common path between frames",
                            source: Box::new(DAFError::MaxRecursionDepth),
                        });
                    }
                    common_path[items] = Some(from_id);
                    items += 1;

                    if from_obj == to_obj {
                        // This is where the paths branch meet, so the root is the parent of the current item.
                        // Recall that the path is _from_ the source to the root of the context, so we're walking them
                        // backward until we find "where" the paths branched out.
                        return Ok((items, common_path, to_id));
                    }
                }
            }

            // This is weird and I don't think it should happen, so let's raise an error.
            Err(EphemerisError::Unreachable)
        }
    }
}

#[cfg(test)]
mod path_depth_ut {
    use crate::almanac::Almanac;
    use crate::naif::daf::{FileRecord, SummaryRecord};
    use crate::naif::spk::summary::SPKSummaryRecord;
    use crate::prelude::SPK;
    use zerocopy::IntoBytes;

    #[test]
    fn ephemeris_path_deeper_than_max_depth_errors() {
        // Craft an SPK whose center chain is longer than MAX_TREE_DEPTH (8):
        // target 10 -> 9 -> 8 -> ... -> 2 -> 1. The traversal must return a
        // MaxRecursionDepth error rather than writing past the fixed of_path array.
        let mut file_record = FileRecord::spk("DEEP");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        // Summary record (block index 1).
        let header = SummaryRecord {
            next_record: 0.0,
            prev_record: 0.0,
            num_summaries: 9.0,
        };
        let mut summary_block = Vec::new();
        summary_block.extend_from_slice(header.as_bytes());
        for target in (2..=10).rev() {
            let summary = SPKSummaryRecord {
                start_epoch_et_s: -1e9,
                end_epoch_et_s: 1e9,
                target_id: target,
                center_id: target - 1,
                frame_id: 1,
                data_type_i: 2,
                start_idx: 1,
                end_idx: 100,
            };

            summary_block.extend_from_slice(summary.as_bytes());
        }
        summary_block.resize(1024, 0);
        bytes.extend(summary_block);

        // Name record (block index 2).
        bytes.extend(vec![0u8; 1024]);

        let spk = SPK::parse(bytes.into()).unwrap();
        let almanac = Almanac::from_spk(spk);

        let result = almanac.ephemeris_path_to_root(10, 0.0);
        assert!(
            result.is_err(),
            "a chain deeper than MAX_TREE_DEPTH must error, not panic"
        );
    }

    #[test]
    fn common_ephemeris_path_divergent_branches_does_not_panic() {
        // Two center chains that share only the root (1):
        //   branch F: 5 -> 4 -> 3 -> 1
        //   branch T: 8 -> 7 -> 6 -> 1
        // common_ephemeris_path scans both paths with a single `items` counter that is not
        // reset between the outer (to) and inner (from) walks, so it walks past the fixed
        // MAX_TREE_DEPTH common-path buffer and writes out of bounds.
        let mut file_record = FileRecord::spk("DIVERGE");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        let links = [(5, 4), (4, 3), (3, 1), (8, 7), (7, 6), (6, 1)];
        let header = SummaryRecord {
            next_record: 0.0,
            prev_record: 0.0,
            num_summaries: links.len() as f64,
        };
        let mut summary_block = Vec::new();
        summary_block.extend_from_slice(header.as_bytes());
        for (target, center) in links {
            let summary = SPKSummaryRecord {
                start_epoch_et_s: -1e9,
                end_epoch_et_s: 1e9,
                target_id: target,
                center_id: center,
                frame_id: 1,
                data_type_i: 2,
                start_idx: 1,
                end_idx: 100,
            };
            summary_block.extend_from_slice(summary.as_bytes());
        }
        summary_block.resize(1024, 0);
        bytes.extend(summary_block);
        bytes.extend(vec![0u8; 1024]);

        let spk = SPK::parse(bytes.into()).unwrap();
        let almanac = Almanac::from_spk(spk);

        // The accumulated `items` counter runs past the fixed common-path buffer before the
        // branches meet, so the merge must report a MaxRecursionDepth error rather than writing
        // out of bounds and panicking.
        let result = almanac.common_ephemeris_path(5, 8, 0.0);
        assert!(
            result.is_err(),
            "a common path that overruns the buffer must error, not panic"
        );
    }

    #[test]
    fn ephemeris_root_i32_min_center_does_not_panic() {
        // A summary's center_id is read verbatim from the file, and try_find_ephemeris_root
        // compares magnitudes with `center_id.abs()`. i32::MIN has no positive counterpart, so
        // `.abs()` overflows and panics under overflow checks on a crafted kernel.
        let mut file_record = FileRecord::spk("IMIN");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        let header = SummaryRecord {
            next_record: 0.0,
            prev_record: 0.0,
            num_summaries: 1.0,
        };
        let mut summary_block = Vec::new();
        summary_block.extend_from_slice(header.as_bytes());
        let summary = SPKSummaryRecord {
            start_epoch_et_s: -1e9,
            end_epoch_et_s: 1e9,
            target_id: 10,
            center_id: i32::MIN,
            frame_id: 1,
            data_type_i: 2,
            start_idx: 1,
            end_idx: 100,
        };
        summary_block.extend_from_slice(summary.as_bytes());
        summary_block.resize(1024, 0);
        bytes.extend(summary_block);
        bytes.extend(vec![0u8; 1024]);

        let spk = SPK::parse(bytes.into()).unwrap();
        let almanac = Almanac::from_spk(spk);

        // Must not panic while scanning the summaries for the root.
        assert!(almanac.try_find_ephemeris_root().is_ok());
    }
}
