# `anise-eop`

CLI tool to build high-precision ITRF2020 Earth BPC kernels (orientation ID `30020`, IAU 2006/2000A CIO theory) from IERS `finals2000A.all` or IGN/IERS `eopc04` files.

## Building a BPC kernel with `.comments.toml`

```bash
curl -fsSL --retry 3 --retry-delay 5 -o eop_data/finals2000A.all "https://datacenter.iers.org/data/9/finals2000A.all" && \
cargo run --release -p anise-eop -- build \
  --input eop_data/finals2000A.all \
  --format iers \
  --output-dir dist/pck \
  --also-latest \
  --write-cmt
```

Each generated `.bpc` file is accompanied by a TOML commentary sidecar (`<stem>.comments.toml`) containing `[metadata]`, `[coverage]`, `[checksums]` (`sha256`, `crc32`, `crc32_dec`), `[source]` (with `source_sha256` and `downloaded_on`), `[notes]` (Markdown `description` covering methodology, intended usage, and limitations), and `[validation]` (out-of-sample Chebyshev fitting error and boundary continuity metrics).

## Verifying a downloaded BPC SHA-256

### One-line `sed` command (Linux / macOS with `sha256sum`)

```bash
sed -n 's/^sha256 = "\(.*\)"/\1  earth_itrf2020_latest.bpc/p' earth_itrf2020_latest.comments.toml | sha256sum -c -
```

### One-line Python command (Python 3.11+, stdlib only)

```bash
python3 -c "import tomllib, hashlib, pathlib; m=tomllib.loads(pathlib.Path('earth_itrf2020_latest.comments.toml').read_text()); h=hashlib.sha256(pathlib.Path(m['metadata']['filename']).read_bytes()).hexdigest(); assert h==m['checksums']['sha256'], (h, m['checksums']['sha256']); print('OK', h)"
```
