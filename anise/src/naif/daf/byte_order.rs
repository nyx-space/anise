//! IEEE DAF byte-order conversion. Character records and unused bytes are retained.
//! See NAIF's DAF Required Reading, "DAF Organization".

use super::{DAFError, FileRecord, NAIFRecord, RCRD_LEN};
use crate::naif::Endian;
use std::collections::HashSet;
use zerocopy::FromBytes;

fn invalid(reason: &'static str) -> DAFError {
    DAFError::ByteOrder { reason }
}

fn uint(bytes: &[u8], offset: usize, endian: Endian) -> u32 {
    let word = bytes[offset..offset + 4]
        .try_into()
        .expect("validated record");
    match endian {
        Endian::Little => u32::from_le_bytes(word),
        Endian::Big => u32::from_be_bytes(word),
    }
}

fn pointer(bytes: &[u8], offset: usize, endian: Endian, limit: usize) -> Result<usize, DAFError> {
    let word = bytes[offset..offset + 8]
        .try_into()
        .expect("validated record");
    let value = match endian {
        Endian::Little => f64::from_le_bytes(word),
        Endian::Big => f64::from_be_bytes(word),
    };
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 || value > limit as f64 {
        return Err(invalid("invalid summary control word"));
    }
    Ok(value as usize)
}

/// Return a DAF/SPK or DAF/PCK encoded in the requested IEEE byte order.
///
/// This works in either direction on either host byte order. Only numerical words
/// are reversed: comments, names, FTP markers, padding and unused bytes are kept.
/// Floating-point bit patterns, including signed zero and NaN payloads, are preserved.
/// SPK summaries require ND=2/NI=6; binary PCK summaries require ND=2/NI=5.
/// Other DAF architectures and non-IEEE encodings are not supported.
///
/// The entire summary chain and array bounds are checked before producing output.
/// This validates the DAF container, not the semantics of every SPK/PCK data type.
/// For a byte-for-byte file round trip, convert the original input bytes.
/// See the [NAIF DAF Required Reading](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/daf.html).
pub fn convert_daf_endianness(bytes: &[u8], target: Endian) -> Result<Vec<u8>, DAFError> {
    let header = bytes
        .get(..FileRecord::SIZE)
        .ok_or(invalid("truncated file record"))?;
    let record = FileRecord::read_from_bytes(header).map_err(|_| invalid("invalid file record"))?;
    let source = record.byte_order().map_err(|source| DAFError::FileRecord {
        kind: "DAF",
        source,
    })?;
    let kind = record
        .identification()
        .map_err(|source| DAFError::FileRecord {
            kind: "DAF",
            source,
        })?;
    let ni = match kind {
        "SPK" => 6,
        "PCK" => 5,
        _ => unreachable!(),
    };
    if uint(bytes, 8, source) != 2 || uint(bytes, 12, source) as usize != ni {
        return Err(invalid("unsupported summary dimensions"));
    }
    let first = uint(bytes, 76, source) as usize;
    let last = uint(bytes, 80, source) as usize;
    let free = uint(bytes, 84, source) as usize;
    let records = bytes.len() / RCRD_LEN;
    if first < 2
        || first >= records
        || last < first
        || last >= records
        || free == 0
        || free > bytes.len() / 8 + 1
    {
        return Err(invalid("invalid file record pointers"));
    }

    let summary_size = 8 * (2 + ni.div_ceil(2));
    let mut summaries = Vec::new();
    let mut arrays = Vec::new();
    let mut metadata = vec![(0, (first - 1) * RCRD_LEN)];
    let mut visited = HashSet::new();
    let mut current = first;
    let mut previous = 0;
    loop {
        if current < first || current >= records || !visited.insert(current) {
            return Err(invalid("invalid or cyclic summary chain"));
        }
        let start = (current - 1) * RCRD_LEN;
        // The name record immediately follows its summary record.
        let end = start + 2 * RCRD_LEN;
        if end > bytes.len() {
            return Err(invalid("truncated summary/name pair"));
        }
        metadata.push((start, end));
        let next = pointer(bytes, start, source, records)?;
        let prev = pointer(bytes, start + 8, source, records)?;
        let count = pointer(bytes, start + 16, source, (RCRD_LEN - 24) / summary_size)?;
        if prev != previous {
            return Err(invalid("inconsistent previous-summary pointer"));
        }
        summaries.push((start, count));
        for index in 0..count {
            let descriptor = start + 24 + index * summary_size;
            let ints = descriptor + 16;
            let first_word = uint(bytes, ints + (ni - 2) * 4, source) as usize;
            let last_word = uint(bytes, ints + (ni - 1) * 4, source) as usize;
            if first_word == 0 || last_word < first_word || last_word >= free {
                return Err(invalid("invalid array address bounds"));
            }
            // last_word < free <= file length in words + 1 proves these products fit.
            let array_start = (first_word - 1) * 8;
            let array_end = last_word * 8;
            if array_end > bytes.len() {
                return Err(invalid("array extends beyond the file"));
            }
            arrays.push((array_start, array_end));
        }
        if next == 0 {
            if current != last {
                return Err(invalid("inconsistent last-summary pointer"));
            }
            break;
        }
        previous = current;
        current = next;
    }
    // A word must never be reversed twice, or interpreted as both text and data.
    let mut regions = metadata;
    regions.extend(arrays.iter().copied());
    regions.sort_unstable();
    if regions.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err(invalid("overlapping data or summary/name records"));
    }

    let mut output = bytes.to_vec();
    if source == target {
        return Ok(output);
    }
    for offset in [8, 12, 76, 80, 84] {
        output[offset..offset + 4].reverse();
    }
    output[88..96].copy_from_slice(match target {
        Endian::Little => b"LTL-IEEE",
        Endian::Big => b"BIG-IEEE",
    });
    for (start, count) in summaries {
        for word in output[start..start + 24].as_chunks_mut::<8>().0 {
            word.reverse();
        }
        for index in 0..count {
            let descriptor = start + 24 + index * summary_size;
            for word in output[descriptor..descriptor + 16].as_chunks_mut::<8>().0 {
                word.reverse();
            }
            for word in output[descriptor + 16..descriptor + 16 + ni * 4]
                .as_chunks_mut::<4>()
                .0
            {
                word.reverse();
            }
        }
    }
    for (start, end) in arrays {
        for word in output[start..end].as_chunks_mut::<8>().0 {
            word.reverse();
        }
    }
    Ok(output)
}
