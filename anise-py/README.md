# ANISE (Attitude, Navigation, Instrument, Spacecraft, Ephemeris)

ANISE is a modern rewrite of the core functionalities of the NAIF SPICE toolkit with enhanced features and ease of use, leveraging Rust's safety and speed.

## Introduction

In the realm of space exploration, navigation, and astrophysics, precise and efficient computation of spacecraft position, orientation, and time is critical. ANISE, standing for "Attitude, Navigation, Instrument, Spacecraft, Ephemeris," offers a Rust-native approach to these challenges. This toolkit provides a suite of functionalities including but not limited to:

  + **Universal Loading**: Seamlessly load SPK, BPC, PCK, FK, TPC, and the new **LKA** (Location Kernel Anise) files.
  + **Rigid Body Physics**: High-precision translations, rotations, and their combination (rigid body transformations).
  + **Parallel Querying**: Query SPICE files in parallel at incredible speeds (~ 125,000 queries per second) using the `many` keyword.
  + **Declarative Analysis**: Build complex mathematical vector and scalar expressions (e.g., angles, projections, orbital elements) and evaluate them efficiently over time series.
  + **Event Finding**: High-precision search for eclipses, AOS/LOS, and orbital events (periapsis/apoapsis).
  + **Hifitime Integration**: Comprehensive time system conversions using the `hifitime` library (TT, TAI, ET, TDB, UTC, GPS, etc.).
  + **CCSDS OEM**: ANISE supports reading, writing, and interpolating CCSDS OEM files, including their covariance, in the inertial, RIC, RCN, and VNC frames.

ANISE stands validated against the traditional SPICE toolkit, ensuring accuracy and reliability, with translations achieving machine precision (2e-16) and rotations presenting minimal error.

## Why ANISE?

A quick comparison with the traditional CSPICE toolkit:

| Feature | CSPICE (Toolkit) | ANISE |
| :--- | :--- | :--- |
| **Thread Safety** | No (Global state/locks) | **Guaranteed (Rust ownership)** |
| **Performance** | Single-threaded | **Parallel (`many` queries)** |
| **Math Validation** | Runtime errors | **Type-safe Frame checks** |
| **API Style** | Procedural (Integer IDs) | **Object-Oriented / Pythonic** |
| **Serialization** | None | **S-Expressions (Cloud Native)** |

ANISE supports many SPICE kernels. Binary kernels are supported as-is, while text kernels must be transformed into their ANISE equivalent (usually `.pca`, `.epa`, or `.lka` files).

| Kernel Type | Supported | Note |
| :--- | :---: | :--- |
| **BSP / SPK** | ✅ | Supported as-is |
| **BPC** | ✅ | Supported as-is |
| **TK (Text)** | 🔄 | Supported after transformation |
| **LSK** | 🔄 | Supported after transformation |
| **GM** | 🔄 | Supported after transformation |
| **CK** | ❌ | Yet to be supported |
| **SCLK** | ❌ | Yet to be supported |
| **DSK** | ❌ | Yet to be supported |
| **IK / EK** | ❌ | Yet to be supported |

### Supported SPK Types

For more details on SPK types, refer to the [NAIF SPK Required Reading](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/spk.html). The following table summarizes the types supported by ANISE.

| SPK Type | Interpolation | NAIF SPICE | ANISE | Typically used in |
| :--- | :--- | :---: | :---: | :--- |
| **Type 1** | Modified Differences | ✅ | ✅ | NASA internal trajectory tools (e.g. DPTRAJ) |
| **Type 2** | Chebyshev Triplet | ✅ | ✅ | Planetary ephemerides (e.g., JPL DE series) |
| **Type 3** | Chebyshev Sextuplet | ✅ | ✅ | Planetary ephemerides (e.g., JPL DE series) |
| **Type 5** | Discrete states | ✅ | ❌ | Two-body propagation |
| **Type 8** | Lagrange (Equal Step) | ✅ | 🧪 | Uncommon spacecraft trajectories from numerical integration |
| **Type 9** | Lagrange (Unequal Step) | ✅ | ✅ | Spacecraft trajectories from numerical integration |
| **Type 10** | Space Command TLE | ✅ | ❌ | Please don't use TLEs, a punch-card format (no joke) |
| **Type 12** | Hermite (Equal Step) | ✅ | 🧪 | Uncommon spacecraft trajectories from numerical integration |
| **Type 13** | Hermite (Unequal Step) | ✅ | ✅ | Spacecraft trajectories from numerical integration |
| **Type 14** | Chebyshev Sextuplet (Unequal Step) | ✅ | ❌ | Never seen in the wild, probably good for slow-moving objects |
| **Type 15** | Precessing Conic Propagation | ✅ | ❌ | Precessing conic elements |
| **Type 17** | Equinoctial Elements | ✅ | ❌ | [NAIF docs](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/spk.html#Type%2017:%20Equinoctial%20Elements) |
| **Type 18** | ESOC/DDID Hermite/Lagrange Interpolation | ✅ | ❌ | [NAIF docs](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/spk.html#Type%2018:%20ESOC/DDID%20Hermite/Lagrange%20Interpolation) |
| **Type 19** | ESOC/DDID Piecewise Interpolation | ✅ | ❌ | [NAIF docs](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/spk.html#Type%2019:%20ESOC/DDID%20Piecewise%20Interpolation) |
| **Type 20** | Chebyshev Triplet (velocity only) | ✅ | ❌ | [NAIF docs](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/spk.html#Type%2020:%20Chebyshev%20velocity%20only) |
| **Type 21** | Extended Modified Difference Arrays | ✅ | ✅ | [NAIF docs](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/spk.html#Type%2021:%20Extended%20Modified%20Difference%20Arrays) |


_Note:_ 🧪 means the SPK type is supported but no public SPK of that type could be found to validate the implementation. Please provide one if you have one!

## Features

  + **High Precision**: Matches SPICE to machine precision in translations and minimal errors in rotations.
  + **Analysis Engine**: A new declarative system to define engineering reports and events using S-Expressions, separating the *definition* of a calculation from its *execution*.
      + *Cloud Native*: S-Expressions are serializable, allowing you to define complex queries on a client and execute them safely on remote workers without arbitrary code execution risks.
  + **Ground Station Management**: First-class support for `Location` objects, terrain masks, and visibility calculations.
  + **Rust Efficiency**: Harnesses the speed and safety of Rust for space computations.
  + **Multi-threaded**: ANISE is designed for modern hardware. Forget about mutexes and race conditions; ANISE *guarantees* thread safety.
  + **Frame Safety**: ANISE checks that all frame translations or rotations are physically valid before performing any computation.

## Architecture

```mermaid
graph TD
    Kernels[SPK / BPC / PCK / LKA Files] -->|Load| Almanac
    Almanac -->|Provide| Frames[Frame System]
    Almanac -->|Query| Ephemeris
    User -->|Define| Spec[Analysis Spec / Events]
    Spec -->|Evaluate| Almanac
    Almanac -->|Result| Report[Pandas/Polars DataFrame / Events]
```

## Tutorials

The tutorials are designed for flight dynamics and astrodynamics engineers using Python and progress from core ephemeris queries to mission-ready analysis, covariance interpolation, and instrument pointing:

- [01 - Ephemerides, Time Scales, and High-Speed Queries](./tutorials/Tutorial%2001%20-%20Ephemerides,%20Time%20Scales,%20and%20High-Speed%20Queries.ipynb) — `Almanac`, `Epoch`/`Duration`/`TimeSeries`, aberration modes, parallel `state_of_many`, and side-by-side DE421 vs DE440s comparison.
- [02 - Reproducible Kernel Management with MetaAlmanac](./tutorials/Tutorial%2002%20-%20Reproducible%20Kernel%20Management%20with%20MetaAlmanac.ipynb) — OPS reproducibility with `MetaAlmanac.latest()`, checksummed Dhall manifests, and in-place `spk_swap` hot-swapping.
- [03 - Orbits, Orbital Elements, and Relative Motion](./tutorials/Tutorial%2003%20-%20Orbits,%20Orbital%20Elements,%20and%20Relative%20Motion.ipynb) — `Orbit` constructors, Equinoctial & Brouwer-Lyddane mean-short elements, interplanetary B-Plane targeting, and 6×6 RIC/VNC/TNW relative states with transport theorem.
- [04 - Ground Stations, Terrain Masks, and Pass Visibility](./tutorials/Tutorial%2004%20-%20Ground%20Stations,%20Terrain%20Masks,%20and%20Pass%20Visibility.ipynb) — `Location`, `TerrainMask`, `.lka` kernels, lunar farside occultation, `report_visibility_arcs`, and polar skyplots.
- [05 - Reference Frames, Custom Kernels, and High-Fidelity Rotations](./tutorials/Tutorial%2005%20-%20Reference%20Frames,%20Custom%20Kernels,%20and%20High-Fidelity%20Rotations.ipynb) — `rotate`, `DynamicFrame` (`MOD`/`TOD`/`TEME`), `ITRF93` vs `IAU_EARTH`, Lunar `MOON_PA`/`MOON_ME`, `convert_tpc`/`convert_fk`, and `.ska` spacecraft kernels.
- [06 - Lighting Geometry, Eclipses, and Solar Beta Angle](./tutorials/Tutorial%2006%20-%20Lighting%20Geometry,%20Eclipses,%20and%20Solar%20Beta%20Angle.ipynb) — Solar Beta angle seasons, parallel `solar_eclipsing_many`, 3-body `occultation`, and `sun_angle_deg` illumination cross-checks.
- [07 - Analysis Engine, Events, and Multi-Constraint Windows](./tutorials/Tutorial%2007%20-%20Analysis%20Engine,%20Events,%20and%20Multi-Constraint%20Windows.ipynb) — `ReportScalars`, custom `VectorExpr`/`OrthogonalFrame`, S-Expression serialization, sub-second `report_events`/`report_event_arcs`, and `find_arc_intersections`.
- [08 - CCSDS OEM, OPM, STK Ephemerides, and Covariance Interpolation](./tutorials/Tutorial%2008%20-%20CCSDS%20OEM,%20OPM,%20STK%20Ephemerides,%20and%20Covariance%20Interpolation.ipynb) — CCSDS OEM/OPM & Ansys STK `.e` ingestion, Log-Euclidean covariance interpolation, `sigma_for` orbital element uncertainties, and SPICE BSP export.
- [09 - Attitude, Frame-Safe Rotations, and Instrument FOV Geometry](./tutorials/Tutorial%2009%20-%20Attitude,%20Frame-Safe%20Rotations,%20and%20Instrument%20FOV%20Geometry.ipynb) — Frame-checked `DCM`/`Quaternion`, TRIAD `from_align_and_clock`, `Instrument` mounting/lever arms, continuous `fov_margin_deg`, and planetary surface `footprint` swaths.
- [10 - High-Precision Earth Orientation (ITRF93 vs ITRF2020)](./tutorials/Tutorial%2010%20-%20High-Precision%20Earth%20Orientation%20(ITRF93%20vs%20ITRF2020).ipynb) — Comparing NAIF's legacy `ITRF93` (`3000`) and Nyx Space's daily IERS `ITRF2020` (`30020`, IAU 2006/2000A CIO) Earth orientation kernels.


*Note: The tutorials can be viewed with rendered plots directly on [the GitHub repo](https://github.com/nyx-space/anise/tree/master/anise-py/tutorials).*

## Usage

ANISE is available on PyPI with pre-built wheels for Linux, macOS (Intel/Silicon), and Windows.

Start by adding anise to your project: `pip install anise`.

*Note: for the very latest usage examples, refer to the [Python tests](./tests).*

### 1. Basic Navigation & Transformations

The core of ANISE is the `Almanac`, which manages frames and ephemerides.

```python
from anise import Almanac
from anise.astro import Orbit
from anise.constants import Frames
from anise.time import Epoch
from pathlib import Path

# Load your kernels (BSP, PCK, etc.)
# Note: Almanac functions are immutable; they return a NEW Almanac instance.
# ANISE recommends `pck11_earth_iers_tt.pca` (PCK11 with IERS Tech Note 36 TT-compatible Earth GM),
# and `moon_fk_de440_250416.epa` (from `moon_de440_250416.tf`) for lunar work.
# Both are fetched automatically by `MetaAlmanac.latest()` from https://public-data.nyxspace.com/kernels/anise/1.0.0/.
data_path = Path("../data")
almanac = Almanac(str(data_path.joinpath("de440s.bsp")))
almanac = almanac.load(str(data_path.joinpath("pck11_earth_iers_tt.pca")))

# Access Frame properties directly
gcrf = almanac.frame_info(Frames.GCRF)
print(f"Earth GM: {gcrf.mu_km3_s2()} km³/s²")

# Define an Orbit state
epoch = Epoch("2021-10-29 12:34:56 TDB")
orig_state = Orbit.from_keplerian(
    8_191.93,   # SMA (km)
    1e-6,       # Eccentricity
    12.85,      # Inclination (deg)
    306.614,    # RAAN (deg)
    314.19,     # Arg Peri (deg)
    99.887_7,   # True Anomaly (deg)
    epoch,
    gcrf,
)

# Transform to a new frame (e.g., Earth Fixed)
# Note: Load a high-precision Earth BPC kernel to transform into Frames.EARTH_ITRF93.
state_iau_earth = almanac.transform_to(orig_state, Frames.IAU_EARTH_FRAME)

print(f"Lat: {state_iau_earth.latitude_deg():.4f} deg")
print(f"Lon: {state_iau_earth.longitude_deg():.4f} deg")
print(f"Alt: {state_iau_earth.height_km():.4f} km")
```

### 2. Analysis Engine & Event Finding

ANISE's Analysis Engine allows you to build declarative expressions for scalars and vectors. These are evaluated in parallel and can be used to generate reports or find events (like eclipses) efficiently — **500x** faster than Ansys STK.

```python
import anise.analysis as analysis
from anise import Almanac
from anise.constants import Frames
from anise.time import Epoch, TimeSeries, Unit

# Define the state we want to analyze (e.g., LRO orbiting the Moon; NAIF ID -85)
lro_state = analysis.StateSpec(
    target_id=-85,
    observer_frame=analysis.FrameSpec.Loaded(Frames.MOON_ICRS),
    ab_corr=None,
)

# 1. Define an Event: Find when nadir is in darkness (Sun angle < 90 deg) as seen by LRO
sun_set_event = analysis.Event(
    analysis.ScalarExpr.SunAngle(observer_id=-85),
    analysis.Condition.LessThan(90.0),
    Unit.Second * 0.5,
    ab_corr=None,
)

# 2. Define a Report: Calculate orbital radius and Solar Beta angle over time
report_spec = analysis.ReportScalars([
    (analysis.ScalarExpr.Norm(analysis.VectorExpr.Radius(lro_state)), "Dist (km)"),
    (analysis.ScalarExpr.BetaAngle(), "Beta (deg)"),
], lro_state)

# Load data and execute
almanac = (
    Almanac("../data/de440s.bsp")
    .load("../data/pck11_earth_iers_tt.pca")
    .load("../data/lro.bsp")
)
start = Epoch("2024-01-01 12:00:00 UTC")
end = start + Unit.Day * 1

# Find all sunset intervals
sunset_arcs = almanac.report_event_arcs(lro_state, sun_set_event, start, end)
print(f"Found {len(sunset_arcs)} sunset intervals.")

# Generate data for the report
series = TimeSeries(start, end, Unit.Minute * 10, inclusive=True)
data = almanac.report_scalars(report_spec, series)
# 'data' is a dictionary keyed by epoch strings, ready for Polars/Pandas/Matplotlib
```

### 3. Ground Stations

You can create and save Location Kernels (`.lka`) containing ground station coordinates and terrain masks.

```python
from anise.astro import Location, TerrainMask
from anise.constants import Frames

# Define a station (DSN Madrid DSS-65) with an azimuth-varying terrain mask
mask = [TerrainMask(0.0, 5.0), TerrainMask(35.0, 10.0)]  # (Azimuth deg, Min Elevation deg)
dss65 = Location(
    40.427, -4.250, 0.834,                 # Lat (deg), Lon (deg), Height (km)
    Frames.IAU_EARTH_FRAME.to_frameuid(),  # On Earth
    mask,
    terrain_mask_ignored=False,
)

# Calculate visibility
# (See Tutorial 04 and Tutorial 07 for full visibility arc and multi-constraint examples)
```

## Development

1.  Install `maturin`, e.g. via `pipx` as `pipx install maturin`
2.  Create a virtual environment: `cd anise/anise-py && python3 -m venv .venv`
3.  Jump into the virtual environment and install `patchelf` for faster builds: `pip install patchelf`, and `pytest` for the test suite: `pip install pytest`
4.  Run `maturin develop` to build the development package and install it in the virtual environment
5.  Finally, run the tests `python -m pytest`

To run the development version of ANISE in a Jupyter Notebook, install ipykernels in your virtual environment.

1.  `pip install ipykernel`
2.  Now, build the local kernel: `python -m ipykernel install --user --name=.venv`
3.  Then, start jupyter notebook: `jupyter notebook`
4.  Open the notebook, click on the top right and make sure to choose the environment you created just a few steps above.

### Generating the pyi type hints

Type hints are generated directly from the compiled Python extension via `generate_stubs.py`. The generator is strict and raises an error (rather than falling back to `Any`) if any exposed parameter, attribute, or return type is missing or unmapped.

From the `anise-py` directory with the virtual environment activated (e.g., `source .venv/bin/activate`):

1. Build and install the latest bindings:

   ```bash
   maturin develop
   ```

2. Regenerate and format all `.pyi` stub files:

   ```bash
   python generate_stubs.py anise anise/__init__.pyi --ruff
   python generate_stubs.py anise.astro anise/astro.pyi --ruff
   python generate_stubs.py anise.time anise/time.pyi --ruff
   python generate_stubs.py anise.constants anise/constants.pyi --ruff
   python generate_stubs.py anise.utils anise/utils.pyi --ruff
   python generate_stubs.py anise.rotation anise/rotation.pyi --ruff
   python generate_stubs.py anise.analysis anise/analysis.pyi --ruff
   python generate_stubs.py anise.instrument anise/instrument.pyi --ruff
   ```

3. Verify the generated stubs with `mypy`:

   ```bash
   python -m mypy anise/ --ignore-missing-imports
   ```

## Citation

If you use ANISE in your research, please cite it as follows:

```bibtex
@software{nyx_space_anise_2025,
  author = {Christopher Rabotin},
  title = {ANISE: Attitude, Navigation, Instrument, Spacecraft, Ephemeris},
  year = {2025},
  publisher = {Nyx Space},
  url = {https://github.com/nyx-space/anise}
}
```
