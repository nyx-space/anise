use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use hifitime::Epoch;

#[derive(Parser, Debug)]
#[clap(name="ANISE", author="Rabotin, Nyx Space <https://nyxspace.com>", version, about, long_about = None)]
pub struct CliArgs {
    #[clap(subcommand)]
    pub action: Actions,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Subcommand)]
pub enum Actions {
    /// Convert a DAF/SPK or binary PCK to the selected IEEE byte order.
    ConvertDaf {
        input: PathBuf,
        /// A new output file (existing files are never overwritten).
        output: PathBuf,
        #[arg(value_enum)]
        endianness: ByteOrder,
    },
    /// Checks the integrity of the file
    Check {
        /// Path to ANISE file
        file: PathBuf,
        /// CRC32 checksum of the input file
        crc32_checksum: u32,
    },
    /// Inspects what's in an ANISE file (and also checks the integrity)
    Inspect {
        /// Path to ANISE or NAIF file
        file: PathBuf,
    },
    /// Convert the provided KPL files into ANISE datasets
    ConvertTpc {
        /// Path to the KPL PCK/TPC file (e.g. pck00011.tpc)
        pckfile: PathBuf,
        /// Path to the KPL gravity data TPC file (e.g. gm_de440.tpc)
        gmfile: PathBuf,
        /// Output ANISE binary file
        outfile: PathBuf,
        /// Use IERS Earth GM from Tech Note 36
        #[arg(long)]
        use_iers_earth_gm: bool,
        #[arg(long)]
        provenance: Option<String>,
    },
    /// Convert the provided Frame Kernel into an ANISE dataset
    ConvertFk {
        /// Path to the FK (e.g. moon_de440_250416.tf)
        fkfile: PathBuf,
        /// Output ANISE binary file
        outfile: PathBuf,
    },
    /// Truncate the segment of the provided ID of the input NAIF DAF file to the provided start and end epochs
    /// Limitation: this may not work correctly if there are several segments with the same ID.
    /// Only works with Chebyshev Type 2 data types (i.e. planetary ephemerides).
    TruncDAFById(TruncateById),
    /// Remove the segment of the provided ID of the input NAIF DAF file.
    /// Limitation: this may not work correctly if there are several segments with the same ID.
    RmDAFById(RmById),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum ByteOrder {
    Little,
    Big,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Args)]
pub(crate) struct RmById {
    /// Input DAF file, SPK or BPC
    pub input: PathBuf,
    /// Output DAF file path
    pub output: PathBuf,
    /// ID of the segment to truncate
    pub id: i32,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Args)]
pub(crate) struct TruncateById {
    /// Input DAF file, SPK or BPC
    pub input: PathBuf,
    /// Output DAF file path
    pub output: PathBuf,
    /// ID of the segment to truncate
    pub id: i32,
    /// New start epoch of the segment
    pub start: Option<Epoch>,
    /// New end epoch of the segment
    pub end: Option<Epoch>,
}
