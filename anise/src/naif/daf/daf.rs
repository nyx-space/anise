/*
 * ANISE Toolkit
 * Copyright (C) 2021-onward Christopher Rabotin <christopher.rabotin@gmail.com> et al. (cf. AUTHORS.md)
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * Documentation: https://nyxspace.com/
 */

use super::file_record::FileRecordError;
use super::{
    DAFError, DecodingNameSnafu, DecodingSummarySnafu, FileRecordSnafu, NAIFDataSet, NAIFRecord,
    NAIFSummaryRecord,
};
pub use super::{FileRecord, NameRecord, SummaryRecord};
use crate::errors::{DecodingError, InputOutputError};
use crate::naif::daf::DecodingDataSnafu;
use crate::{DBL_SIZE, errors::IntegrityError};
use bytes::{Bytes, BytesMut};
use core::fmt::Debug;
use core::hash::Hash;
use core::ops::Deref;
use hifitime::{Epoch, Unit};
use log::{error, warn};
use snafu::ResultExt;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use zerocopy::IntoBytes;
use zerocopy::{FromBytes, Ref};

pub type DAF<R> = GenericDAF<R, Bytes>;
pub type MutDAF<R> = GenericDAF<R, BytesMut>;

pub trait MutKind: Deref<Target = [u8]> {}
impl MutKind for Bytes {}
impl MutKind for BytesMut {}

pub(crate) const RCRD_LEN: usize = 1024;
#[derive(Clone, Default, Debug, PartialEq)]
pub struct GenericDAF<R: NAIFSummaryRecord, B: MutKind> {
    pub bytes: B,
    pub file_record: FileRecord,
    /// CRC32 field enables memory scrubbing, reducing memory errors in a radiation-laden environment.
    pub crc32: Option<u32>,
    /// Index of the NAIF ID to its summary record only if all of the summaries for this ID are chronologically ordered. Enables binary search for that ID.
    pub index: HashMap<i32, Vec<(R, Option<usize>, usize)>>,
    /// True when every non-empty summary ID in the DAF is chronologically ordered and present in `index`.
    pub(crate) index_complete: bool,
}

/// Reads and parses the file record from the DAF bytes.
/// The file record is always the first 1024 bytes of the file.
fn file_record<R: NAIFSummaryRecord>(bytes: &[u8]) -> Result<FileRecord, DAFError> {
    let file_record = FileRecord::read_from_bytes(
        bytes
            .get(..FileRecord::SIZE)
            .ok_or(DecodingError::InaccessibleBytes {
                start: 0,
                end: FileRecord::SIZE,
                size: bytes.len(),
            })
            .context(DecodingDataSnafu {
                idx: 0_usize,
                kind: R::NAME,
            })?,
    )
    .map_err(|_| DAFError::DecodingData {
        kind: R::NAME,
        idx: 0,
        source: DecodingError::Casting,
    })?;
    // Check that the endian-ness is compatible with this platform.
    file_record
        .endianness()
        .context(FileRecordSnafu { kind: R::NAME })?;
    Ok(file_record)
}

impl<R: NAIFSummaryRecord, B: MutKind> GenericDAF<R, B> {
    /// Compute the CRC32 of the underlying bytes
    pub fn crc32(&self) -> u32 {
        crc32fast::hash(&self.bytes)
    }

    /// Sets the CRC32 of this DAF.
    pub fn set_crc32(&mut self) {
        self.crc32 = Some(self.crc32());
    }

    /// Scrubs the data by computing the CRC32 of the bytes and making sure that it still matches the previously known hash
    pub fn scrub(&self) -> Result<(), IntegrityError> {
        if let Some(cur_crc32) = self.crc32
            && cur_crc32 == self.crc32()
        {
            return Ok(());
        }
        // Compiler will optimize the double computation away
        Err(IntegrityError::ChecksumInvalid {
            expected: self.crc32,
            computed: self.crc32(),
        })
    }

    /// Reads and parses the file record from the DAF bytes.
    /// The file record is always the first 1024 bytes of the file.
    pub fn file_record(&self) -> Result<FileRecord, DAFError> {
        Ok(self.file_record)
    }

    /// Reads and parses the name record from the DAF bytes.
    /// The file record contains a pointer to the start of the name record.
    pub fn name_record(&self, idx: Option<usize>) -> Result<NameRecord, DAFError> {
        // The record pointer is a raw f64 read from the summary chain, so multiplying it by the
        // record length can overflow usize on a crafted file. Guard it like daf_summary does.
        let rcrd_idx = idx
            .unwrap_or(self.file_record()?.fwrd_idx())
            .checked_mul(RCRD_LEN)
            .ok_or(DecodingError::InaccessibleBytes {
                start: 0,
                end: RCRD_LEN,
                size: self.bytes.len(),
            })
            .context(DecodingNameSnafu { kind: R::NAME })?;
        let rcrd_bytes = self
            .bytes
            .get(rcrd_idx..rcrd_idx.saturating_add(RCRD_LEN))
            .ok_or_else(|| DecodingError::InaccessibleBytes {
                start: rcrd_idx,
                end: rcrd_idx.saturating_add(RCRD_LEN),
                size: self.bytes.len(),
            })
            .context(DecodingNameSnafu { kind: R::NAME })?;
        NameRecord::read_from_bytes(rcrd_bytes).map_err(|_| DAFError::DecodingName {
            kind: R::NAME,
            source: DecodingError::Casting,
        })
    }

    /// Reads and parses the DAF summary record, starting at the provided idx (1-index!) or at the file record's forward index if no index provided.
    pub fn daf_summary(&self, idx: Option<usize>) -> Result<SummaryRecord, DAFError> {
        // The forward pointer is a 1-based record index, so a value of zero is
        // malformed; guard the subtraction so a crafted file errors out instead
        // of underflowing.
        let rcrd_idx = idx
            .unwrap_or(self.file_record()?.fwrd_idx())
            .checked_sub(1)
            .and_then(|record| record.checked_mul(RCRD_LEN))
            .ok_or(DecodingError::InaccessibleBytes {
                start: 0,
                end: RCRD_LEN,
                size: self.bytes.len(),
            })
            .context(DecodingSummarySnafu { kind: R::NAME })?;
        let rcrd_bytes = self
            .bytes
            .get(rcrd_idx..rcrd_idx.saturating_add(RCRD_LEN))
            .ok_or_else(|| DecodingError::InaccessibleBytes {
                start: rcrd_idx,
                end: rcrd_idx.saturating_add(RCRD_LEN),
                size: self.bytes.len(),
            })
            .context(DecodingSummarySnafu { kind: R::NAME })?;

        SummaryRecord::read_from_bytes(&rcrd_bytes[..SummaryRecord::SIZE])
            .or(Err(DecodingError::Casting))
            .context(DecodingSummarySnafu { kind: R::NAME })
    }

    /// Parses and returns a slice of the data summaries, starting at the provided idx (1-index!) or at the file record's forward index if no index provided.
    /// The summaries are located in the same record as the DAF summary. This function will check that each summary is valid.
    pub fn data_summaries(&self, idx: Option<usize>) -> Result<&[R], DAFError> {
        if self.file_record()?.is_empty() {
            return Err(DAFError::FileRecord {
                kind: R::NAME,
                source: FileRecordError::EmptyRecord,
            });
        }

        // The file record's forward pointer points to the first summary record.
        // It is a 1-based index, so reject a zero pointer rather than letting the
        // subtraction underflow on a crafted file.
        let rcrd_idx = match idx
            .unwrap_or(self.file_record()?.fwrd_idx())
            .checked_sub(1)
            .and_then(|record| record.checked_mul(RCRD_LEN))
            .ok_or(DecodingError::InaccessibleBytes {
                start: 0,
                end: RCRD_LEN,
                size: self.bytes.len(),
            }) {
            Ok(it) => it,
            Err(source) => {
                return Err(DAFError::DecodingSummary {
                    kind: R::NAME,
                    source,
                });
            }
        };
        let rcrd_bytes = match self
            .bytes
            .get(rcrd_idx..rcrd_idx.saturating_add(RCRD_LEN))
            .ok_or_else(|| DecodingError::InaccessibleBytes {
                start: rcrd_idx,
                end: rcrd_idx.saturating_add(RCRD_LEN),
                size: self.bytes.len(),
            }) {
            Ok(it) => it,
            Err(source) => {
                return Err(DAFError::DecodingSummary {
                    kind: R::NAME,
                    source,
                });
            }
        };

        let summaries = match Ref::<_, [R]>::from_bytes(&rcrd_bytes[SummaryRecord::SIZE..]) {
            Ok(r) => Ref::into_ref(r),
            Err(_) => &{
                R::default();
                [] as [R; 0]
            },
        };

        for summary in summaries {
            if !summary.start_epoch_et_s().is_finite() || !summary.end_epoch_et_s().is_finite() {
                return Err(DAFError::DecodingSummary {
                    kind: R::NAME,
                    source: DecodingError::Integrity {
                        source: IntegrityError::SubNormal {
                            dataset: R::NAME,
                            variable: "start or end epoch in ET seconds",
                        },
                    },
                });
            }
        }

        // The summaries are located after the main DAF summary record within the same record.
        Ok(summaries)
    }

    /// Returns the summary given the name of the summary record
    pub fn summary_from_name(&self, name: &str) -> Result<(&R, Option<usize>, usize), DAFError> {
        // Catch the error until we've reached the last summary.
        let mut idx = None;
        loop {
            let summary = self.daf_summary(idx)?;
            match self
                .name_record(idx)?
                .index_from_name::<R>(name, self.file_record()?.summary_size())
            {
                Ok(summary_idx) => {
                    // The name record is walked with the summary size declared in the file
                    // record, but the number of summaries the record holds is fixed by the
                    // size of R, so those two disagree on a crafted nd/ni pair and the name
                    // entry can sit past the last summary. Guard the lookup the same way
                    // `nth_data` does rather than indexing out of bounds.
                    let data_summary = self.data_summaries(idx)?.get(summary_idx).ok_or(
                        DAFError::InvalidIndex {
                            idx: summary_idx,
                            kind: R::NAME,
                        },
                    )?;
                    return Ok((data_summary, idx, summary_idx));
                }
                Err(e) => {
                    if summary.is_final_record() || summary.is_corrupt() {
                        return Err(e);
                    } else {
                        idx = Some(summary.next_record());
                    }
                }
            }
        }
    }

    /// Returns the summary given the name of the summary record if that summary has data defined at the requested epoch
    pub fn summary_from_name_at_epoch(
        &self,
        name: &str,
        epoch: Epoch,
    ) -> Result<(&R, Option<usize>, usize), DAFError> {
        let (summary, daf_idx, idx) = self.summary_from_name(name)?;

        if epoch >= summary.start_epoch() - Unit::Nanosecond * 100
            && epoch <= summary.end_epoch() + Unit::Nanosecond * 100
        {
            Ok((summary, daf_idx, idx))
        } else {
            error!("No summary {name} valid at epoch {epoch}");
            Err(DAFError::SummaryNameAtEpochError {
                kind: R::NAME,
                name: name.to_string(),
                epoch,
            })
        }
    }

    /// Returns the summary given the id of the summary record
    pub fn summary_from_id(&self, id: i32) -> Result<(&R, Option<usize>, usize), DAFError> {
        let mut idx = None;
        loop {
            for (summary_idx, summary) in self.data_summaries(idx)?.iter().enumerate() {
                if summary.id() == id {
                    return Ok((summary, idx, summary_idx));
                }
            }
            let summary = self.daf_summary(idx)?;
            if summary.is_final_record() || summary.is_corrupt() {
                break;
            } else {
                idx = Some(summary.next_record());
            }
        }

        Err(DAFError::SummaryIdError { kind: R::NAME, id })
    }

    /// Returns the summary, block index, and summary index in that block for the id of the summary record if that summary has data defined at the requested epoch
    pub fn summary_from_id_at_epoch(
        &self,
        id: i32,
        epoch_et_s: f64,
    ) -> Result<(&R, Option<usize>, usize), DAFError> {
        // If the summaries are ordered in the DAF file, then they are in the index, so we can run a binary search to find the proper index.
        if let Some(idx_data) = self.index.get(&id) {
            let idx = idx_data.partition_point(|(summary, _blk_idx, _summary_idx)| {
                summary.start_epoch_et_s().next_down() <= epoch_et_s
            });
            if idx == 0 {
                Err(DAFError::InterpolationDataErrorFromId {
                    kind: R::NAME,
                    id,
                    epoch: Epoch::from_et_seconds(epoch_et_s),
                })
            } else {
                let (summary, blk_idx, summary_idx) = &idx_data[idx - 1];
                if epoch_et_s <= summary.end_epoch_et_s().next_up() {
                    Ok((summary, *blk_idx, *summary_idx))
                } else {
                    Err(DAFError::InterpolationDataErrorFromId {
                        kind: R::NAME,
                        id,
                        epoch: Epoch::from_et_seconds(epoch_et_s),
                    })
                }
            }
        } else if self.index_complete {
            // Skip the slow looping if we know all of the summaries were ordered.
            Err(DAFError::InterpolationDataErrorFromId {
                kind: R::NAME,
                id,
                epoch: Epoch::from_et_seconds(epoch_et_s),
            })
        } else {
            // NOTE: We iterate through the whole summary because a specific NAIF ID may be repeated in the summary for different valid epochs
            // so we can't just call `summary_from_id`.
            let mut blk_idx = None;
            loop {
                for (summary_idx, summary) in self.data_summaries(blk_idx)?.iter().enumerate() {
                    if summary.id() == id
                        && epoch_et_s >= summary.start_epoch_et_s().next_down()
                        && epoch_et_s <= summary.end_epoch_et_s().next_up()
                    {
                        return Ok((summary, blk_idx, summary_idx));
                    }
                }
                let summary = self.daf_summary(blk_idx)?;
                if summary.is_final_record() || summary.is_corrupt() {
                    break;
                } else {
                    blk_idx = Some(summary.next_record());
                }
            }
            Err(DAFError::InterpolationDataErrorFromId {
                kind: R::NAME,
                id,
                epoch: Epoch::from_et_seconds(epoch_et_s),
            })
        }
    }

    /// Provided a name that is in the summary, return its full data, if name is available.
    pub fn data_from_name<'a, S: NAIFDataSet<'a>>(&'a self, name: &str) -> Result<S, DAFError> {
        // O(N) search through the summaries
        let mut daf_idx = None;
        loop {
            let name_rcrd = self.name_record(daf_idx)?;
            for idx in 0..name_rcrd.num_entries(self.file_record()?.summary_size()) {
                let this_name = name_rcrd.nth_name(idx, self.file_record()?.summary_size());

                if name.trim() == this_name.trim() {
                    // Found it!
                    return self.nth_data(daf_idx, idx);
                }
            }
            let summary = self.daf_summary(daf_idx)?;
            if summary.is_final_record() || summary.is_corrupt() {
                break;
            } else {
                daf_idx = Some(summary.next_record());
            }
        }
        Err(DAFError::NameError {
            kind: R::NAME,
            name: name.to_string(),
        })
    }

    /// Provided a name that is in the summary, return its full data, if name is available.
    /// This function retrieves the data associated with the nth summary record.
    pub fn nth_data<'a, S: NAIFDataSet<'a>>(
        &'a self,
        daf_idx: Option<usize>,
        idx: usize,
    ) -> Result<S, DAFError> {
        let this_summary =
            self.data_summaries(daf_idx)?
                .get(idx)
                .ok_or(DAFError::InvalidIndex {
                    idx,
                    kind: S::DATASET_NAME,
                })?;

        self.data_from_summary(this_summary, idx)
    }

    /// Retrieves the data associated with an already-resolved summary record without re-reading the summary block.
    pub(crate) fn data_from_summary<'a, S: NAIFDataSet<'a>>(
        &'a self,
        this_summary: &R,
        idx: usize,
    ) -> Result<S, DAFError> {
        self.decode_from_summary(this_summary, idx, S::from_f64_slice)
    }

    pub(crate) fn decode_from_summary<'a, T>(
        &'a self,
        this_summary: &R,
        idx: usize,
        decode: fn(&'a [f64]) -> Result<T, DecodingError>,
    ) -> Result<T, DAFError> {
        // Grab the data in native endianness
        if self.file_record.is_empty() || this_summary.is_empty() {
            return Err(DAFError::FileRecord {
                kind: R::NAME,
                source: FileRecordError::EmptyRecord,
            });
        }

        // The summary's start pointer is a 1-based array index, so a zero is
        // malformed; guard the subtraction so a crafted summary errors out
        // instead of underflowing.
        let end = this_summary.end_index().saturating_mul(DBL_SIZE);
        let start = this_summary
            .start_index()
            .checked_sub(1)
            .ok_or(DAFError::DecodingData {
                kind: R::NAME,
                idx,
                source: DecodingError::InaccessibleBytes {
                    start: 0,
                    end,
                    size: self.bytes.len(),
                },
            })?
            .saturating_mul(DBL_SIZE);
        let data: &[f64] = Ref::into_ref(
            Ref::<&[u8], [f64]>::from_bytes(
                match self
                    .bytes
                    .get(start..end)
                    .ok_or_else(|| DecodingError::InaccessibleBytes {
                        start,
                        end,
                        size: self.bytes.len(),
                    }) {
                    Ok(it) => it,
                    Err(source) => {
                        return Err(DAFError::DecodingData {
                            kind: R::NAME,
                            idx,
                            source,
                        });
                    }
                },
            )
            .map_err(|_| DAFError::DecodingData {
                kind: R::NAME,
                idx,
                source: DecodingError::Casting,
            })?,
        );

        // Convert it
        decode(data).context(DecodingDataSnafu { kind: R::NAME, idx })
    }

    pub fn comments(&self) -> Result<Option<String>, DAFError> {
        let mut rslt = String::new();
        // FWRD has the initial record of the summary. So we assume that all records between the second record and that one are comments
        // Note: fwrd_idx is 1-based index of the first summary record. So records < fwrd_idx (starting at 2) are comments.
        // In 0-based indexing (where Rec 1 is index 0), comments are at indices 1 .. fwrd_idx-1.
        // We iterate `rid` from 1 up to fwrd_idx-1.
        // Since `fwrd_idx` returns `usize` (the 1-based index), subtracting 1 gives the count of records before summary.
        // Rec 1 is File Record. Rec 2..fwrd_idx-1 are comments.
        // If fwrd_idx is 2 (minimum), range 1..1 is empty. Correct.
        let end_idx = self.file_record()?.fwrd_idx();
        let loop_end = if end_idx > 1 { end_idx - 1 } else { 1 };

        for rid in 1..loop_end {
            let bytes_slice = match self
                .bytes
                .get(rid * RCRD_LEN..(rid + 1) * RCRD_LEN)
                .ok_or_else(|| DecodingError::InaccessibleBytes {
                    start: rid * RCRD_LEN,
                    end: (rid + 1) * RCRD_LEN,
                    size: self.bytes.len(),
                }) {
                Ok(it) => it,
                Err(source) => {
                    return Err(DAFError::DecodingComments {
                        kind: R::NAME,
                        source,
                    });
                }
            };

            let s = match core::str::from_utf8(bytes_slice) {
                Ok(s) => s,
                Err(e) => {
                    // At this point, we know that the bytes are accessible because the embedded `match`
                    // did not fail, so we can perform a direct access.
                    core::str::from_utf8(&bytes_slice[..e.valid_up_to()])
                        .expect("valid_up_to guarantees valid UTF-8 up to this index")
                }
            };

            // Optimization: Avoid allocating intermediate strings.
            // Identify the start and end of meaningful content (skipping whitespace and nulls).
            // Then append the content, replacing nulls with newlines.

            // Find first non-padding char
            if let Some((start, _)) = s
                .char_indices()
                .find(|(_, c)| !c.is_whitespace() && *c != '\0')
            {
                // Find last non-padding char
                // safe to unwrap because we found at least one char above
                let (end_idx, end_char) = s
                    .char_indices()
                    .rev()
                    .find(|(_, c)| !c.is_whitespace() && *c != '\0')
                    .expect("at least one non-whitespace/non-null char was found above");
                let end = end_idx + end_char.len_utf8();

                for c in s[start..end].chars() {
                    if c == '\0' {
                        rslt.push('\n');
                    } else {
                        rslt.push(c);
                    }
                }
            }
        }

        if rslt.is_empty() {
            Ok(None)
        } else {
            Ok(Some(rslt))
        }
    }

    /// Writes the contents of this DAF file to a new location.
    pub fn persist<P: AsRef<Path>>(&self, path: P) -> Result<(), DAFError> {
        let mut fs = File::create(&path).map_err(|e| DAFError::IO {
            action: format!("creating file {}", path.as_ref().display()),
            source: InputOutputError::IOError { kind: e.kind() },
        })?;

        let file_rec = self.file_record()?;
        let mut file_rcrd = Vec::from(file_rec.as_bytes());
        // The forward pointer is a 1-based record index of the first summary record, read
        // straight from the file. The records between the file record and it hold comments, so
        // pad up to it; a pointer below 2 makes this length underflow. Guard it like daf_summary
        // does instead of panicking (or requesting a usize::MAX allocation in release).
        let comment_pad = file_rec
            .fwrd_idx()
            .checked_sub(1)
            .and_then(|records| records.checked_mul(RCRD_LEN))
            .and_then(|len| len.checked_sub(file_rcrd.len()))
            .ok_or(DecodingError::InaccessibleBytes {
                start: file_rcrd.len(),
                end: file_rec.fwrd_idx().saturating_mul(RCRD_LEN),
                size: self.bytes.len(),
            })
            .context(DecodingSummarySnafu { kind: R::NAME })?;
        file_rcrd.extend(vec![0x0; comment_pad]);
        fs.write_all(&file_rcrd).map_err(|e| DAFError::IO {
            action: "writing file record".to_string(),
            source: InputOutputError::IOError { kind: e.kind() },
        })?;

        let mut daf_summary = Vec::from(self.daf_summary(None)?.as_bytes());
        // Extend with the data summaries
        for data_summary in self.data_summaries(None)? {
            daf_summary.extend(data_summary.as_bytes());
        }
        // And pad with NULL
        daf_summary.extend(vec![0x0; RCRD_LEN - daf_summary.len()]);
        fs.write_all(&daf_summary).map_err(|e| DAFError::IO {
            action: "writing DAF summary".to_string(),
            source: InputOutputError::IOError { kind: e.kind() },
        })?;

        let mut name_rcrd = Vec::from(self.name_record(None)?.as_bytes());
        name_rcrd.extend(vec![0x0; RCRD_LEN - name_rcrd.len()]);
        fs.write_all(&name_rcrd).map_err(|e| DAFError::IO {
            action: "writing name record".to_string(),
            source: InputOutputError::IOError { kind: e.kind() },
        })?;

        // Data starts right after the summary and name records in self.bytes
        fs.write_all(&self.bytes[(file_rec.fwrd_idx() + 1) * RCRD_LEN..])
            .map_err(|e| DAFError::IO {
                action: "writing data records".to_string(),
                source: InputOutputError::IOError { kind: e.kind() },
            })
    }

    /// Returns an iterator over all summary data blocks.
    pub fn iter_summary_blocks<'a>(&'a self) -> DafBlockIterator<'a, R, B> {
        // Initialize with the first record pointer
        let start = self.file_record().map(|f| f.fwrd_idx()).unwrap_or(0);
        DafBlockIterator {
            daf: self,
            next_idx: if start > 0 { Some(start) } else { None },
        }
    }
}

impl<R: NAIFSummaryRecord> DAF<R> {
    /// Parse the provided bytes as a SPICE Double Array File.
    ///
    /// # DAF File Structure
    /// A DAF is composed of three main parts:
    /// 1. **File Record:** The first 1024 bytes describe the byte order, summary
    ///    dimensions and pointers to the other sections.
    /// 2. **Comment Area:** Optional text describing the file.
    /// 3. **Summary/Name Records and Data:** Segment descriptors, names and data arrays.
    ///
    /// # Parsing Process
    /// 1. Read the file record and convert foreign IEEE data to native byte order.
    ///    Conversion changes the underlying bytes and their CRC32.
    /// 2. Check the first name record and build the segment index.
    pub fn parse(bytes: Bytes) -> Result<Self, DAFError> {
        Self::parse_with_crc(bytes, None)
    }

    fn parse_with_crc(mut bytes: Bytes, mut crc32: Option<u32>) -> Result<Self, DAFError> {
        let file_record = match file_record::<R>(&bytes) {
            Err(DAFError::FileRecord {
                source: FileRecordError::WrongEndian,
                ..
            }) => {
                bytes = super::convert_daf_endianness(&bytes, crate::naif::Endian::u64_native())?
                    .into();
                warn!(
                    "DAF converted to native byte order. Its in-memory CRC32 differs from the file CRC32."
                );
                // Scrubbing checks the bytes that remain in memory.
                if crc32.is_some() {
                    crc32 = Some(crc32fast::hash(&bytes));
                }
                file_record::<R>(&bytes)?
            }
            result => result?,
        };
        let mut me = Self {
            file_record,
            bytes,
            crc32,
            index: HashMap::new(),
            index_complete: false,
        };
        // Ensure that we can parse the first name record.
        me.name_record(None)?;
        // Build the index for all of the NAIF IDs which are ordered in the file.
        let mut index: HashMap<i32, Vec<(R, Option<usize>, usize)>> = HashMap::new();
        let mut unsorted = HashSet::new();
        let mut visited_summary_records = HashSet::new();
        let mut blk_idx = None;
        loop {
            let current_idx = blk_idx.unwrap_or(me.file_record.fwrd_idx());
            if !visited_summary_records.insert(current_idx) {
                return Err(DAFError::DecodingSummary {
                    kind: R::NAME,
                    source: DecodingError::Integrity {
                        source: IntegrityError::InvalidValue {
                            dataset: R::NAME,
                            variable: "summary record index",
                            value: current_idx as f64,
                            reason: "because it appears more than once in the summary chain",
                        },
                    },
                });
            }

            for (summary_idx, cur_sum) in me.data_summaries(blk_idx)?.iter().enumerate() {
                // A summary record is physically padded to its fixed record size.
                // Do not index those empty slots: their default ID is zero and can
                // otherwise displace a valid, chronologically ordered ID 0 segment.
                if cur_sum.is_empty() {
                    continue;
                }
                if let Some(prev_summaries) = index.get_mut(&cur_sum.id()) {
                    let prev_sum: &R =
                        &prev_summaries.last().expect("there must be at least one").0;
                    if prev_sum.end_epoch() > cur_sum.start_epoch() {
                        // This index is not sorted because the previous summary starts before the current one, and we're iterating linerarly.
                        index.remove(&cur_sum.id());
                        unsorted.insert(cur_sum.id());
                    } else {
                        // Append this summary to the index.
                        prev_summaries.push((*cur_sum, blk_idx, summary_idx));
                    }
                } else if !unsorted.contains(&cur_sum.id()) {
                    index.insert(cur_sum.id(), vec![(*cur_sum, blk_idx, summary_idx)]);
                }
            }
            let summary = me.daf_summary(blk_idx)?;
            if summary.is_final_record() || summary.is_corrupt() {
                break;
            } else {
                blk_idx = Some(summary.next_record());
            }
        }

        me.index = index;
        me.index_complete = unsorted.is_empty();

        Ok(me)
    }

    /// Verify the supplied bytes against the expected CRC32 before parsing.
    ///
    /// After byte-order conversion, scrubbing uses the CRC32 of the converted bytes.
    pub fn check_then_parse(bytes: Bytes, expected: u32) -> Result<Self, DAFError> {
        let computed = crc32fast::hash(&bytes);
        if computed != expected {
            return Err(DAFError::DAFIntegrity {
                source: IntegrityError::ChecksumInvalid {
                    expected: Some(expected),
                    computed,
                },
            });
        }

        Self::parse_with_crc(bytes, Some(computed))
    }

    /// Loads the provided path on the heap and parse.
    /// NOTE: DAF files loaded this way will always be loaded as read-only first
    /// and you will need to call [to_mutable] to edit these files.
    pub fn load(path: &str) -> Result<Self, DAFError> {
        let bytes = match std::fs::read(path) {
            Err(e) => {
                return Err(DAFError::IO {
                    action: format!("loading {path:?}"),
                    source: InputOutputError::IOError { kind: e.kind() },
                });
            }
            Ok(bytes) => Bytes::from(bytes),
        };

        Self::parse(bytes)
    }

    /// Load a DAF if the file's CRC32 matches the expected value.
    pub fn load_with_check(path: &str, expected: u32) -> Result<Self, DAFError> {
        let bytes = match std::fs::read(path) {
            Err(e) => {
                return Err(DAFError::IO {
                    action: format!("loading {path:?}"),
                    source: InputOutputError::IOError { kind: e.kind() },
                });
            }
            Ok(bytes) => Bytes::from(bytes),
        };

        Self::check_then_parse(bytes, expected)
    }
    /// Parse the provided static byte array as a SPICE Double Array File
    pub fn from_static(bytes: &'static [u8]) -> Result<Self, DAFError> {
        Self::parse(Bytes::from_static(bytes))
    }

    /// Copies the underlying bytes of this DAF into a MutDAF, enabling modification of the DAF.
    pub fn to_mutable(self) -> MutDAF<R> {
        let mut bytes = BytesMut::with_capacity(0);
        bytes.extend_from_slice(&self.bytes);
        MutDAF {
            bytes,
            file_record: self.file_record,
            crc32: self.crc32,
            index: self.index,
            index_complete: false,
        }
    }
}

impl<R: NAIFSummaryRecord> Hash for DAF<R> {
    /// Hash will only hash the bytes, nothing else (since these are derived from the bytes anyway).
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

pub struct DafBlockIterator<'a, R: NAIFSummaryRecord, B: MutKind> {
    daf: &'a GenericDAF<R, B>,
    next_idx: Option<usize>,
}

impl<'a, R: NAIFSummaryRecord, B: MutKind> Iterator for DafBlockIterator<'a, R, B> {
    // Yields the slice of summaries for the current block
    type Item = Result<&'a [R], DAFError>;

    fn next(&mut self) -> Option<Self::Item> {
        // 1. If we have no next index (and it's not the start), we are done.
        //    (We treat "None" as "Start" initially, so we need a flag or
        //     just rely on the 0 check inside daf_summary if we initialize next_idx correctly).

        // Let's assume initialized with None means "Start".
        // But inside iteration, if we hit 0, we set next_idx to a sentinel (e.g. 0) or handle Option.

        // Simpler logic: The iterator state holds the *current* index to read.
        // If it is 0, we stop.
        let curr = self.next_idx?;

        // 2. Read the header to get the *next* pointer
        // We use your existing daf_summary which handles the None -> First logic
        let summary = match self.daf.daf_summary(Some(curr)) {
            Ok(s) => s,
            Err(e) => {
                self.next_idx = None; // Stop iteration on error
                error!("DAF found to be corrupted when iterating through summary blocks: {e}");
                return Some(Err(e));
            }
        };

        // 3. Read the data
        let data = self.daf.data_summaries(Some(curr));

        // 4. Update state for the NEXT iteration
        if summary.is_final_record() || summary.is_corrupt() {
            self.next_idx = None;
        } else {
            self.next_idx = Some(summary.next_record());
        }

        // 5. Return the data we found
        Some(data)
    }
}

#[cfg(test)]
mod daf_ut {
    use hifitime::Epoch;

    use crate::{
        errors::{DecodingError, IntegrityError},
        naif::daf::{DAFError, datatypes::HermiteSetType13},
        prelude::SPK,
    };

    #[test]
    fn crc32_errors() {
        let mut traj = SPK::load("../data/gmat-hermite.bsp").unwrap();
        let nominal_crc = traj.crc32();

        assert_eq!(
            SPK::load_with_check("../data/gmat-hermite.bsp", nominal_crc + 1),
            Err(DAFError::DAFIntegrity {
                source: IntegrityError::ChecksumInvalid {
                    expected: Some(nominal_crc + 1),
                    computed: nominal_crc
                },
            })
        );

        // Change the checksum of the traj and check that scrub fails
        traj.set_crc32();
        *traj.crc32.as_mut().unwrap() = nominal_crc + 1;
        assert_eq!(
            traj.scrub(),
            Err(IntegrityError::ChecksumInvalid {
                expected: Some(nominal_crc + 1),
                computed: nominal_crc
            })
        );
    }

    #[test]
    fn summary_from_name() {
        let epoch = Epoch::now().unwrap();
        let traj = SPK::load("../data/gmat-hermite.bsp").unwrap();

        assert_eq!(
            traj.summary_from_name_at_epoch("name", epoch),
            Err(DAFError::NameError {
                kind: "SPKSummaryRecord",
                name: "name".to_string()
            })
        );

        // SPK_SEGMENT

        assert_eq!(
            traj.summary_from_name_at_epoch("SPK_SEGMENT", epoch),
            Err(DAFError::SummaryNameAtEpochError {
                kind: "SPKSummaryRecord",
                name: "SPK_SEGMENT".to_string(),
                epoch
            })
        );

        if traj.nth_data::<HermiteSetType13>(None, 0).unwrap()
            != traj.data_from_name("SPK_SEGMENT").unwrap()
        {
            // We cannot user assert_eq! because the NAIF Data Set do not (and should not) impl Debug
            // These data sets are the full record!
            panic!("nth data test failed");
        }
    }

    #[test]
    fn load_big_endian() {
        let daf = SPK::load("../data/gmat-hermite-big-endian.bsp").unwrap();
        assert!(
            daf.data_from_name::<HermiteSetType13>("SPK_SEGMENT")
                .is_ok()
        );
    }

    #[test]
    fn gh282_foreign_file_crc32() {
        use crate::naif::{BPC, Endian, daf::convert_daf_endianness};

        let native = BPC::load("../data/earth_2025_250826_2125_predict.bpc").unwrap();
        for order in [Endian::Little, Endian::Big] {
            let bytes = bytes::Bytes::from(convert_daf_endianness(&native.bytes, order).unwrap());
            let file_crc = crc32fast::hash(&bytes);
            if order != Endian::u64_native() {
                assert!(matches!(
                    BPC::check_then_parse(bytes.clone(), native.crc32()),
                    Err(DAFError::DAFIntegrity {
                        source: IntegrityError::ChecksumInvalid { .. }
                    })
                ));
            }
            let checked = BPC::check_then_parse(bytes, file_crc).unwrap();
            assert!(checked.bytes == native.bytes);
            checked.scrub().unwrap();

            let mut changed = checked.to_mutable();
            changed.bytes[0] ^= 1;
            assert!(changed.scrub().is_err());
        }
    }

    #[test]
    fn reject_invalid_daf_layouts() {
        use crate::naif::{Endian, daf::convert_daf_endianness};
        use zerocopy::IntoBytes;

        let spk = SPK::load("../data/gmat-hermite.bsp").unwrap();
        let first = f64::from(spk.file_record.forward);
        let summary = (spk.file_record.fwrd_idx() - 1) * super::RCRD_LEN;
        let wrong_last = spk.file_record.backward + 1;
        let start = summary + 56; // First segment's start address.
        assert!(convert_daf_endianness(&spk.bytes[..512], Endian::Big).is_err());

        // Change one field at a time in an otherwise valid SPK.
        for (offset, value) in [
            (8, 3u32.as_bytes()),              // Wrong number of doubles
            (76, 0u32.as_bytes()),             // Missing first summary
            (80, wrong_last.as_bytes()),       // Wrong last summary
            (summary, first.as_bytes()),       // Circular chain
            (summary + 8, first.as_bytes()),   // Previous record on the first summary
            (summary + 16, 0.5f64.as_bytes()), // Fractional count
            (start, 0u32.as_bytes()),          // Addresses begin at one
            (start, 1u32.as_bytes()),          // Overlaps the file record
        ] {
            let mut bytes = spk.bytes.to_vec();
            bytes[offset..offset + value.len()].copy_from_slice(value);
            assert!(
                convert_daf_endianness(&bytes, Endian::Big).is_err(),
                "offset {offset}"
            );
        }
    }

    #[test]
    fn zero_summary_size_name_lookup() {
        use crate::naif::daf::FileRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 2;
        file_record.nd = 0;
        file_record.ni = 0;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024 * 3, 0);

        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        // Before the guard in num_entries this divided 1024 by zero and panicked.
        // HermiteSetType13 does not implement Debug, so we cannot assert_eq the result.
        match daf.data_from_name::<crate::naif::daf::datatypes::HermiteSetType13>("anything") {
            Err(DAFError::NameError { name, .. }) => assert_eq!(name, "anything"),
            Ok(_) => panic!("unexpected data for a zero summary-size record"),
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn name_entry_past_last_summary() {
        use crate::naif::daf::FileRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        // An nd of 1 and an ni of 2 declare a two-word summary, so the name record is walked
        // as 64 entries of 16 bytes while the summary record still only holds 25 SPK summaries.
        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 2;
        file_record.nd = 1;
        file_record.ni = 2;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(3 * super::RCRD_LEN, 0);

        // Name record (record 3), with the queried name planted at entry 30.
        let name_rcrd = 2 * super::RCRD_LEN;
        bytes[name_rcrd..name_rcrd + super::RCRD_LEN].fill(b' ');
        bytes[name_rcrd + 30 * 16..name_rcrd + 30 * 16 + 4].copy_from_slice(b"BOOM");

        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        // Before the guard this indexed the 25 summaries with entry 30 and panicked.
        match daf.summary_from_name("BOOM") {
            Err(DAFError::InvalidIndex { idx, .. }) => assert_eq!(idx, 30),
            Ok(_) => panic!("unexpected summary for a name past the last one"),
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn oversized_summary_size_describe() {
        use crate::naif::daf::FileRecord;
        use crate::naif::daf::summary_record::SummaryRecord;
        use crate::naif::pretty_print::NAIFPrettyPrint;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        let craft = |nd: u32, ni: u32| {
            let mut file_record = FileRecord::spk("TEST");
            file_record.forward = 2;
            file_record.nd = nd;
            file_record.ni = ni;

            let mut bytes = Vec::new();
            bytes.extend_from_slice(file_record.as_bytes());
            bytes.resize(1024, 0);

            // Summary record (record 2): one non-empty summary, so describe emits a row for it.
            let summary_header = SummaryRecord {
                next_record: 0.0,
                prev_record: 0.0,
                num_summaries: 1.0,
            };
            let summary = SPKSummaryRecord {
                data_type_i: 13,
                start_idx: 1,
                end_idx: 5,
                ..Default::default()
            };

            bytes.extend_from_slice(summary_header.as_bytes());
            bytes.extend_from_slice(summary.as_bytes());
            bytes.resize(1024 * 3, 0);
            bytes
        };

        // The number of summaries is derived from the size of the summary record, but the name of
        // each one is looked up with the file record's own summary size: an `nd` that makes an
        // entry larger than the 1024 byte name record used to slice past it.
        let bytes = craft(200, 6);
        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        assert!(daf.describe().contains("MALFORMED NAME"));

        // An `nd` of u32::MAX used to overflow the addition in summary_size itself.
        let bytes = craft(u32::MAX, 6);
        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        assert!(daf.describe().contains("MALFORMED NAME"));

        // A zero summary size makes every entry zero bytes wide, so any index would otherwise
        // resolve to an empty range and be reported as a valid, blank name.
        let bytes = craft(0, 0);
        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        assert!(daf.describe().contains("MALFORMED NAME"));
    }

    #[test]
    fn zero_forward_pointer() {
        use crate::naif::daf::FileRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        let mut file_record = FileRecord::spk("TEST");
        // A zero forward pointer is malformed: it is a 1-based record index.
        file_record.forward = 0;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024 * 3, 0);

        // Before the guard in daf_summary/data_summaries this subtraction
        // underflowed and panicked while building the index during parse.
        match super::DAF::<SPKSummaryRecord>::parse(bytes.into()) {
            Err(DAFError::DecodingSummary { .. }) => {}
            Ok(_) => panic!("unexpected success for a zero forward pointer"),
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn oversized_next_record_pointer() {
        use crate::naif::daf::FileRecord;
        use crate::naif::daf::summary_record::SummaryRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        // Summary record (record 2): the next-record pointer is a huge integer-valued f64, so
        // it passes is_corrupt (round(x) == x) and is not the final record, and the parse loop
        // follows it into data_summaries. Multiplying (next_record - 1) by the record length
        // used to overflow usize and panic while building the index during parse.
        let summary_header = SummaryRecord {
            next_record: 1e17,
            prev_record: 0.0,
            num_summaries: 1.0,
        };
        let summary = SPKSummaryRecord {
            data_type_i: 13,
            start_idx: 1,
            end_idx: 5,
            ..Default::default()
        };

        let mut summary_record = Vec::new();
        summary_record.extend_from_slice(summary_header.as_bytes());
        summary_record.extend_from_slice(summary.as_bytes());
        summary_record.resize(1024, 0);
        bytes.extend(summary_record);
        bytes.extend(vec![0u8; 1024]);

        match super::DAF::<SPKSummaryRecord>::parse(bytes.into()) {
            Err(DAFError::DecodingSummary { .. }) => {}
            Ok(_) => panic!("unexpected success for an oversized next-record pointer"),
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn next_record_pointer_at_last_record_offset() {
        use crate::naif::daf::FileRecord;
        use crate::naif::daf::summary_record::SummaryRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        // A next-record pointer of 2^54 is an exact f64 integer, and (2^54 - 1) * RCRD_LEN is the
        // last record offset that still fits in a usize, so the checked multiply accepts it and
        // the end of the record range is what overflows.
        let pointer = (1_u64 << 54) as f64;
        let summary_header = SummaryRecord {
            next_record: pointer,
            prev_record: 0.0,
            num_summaries: 1.0,
        };
        let summary = SPKSummaryRecord {
            data_type_i: 13,
            start_idx: 1,
            end_idx: 5,
            ..Default::default()
        };

        let mut summary_record = Vec::new();
        summary_record.extend_from_slice(summary_header.as_bytes());
        summary_record.extend_from_slice(summary.as_bytes());
        summary_record.resize(1024, 0);
        bytes.extend(summary_record);
        bytes.extend(vec![0u8; 1024]);

        let mut valid = bytes.clone();

        match super::DAF::<SPKSummaryRecord>::parse(bytes.into()) {
            Err(DAFError::DecodingSummary { .. }) => {}
            Ok(_) => panic!("unexpected success for an oversized next-record pointer"),
            Err(e) => panic!("unexpected error: {e}"),
        }

        // daf_summary takes the same pointer when walking the chain.
        valid[1024..1032].copy_from_slice(0.0_f64.as_bytes());
        let daf = super::DAF::<SPKSummaryRecord>::parse(valid.into()).unwrap();
        assert!(matches!(
            daf.daf_summary(Some(1 << 54)),
            Err(DAFError::DecodingSummary { .. })
        ));
    }

    #[test]
    fn cyclic_summary_chain() {
        use crate::naif::daf::FileRecord;
        use crate::naif::daf::summary_record::SummaryRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        // Summary record 2 points back to itself. Before the visited-record guard, parsing this
        // chain repeatedly extended the in-memory index until the process exhausted its memory.
        let summary_header = SummaryRecord {
            next_record: 2.0,
            prev_record: 0.0,
            num_summaries: 1.0,
        };
        let summary = SPKSummaryRecord {
            data_type_i: 13,
            start_idx: 1,
            end_idx: 5,
            ..Default::default()
        };

        let mut summary_record = Vec::new();
        summary_record.extend_from_slice(summary_header.as_bytes());
        summary_record.extend_from_slice(summary.as_bytes());
        summary_record.resize(1024, 0);
        bytes.extend(summary_record);

        // Name record (record 3).
        bytes.extend(vec![0u8; 1024]);

        match super::DAF::<SPKSummaryRecord>::parse(bytes.into()) {
            Err(DAFError::DecodingSummary {
                source:
                    DecodingError::Integrity {
                        source:
                            IntegrityError::InvalidValue {
                                variable, value, ..
                            },
                    },
                ..
            }) => {
                assert_eq!(variable, "summary record index");
                assert_eq!(value, 2.0);
            }
            Ok(_) => panic!("unexpected success for a cyclic summary chain"),
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn zero_start_index_nth_data() {
        use crate::naif::daf::FileRecord;
        use crate::naif::daf::summary_record::SummaryRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        // Summary record (record 2): one summary whose start index is a malformed 0.
        let summary_header = SummaryRecord {
            next_record: 0.0,
            prev_record: 0.0,
            num_summaries: 1.0,
        };
        let summary = SPKSummaryRecord {
            data_type_i: 13,
            start_idx: 0,
            end_idx: 5,
            ..Default::default()
        };

        let mut summary_record = Vec::new();
        summary_record.extend_from_slice(summary_header.as_bytes());
        summary_record.extend_from_slice(summary.as_bytes());
        summary_record.resize(1024, 0);
        bytes.extend(summary_record);

        // Name record (record 3).
        bytes.extend(vec![0u8; 1024]);

        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
        // Before the guard this subtracted 1 from a zero start index and panicked.
        match daf.nth_data::<crate::naif::daf::datatypes::HermiteSetType13>(None, 0) {
            Err(DAFError::DecodingData { .. }) => {}
            Ok(_) => panic!("unexpected success for a zero start index"),
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn test_comments_allocation_and_range() {
        use crate::naif::daf::FileRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        // Construct a DAF file in memory
        // Record 1: File Record
        // Record 2: Comment "Hello World"
        // Record 3: Summary Record (should not be read as comment)

        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 3; // Summary starts at Record 3
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        // Record 2: Comment
        let comment = "Hello World";
        let mut comment_record = vec![0u8; 1024];
        comment_record[..comment.len()].copy_from_slice(comment.as_bytes());
        bytes.extend(comment_record);

        // Record 3: Summary (simulate with some data that looks like text to confuse it, or binary)
        // "BADBEEF"
        let mut summary_record = vec![0u8; 1024];
        let fake_summary = "SHOULD_NOT_SEE_THIS";
        summary_record[..fake_summary.len()].copy_from_slice(fake_summary.as_bytes());
        bytes.extend(summary_record);

        // Add Name Record (Rec 4) just in case
        bytes.extend(vec![0u8; 1024]);

        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();

        let comments = daf.comments().unwrap();

        if let Some(c) = comments {
            assert_eq!(
                c, "Hello World",
                "Comments included summary record content!"
            );
        } else {
            panic!("No comments found!");
        }
    }

    #[test]
    fn persist_rejects_malformed_forward_pointer() {
        use crate::naif::daf::FileRecord;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use zerocopy::IntoBytes;

        // A forward pointer of 1 places the first summary record on top of the file record.
        // Such a file still parses, but persist() padded the file record up to that record
        // with (fwrd_idx - 1) * RCRD_LEN - file_record_len, which underflows for any forward
        // pointer below 2 and used to panic (or request a usize::MAX allocation in release).
        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 1;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);
        bytes.extend(vec![0u8; 1024 * 3]);

        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();

        let tmp = std::env::temp_dir().join("anise_persist_bad_forward.bsp");
        match daf.persist(&tmp) {
            Err(DAFError::DecodingSummary { .. }) => {}
            Ok(_) => panic!("unexpected success for a forward pointer below 2"),
            Err(e) => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn fractional_next_record_pointer_terminates_walkers() {
        use crate::naif::daf::FileRecord;
        use crate::naif::daf::summary_record::SummaryRecord;
        use crate::naif::pretty_print::NAIFPrettyPrint;
        use crate::naif::spk::summary::SPKSummaryRecord;
        use std::sync::mpsc;
        use std::time::Duration;
        use zerocopy::IntoBytes;

        let mut file_record = FileRecord::spk("TEST");
        file_record.forward = 2;
        file_record.nd = 2;
        file_record.ni = 6;

        let mut bytes = Vec::new();
        bytes.extend_from_slice(file_record.as_bytes());
        bytes.resize(1024, 0);

        // A fractional next-record pointer is flagged by is_corrupt(), so parse() stops walking
        // the chain there and accepts the file. The other walkers only checked is_final_record()
        // and truncated the pointer to 2, which is this very record, so they followed it forever.
        let summary_header = SummaryRecord {
            next_record: 2.5,
            prev_record: 0.0,
            num_summaries: 1.0,
        };
        let summary = SPKSummaryRecord {
            data_type_i: 13,
            start_idx: 1,
            end_idx: 5,
            ..Default::default()
        };

        let mut summary_record = Vec::new();
        summary_record.extend_from_slice(summary_header.as_bytes());
        summary_record.extend_from_slice(summary.as_bytes());
        summary_record.resize(1024, 0);
        bytes.extend(summary_record);

        // Name record (record 3).
        bytes.extend(vec![0u8; 1024]);

        let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.clone().into()).unwrap();

        // The chain holds a single block, so the iterator must stop after it.
        assert_eq!(daf.iter_summary_blocks().take(4).count(), 1);

        // The lookups used to spin forever, so run them on a thread with a deadline.
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let daf = super::DAF::<SPKSummaryRecord>::parse(bytes.into()).unwrap();
            let by_id = daf.summary_from_id(123).is_err();
            let by_name = daf.summary_from_name("nope").is_err();
            let by_epoch = daf.summary_from_id_at_epoch(123, 0.0).is_err();
            let data = daf.data_from_name::<HermiteSetType13>("nope").is_err();
            let described = !daf.describe().is_empty();
            let _ = tx.send(by_id && by_name && by_epoch && data && described);
        });
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(all_returned) => assert!(all_returned),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                panic!("summary chain walkers did not terminate")
            }
            Err(e) => panic!("{e}"),
        }
    }
}
