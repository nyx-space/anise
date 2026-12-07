# IEEE DAF byte order

SPK and binary PCK files marked `LTL-IEEE` or `BIG-IEEE` can be loaded directly,
independently of the host byte order. ANISE normalizes foreign files once at
load time, then uses its existing borrowed native summaries and numerical
readers. The public in-memory `bytes` are therefore in native order.

To convert a file explicitly:

```sh
anise-cli convert-daf input.bsp output.bsp big
anise-cli convert-daf output.bsp roundtrip.bsp little
```

The output path must not already exist. Conversion validates the container
before creating the output file. It preserves character records, comments,
names, FTP markers, padding and unused bytes, reversing numeric words only.
The converter operates on IEEE bit patterns, preserving signed zero and NaN
payload bits without interpreting the numerical payload.

Rust callers can use `anise::naif::daf::convert_daf_endianness` with either
`Endian::Little` or `Endian::Big`. It validates both summary dimensions, the
linked summary/name records, array bounds and non-overlap. It supports ND=2,
NI=6 for SPK and ND=2, NI=5 for binary PCK. Other architectures and non-IEEE
binary formats are outside this interface. Container validation does not
establish that every segment's numerical contents are physically meaningful.

`check_then_parse` verifies the caller's checksum against the original input
bytes before any conversion. Native inputs reuse this checksum and their original
buffer; only foreign inputs require a second checksum. Subsequent `scrub()` checks the normalized
in-memory representation. Use `convert_daf_endianness` on the original bytes
when byte-for-byte file round trips are required.

Layout reference: [NAIF DAF Required Reading](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/daf.html).
