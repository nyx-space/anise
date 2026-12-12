from __future__ import annotations
from anise import Almanac
from anise import analysis
from anise import rotation
from anise import time
import numpy
import time
import typing

@typing.final
class AzElRange:
    """A structure that stores the result of Azimuth, Elevation, Range, Range rate calculation."""

    azimuth_deg: float
    elevation_deg: float
    epoch: time.Epoch
    light_time: time.Duration
    mask_deg: float
    obstructed_by: Frame
    range_km: float
    range_rate_km_s: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        epoch: time.Epoch,
        azimuth_deg: float,
        elevation_deg: float,
        range_km: float,
        range_rate_km_s: float,
        obstructed_by: typing.Optional[Frame] = None,
        mask_deg: typing.Optional[float] = None,
    ) -> AzElRange:
        """A structure that stores the result of Azimuth, Elevation, Range, Range rate calculation."""

    def elevation_above_mask_deg(self) -> float:
        """Returns the elevation above the terrain mask for this azimuth, in degrees, pr -90.0 if obstructed by an obstructing body.
        If the terrain mask was zero at this azimuth, then the elevation above mask is equal to the elevation_deg field."""

    def is_obstructed(self) -> bool:
        """Returns whether there is an obstruction."""

    def is_valid(self) -> bool:
        """Returns false if the range is less than one millimeter, or any of the angles are NaN."""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __getnewargs__(self) -> typing.Tuple:
        """Allows for pickling the object"""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class BPlane:
    """Defines a planetary targeting B-Plane (Body Plane) for a hyperbolic trajectory.

    The B-Plane is an analytical target frame attached to the
    central body's center of mass and oriented perpendicular to the incoming hyperbolic asymptote.
    It linearizes the nonlinear two-body gravity well at the sphere of influence: the impact parameter
    vector $\\mathbf{B}$ points from the central body's focus to the point where the unperturbed incoming
    asymptote pierces the B-Plane.

    # Reference Triad ($\\hat{\\mathbf{S}}, \\hat{\\mathbf{T}}, \\hat{\\mathbf{R}}$)

    Given a hyperbolic `Orbit` with eccentricity vector $\\mathbf{e} = e \\hat{\\mathbf{e}}$, angular
    momentum unit vector $\\hat{\\mathbf{h}}$, semi-minor axis $b = -a \\sqrt{e^2 - 1}$, and in-plane
    normal $\\hat{\\mathbf{n}} = \\hat{\\mathbf{h}} \\times \\hat{\\mathbf{e}}$, the orthonormal right-handed
    B-Plane triad is constructed relative to the frame's reference pole $\\hat{\\mathbf{k}} = [0, 0, 1]^T$:

    1. **Incoming Asymptote ($\\hat{\\mathbf{S}}$):** Unit vector parallel to the incoming hyperbolic
    excess velocity $\\mathbf{v}_{\\infty}^{-}$, normal to the B-Plane:
    $$\\hat{\\mathbf{S}} = \\frac{1}{e}\\hat{\\mathbf{e}} + \\sqrt{1 - \\frac{1}{e^2}}\\hat{\\mathbf{n}}$$
    2. **Transverse Axis ($\\hat{\\mathbf{T}}$):** Lies in the reference equatorial plane (orthogonal to
    both $\\hat{\\mathbf{S}}$ and the reference pole $\\hat{\\mathbf{k}} = [0, 0, 1]^T$), pointing eastward:
    $$\\hat{\\mathbf{T}} = \\frac{\\hat{\\mathbf{S}} \\times \\hat{\\mathbf{k}}}{\\|\\hat{\\mathbf{S}} \\times \\hat{\\mathbf{k}}\\|}$$
    3. **Radial / Meridian Axis ($\\hat{\\mathbf{R}}$):** Completes the right-handed triad
    ($\\hat{\\mathbf{S}} \\times \\hat{\\mathbf{T}} = \\hat{\\mathbf{R}}$):
    $$\\hat{\\mathbf{R}} = \\hat{\\mathbf{S}} \\times \\hat{\\mathbf{T}}$$

    **Hemisphere Sign Convention:** Because $(\\hat{\\mathbf{S}}, \\hat{\\mathbf{T}}, \\hat{\\mathbf{R}})$ is
    right-handed and $\\hat{\\mathbf{T}} \\propto \\hat{\\mathbf{S}} \\times \\hat{\\mathbf{k}}$, the $\\hat{\\mathbf{R}}$
    axis points generally **southward** ($\\hat{\\mathbf{R}} \\cdot \\hat{\\mathbf{k}} < 0$), matching JPL Monte,
    NASA GMAT, and AGI STK conventions. Consequently:
    * **Northern hemisphere flyby:** $B_R < 0$
    * **Southern hemisphere flyby:** $B_R > 0$
    * **Prograde equatorial flyby:** $B_T > 0$, $B_R = 0$
    * **Retrograde equatorial flyby:** $B_T < 0$, $B_R = 0$

    # Impact Parameter Vector ($\\mathbf{B}$)

    The impact parameter vector lies strictly within the $(\\hat{\\mathbf{T}}, \\hat{\\mathbf{R}})$ plane
    ($\\mathbf{B} \\cdot \\hat{\\mathbf{S}} \\equiv 0$) with magnitude equal to the hyperbolic semi-minor axis $b$:
    $$\\mathbf{B} = b \\left(\\sqrt{1 - \\frac{1}{e^2}}\\hat{\\mathbf{e}} - \\frac{1}{e}\\hat{\\mathbf{n}}\\right) = B_T \\hat{\\mathbf{T}} + B_R \\hat{\\mathbf{R}}$$

    # Frame Requirements Warning

    The input `Orbit` **must** be expressed in an inertial (or pseudo-inertial, frozen at epoch) frame
    whose Z-axis $[0, 0, 1]^T$ corresponds to the desired reference pole (e.g., EME2000, Moon ICRS, or
    ECLIPJ2000). **Never** pass an `Orbit` transformed into a rotating body-fixed frame via the transport
    theorem, as the rotational velocity term corrupts the osculating angular momentum, eccentricity, and $C_3$."""

    b_r_km: typing.Any
    b_t_km: typing.Any
    epoch: typing.Any
    frame: typing.Any
    ltof: typing.Any

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> BPlane:
        """Defines a planetary targeting B-Plane (Body Plane) for a hyperbolic trajectory.

        The B-Plane is an analytical target frame attached to the
        central body's center of mass and oriented perpendicular to the incoming hyperbolic asymptote.
        It linearizes the nonlinear two-body gravity well at the sphere of influence: the impact parameter
        vector $\\mathbf{B}$ points from the central body's focus to the point where the unperturbed incoming
        asymptote pierces the B-Plane.

        # Reference Triad ($\\hat{\\mathbf{S}}, \\hat{\\mathbf{T}}, \\hat{\\mathbf{R}}$)

        Given a hyperbolic `Orbit` with eccentricity vector $\\mathbf{e} = e \\hat{\\mathbf{e}}$, angular
        momentum unit vector $\\hat{\\mathbf{h}}$, semi-minor axis $b = -a \\sqrt{e^2 - 1}$, and in-plane
        normal $\\hat{\\mathbf{n}} = \\hat{\\mathbf{h}} \\times \\hat{\\mathbf{e}}$, the orthonormal right-handed
        B-Plane triad is constructed relative to the frame's reference pole $\\hat{\\mathbf{k}} = [0, 0, 1]^T$:

        1. **Incoming Asymptote ($\\hat{\\mathbf{S}}$):** Unit vector parallel to the incoming hyperbolic
        excess velocity $\\mathbf{v}_{\\infty}^{-}$, normal to the B-Plane:
        $$\\hat{\\mathbf{S}} = \\frac{1}{e}\\hat{\\mathbf{e}} + \\sqrt{1 - \\frac{1}{e^2}}\\hat{\\mathbf{n}}$$
        2. **Transverse Axis ($\\hat{\\mathbf{T}}$):** Lies in the reference equatorial plane (orthogonal to
        both $\\hat{\\mathbf{S}}$ and the reference pole $\\hat{\\mathbf{k}} = [0, 0, 1]^T$), pointing eastward:
        $$\\hat{\\mathbf{T}} = \\frac{\\hat{\\mathbf{S}} \\times \\hat{\\mathbf{k}}}{\\|\\hat{\\mathbf{S}} \\times \\hat{\\mathbf{k}}\\|}$$
        3. **Radial / Meridian Axis ($\\hat{\\mathbf{R}}$):** Completes the right-handed triad
        ($\\hat{\\mathbf{S}} \\times \\hat{\\mathbf{T}} = \\hat{\\mathbf{R}}$):
        $$\\hat{\\mathbf{R}} = \\hat{\\mathbf{S}} \\times \\hat{\\mathbf{T}}$$

        **Hemisphere Sign Convention:** Because $(\\hat{\\mathbf{S}}, \\hat{\\mathbf{T}}, \\hat{\\mathbf{R}})$ is
        right-handed and $\\hat{\\mathbf{T}} \\propto \\hat{\\mathbf{S}} \\times \\hat{\\mathbf{k}}$, the $\\hat{\\mathbf{R}}$
        axis points generally **southward** ($\\hat{\\mathbf{R}} \\cdot \\hat{\\mathbf{k}} < 0$), matching JPL Monte,
        NASA GMAT, and AGI STK conventions. Consequently:
        * **Northern hemisphere flyby:** $B_R < 0$
        * **Southern hemisphere flyby:** $B_R > 0$
        * **Prograde equatorial flyby:** $B_T > 0$, $B_R = 0$
        * **Retrograde equatorial flyby:** $B_T < 0$, $B_R = 0$

        # Impact Parameter Vector ($\\mathbf{B}$)

        The impact parameter vector lies strictly within the $(\\hat{\\mathbf{T}}, \\hat{\\mathbf{R}})$ plane
        ($\\mathbf{B} \\cdot \\hat{\\mathbf{S}} \\equiv 0$) with magnitude equal to the hyperbolic semi-minor axis $b$:
        $$\\mathbf{B} = b \\left(\\sqrt{1 - \\frac{1}{e^2}}\\hat{\\mathbf{e}} - \\frac{1}{e}\\hat{\\mathbf{n}}\\right) = B_T \\hat{\\mathbf{T}} + B_R \\hat{\\mathbf{R}}$$

        # Frame Requirements Warning

        The input `Orbit` **must** be expressed in an inertial (or pseudo-inertial, frozen at epoch) frame
        whose Z-axis $[0, 0, 1]^T$ corresponds to the desired reference pole (e.g., EME2000, Moon ICRS, or
        ECLIPJ2000). **Never** pass an `Orbit` transformed into a rotating body-fixed frame via the transport
        theorem, as the rotational velocity term corrupts the osculating angular momentum, eccentricity, and $C_3$."""

    def angle_deg(self) -> float:
        """Returns the B plane angle in degrees between -180 and 180"""

    def magnitude_km(self) -> float:
        """Returns the B plane vector magnitude, in kilometers"""

@typing.final
class Covariance:
    matrix: numpy.ndarray

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, covar: typing.Any, local_frame: typing.Any) -> Covariance: ...
    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class DataType:
    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> DataType: ...
    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __int__(self) -> None:
        """int(self)"""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""
    Type10SpaceCommandTLE: DataType = ...
    Type12HermiteEqualStep: DataType = ...
    Type13HermiteUnequalStep: DataType = ...
    Type14ChebyshevUnequalStep: DataType = ...
    Type15PrecessingConics: DataType = ...
    Type17Equinoctial: DataType = ...
    Type18ESOCHermiteLagrange: DataType = ...
    Type19ESOCPiecewise: DataType = ...
    Type1ModifiedDifferenceArray: DataType = ...
    Type20ChebyshevDerivative: DataType = ...
    Type21ExtendedModifiedDifferenceArray: DataType = ...
    Type2ChebyshevTriplet: DataType = ...
    Type3ChebyshevSextuplet: DataType = ...
    Type5DiscreteStates: DataType = ...
    Type8LagrangeEqualStep: DataType = ...
    Type9LagrangeUnequalStep: DataType = ...

@typing.final
class DragData:
    area_m2: float
    coeff_drag: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls, area_m2: typing.Any, coeff_drag: typing.Any = None
    ) -> DragData: ...
    @staticmethod
    def from_asn1(data: bytes) -> DragData:
        """Decodes an ASN.1 DER encoded byte array into a DragData object."""

    def to_asn1(self) -> bytes:
        """Encodes this DragData object into an ASN.1 DER encoded byte array."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class DynamicFrame:
    """Dynamic frames in ANISE are encoded as a packed integer within the frame's orientation ID.

    # Encoding format

    The identifier is a 32-bit signed integer packed as four bytes:
    ```text
    0xA0 FF AA BB
    ```
    Where:
    - `0xA0`: ANISE dynamic frame prefix.
    - `FF`: Frame family identifier (e.g., Earth Mean of Date, Body True of Date).
    - `AA`: Primary payload (e.g., precession model for Earth frames, or the high byte of a source ID).
    - `BB`: Secondary payload (e.g., nutation model for Earth frames, or the low byte of a source ID).

    # Frame families

    ```text
    0xA0 E0 AA 00   Earth Mean Equator, Mean Equinox of Date (MOD)
    0xA0 E1 AA BB   Earth True Equator, True Equinox of Date (TOD)
    0xA0 E2 AA BB   Earth True Equator, Mean Equinox of Date (TEME)

    0xA0 B0 SS SS   Body Mean of Date
    0xA0 B1 SS SS   Body True of Date
    ```

    The `E*` families are Earth-specific models. The `B*` families are generic celestial-body pole models.

    # Earth payload

    For Earth frames, `AA` encodes the precession / bias-precession model:

    ```text
    0x00   IAU 1976 / FK5 precession
    0x01   IAU 2000 precession-bias model
    0x03   IAU 2006 precession-bias model
    ```

    *(Note: `0x02` is intentionally reserved and unused).*

    For Earth TOD and TEME frames, `BB` encodes the nutation model:

    ```text
    0x00   IAU 1980 nutation
    0x01   IAU 2000A nutation
    0x02   IAU 2000B nutation
    0x03   IAU 2006 / 2000A-compatible nutation
    ```

    For Earth MOD frames, `BB` is reserved and must strictly be `0x00`.

    Earth MOD uses the selected precession model only. Earth TOD composes the selected precession and nutation models.
    Earth TEME first builds the corresponding true-equator/true-equinox frame, then rotates about the true Z-axis by the equation of the equinoxes to replace the true equinox with the mean equinox.

    For Earth TEME, the equation of the equinoxes model is strictly derived from the selected nutation model:

    ```text
    IAU1980  -> EQEQ94
    IAU2000A -> EE00A
    IAU2000B -> EE00B
    IAU2006A  -> EE06A
    ```

    This aligns with the SOFA/SOFARS sidereal-time identity:
    `apparent sidereal time = mean sidereal time + equation of the equinoxes`.

    # Body payload

    For generic body frames, `AA BB` is interpreted as a single unsigned 16-bit source orientation ID:

    ```text
    source_id = u16::from_be_bytes([AA, BB])
    ```

    While the public enum stores this as an `i32` for seamless integration with ANISE and NAIF ID routing, the compact bitmask fundamentally restricts the payload.
    The source ID MUST be strictly positive and fall within the `0..=65535` range.

    This perfectly accommodates standard celestial-body orientation IDs (e.g., `301` for the Moon, or `31001` for a lunar ME-style frame). **It cannot represent negative spacecraft IDs or deeply nested user-defined SPICE frames.**
    **Warning:** Out-of-range body source IDs will fail silently via bitwise truncation. Callers must treat the `u16` bound as a strict mathematical contract.

    Body TOD and MOD frames use the source orientation model solely to establish the body's pole direction. The source prime meridian (twist) angle is explicitly ignored.

    - **Body True of Date** uses the full source pole model, inclusive of periodic trigonometric terms.
    - **Body Mean of Date** uses the mean source pole model, zeroing out periodic trigonometric terms in the pole right ascension and declination.

    For body TOD/MOD, the dynamic frame axes evaluate as follows via the same Euler rotations code at the PCK-defined IAU frames:

    ```text
    Z = source pole direction
    X = normalize(parent_Z × Z)
    Y = Z × X
    ```

    If `parent_Z × Z` evaluates as singular (i.e., the pole aligns with the inertial Z-axis), the fallback perfectly mirrors the Ansys STK specification:

    ```text
    Y = normalize(Z × parent_X)
    X = Y × Z
    ```

    # Interaction with `Frame` fields

    - `Frame::frozen_epoch`: If set, evaluates the dynamic models (precession, nutation, pole right ascension/declination) at the specified epoch rather than the integration time, freezing the frame inertially.
    - `Frame::force_inertial`: If `true`, the time derivative of the resulting Direction Cosine Matrix (DCM) is explicitly zeroed out. The built-in Earth MOD/TOD constants are defined as inertial in the ANISE constants."""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> DynamicFrame:
        """Dynamic frames in ANISE are encoded as a packed integer within the frame's orientation ID.

        # Encoding format

        The identifier is a 32-bit signed integer packed as four bytes:
        ```text
        0xA0 FF AA BB
        ```
        Where:
        - `0xA0`: ANISE dynamic frame prefix.
        - `FF`: Frame family identifier (e.g., Earth Mean of Date, Body True of Date).
        - `AA`: Primary payload (e.g., precession model for Earth frames, or the high byte of a source ID).
        - `BB`: Secondary payload (e.g., nutation model for Earth frames, or the low byte of a source ID).

        # Frame families

        ```text
        0xA0 E0 AA 00   Earth Mean Equator, Mean Equinox of Date (MOD)
        0xA0 E1 AA BB   Earth True Equator, True Equinox of Date (TOD)
        0xA0 E2 AA BB   Earth True Equator, Mean Equinox of Date (TEME)

        0xA0 B0 SS SS   Body Mean of Date
        0xA0 B1 SS SS   Body True of Date
        ```

        The `E*` families are Earth-specific models. The `B*` families are generic celestial-body pole models.

        # Earth payload

        For Earth frames, `AA` encodes the precession / bias-precession model:

        ```text
        0x00   IAU 1976 / FK5 precession
        0x01   IAU 2000 precession-bias model
        0x03   IAU 2006 precession-bias model
        ```

        *(Note: `0x02` is intentionally reserved and unused).*

        For Earth TOD and TEME frames, `BB` encodes the nutation model:

        ```text
        0x00   IAU 1980 nutation
        0x01   IAU 2000A nutation
        0x02   IAU 2000B nutation
        0x03   IAU 2006 / 2000A-compatible nutation
        ```

        For Earth MOD frames, `BB` is reserved and must strictly be `0x00`.

        Earth MOD uses the selected precession model only. Earth TOD composes the selected precession and nutation models.
        Earth TEME first builds the corresponding true-equator/true-equinox frame, then rotates about the true Z-axis by the equation of the equinoxes to replace the true equinox with the mean equinox.

        For Earth TEME, the equation of the equinoxes model is strictly derived from the selected nutation model:

        ```text
        IAU1980  -> EQEQ94
        IAU2000A -> EE00A
        IAU2000B -> EE00B
        IAU2006A  -> EE06A
        ```

        This aligns with the SOFA/SOFARS sidereal-time identity:
        `apparent sidereal time = mean sidereal time + equation of the equinoxes`.

        # Body payload

        For generic body frames, `AA BB` is interpreted as a single unsigned 16-bit source orientation ID:

        ```text
        source_id = u16::from_be_bytes([AA, BB])
        ```

        While the public enum stores this as an `i32` for seamless integration with ANISE and NAIF ID routing, the compact bitmask fundamentally restricts the payload.
        The source ID MUST be strictly positive and fall within the `0..=65535` range.

        This perfectly accommodates standard celestial-body orientation IDs (e.g., `301` for the Moon, or `31001` for a lunar ME-style frame). **It cannot represent negative spacecraft IDs or deeply nested user-defined SPICE frames.**
        **Warning:** Out-of-range body source IDs will fail silently via bitwise truncation. Callers must treat the `u16` bound as a strict mathematical contract.

        Body TOD and MOD frames use the source orientation model solely to establish the body's pole direction. The source prime meridian (twist) angle is explicitly ignored.

        - **Body True of Date** uses the full source pole model, inclusive of periodic trigonometric terms.
        - **Body Mean of Date** uses the mean source pole model, zeroing out periodic trigonometric terms in the pole right ascension and declination.

        For body TOD/MOD, the dynamic frame axes evaluate as follows via the same Euler rotations code at the PCK-defined IAU frames:

        ```text
        Z = source pole direction
        X = normalize(parent_Z × Z)
        Y = Z × X
        ```

        If `parent_Z × Z` evaluates as singular (i.e., the pole aligns with the inertial Z-axis), the fallback perfectly mirrors the Ansys STK specification:

        ```text
        Y = normalize(Z × parent_X)
        X = Y × Z
        ```

        # Interaction with `Frame` fields

        - `Frame::frozen_epoch`: If set, evaluates the dynamic models (precession, nutation, pole right ascension/declination) at the specified epoch rather than the integration time, freezing the frame inertially.
        - `Frame::force_inertial`: If `true`, the time derivative of the resulting Direction Cosine Matrix (DCM) is explicitly zeroed out. The built-in Earth MOD/TOD constants are defined as inertial in the ANISE constants."""

    @staticmethod
    def from_frame_id(frame_id: typing.Any) -> typing.Any: ...
    def to_frame_id(self) -> typing.Any: ...
    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""
    BodyMeanOfDate: type = ...
    BodyTrueOfDate: type = ...
    EarthMeanOfDate: type = ...
    EarthTrueEquatorMeanEquinox: type = ...
    EarthTrueOfDate: type = ...

@typing.final
class EarthNutationModel:
    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> EarthNutationModel: ...
    def __int__(self) -> None:
        """int(self)"""

    def __repr__(self) -> str:
        """Return repr(self)."""
    IAU1980: EarthNutationModel = ...
    IAU2000A: EarthNutationModel = ...
    IAU2000B: EarthNutationModel = ...
    IAU2006A: EarthNutationModel = ...

@typing.final
class EarthPrecessionModel:
    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> EarthPrecessionModel: ...
    def __int__(self) -> None:
        """int(self)"""

    def __repr__(self) -> str:
        """Return repr(self)."""
    IAU1976: EarthPrecessionModel = ...
    IAU2000: EarthPrecessionModel = ...
    IAU2006: EarthPrecessionModel = ...

@typing.final
class Ellipsoid:
    """Only the tri-axial Ellipsoid shape model is currently supported by ANISE.
    This is directly inspired from SPICE PCK.
    > For each body, three radii are listed: The first number is
    > the largest equatorial radius (the length of the semi-axis
    > containing the prime meridian), the second number is the smaller
    > equatorial radius, and the third is the polar radius.

    Example: Radii of the Earth.

    BODY399_RADII     = ( 6378.1366   6378.1366   6356.7519 )"""

    polar_radius_km: float
    semi_major_equatorial_radius_km: float
    semi_minor_equatorial_radius_km: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        semi_major_equatorial_radius_km: float,
        polar_radius_km: typing.Optional[float] = None,
        semi_minor_equatorial_radius_km: typing.Optional[float] = None,
    ) -> Ellipsoid:
        """Only the tri-axial Ellipsoid shape model is currently supported by ANISE.
        This is directly inspired from SPICE PCK.
        > For each body, three radii are listed: The first number is
        > the largest equatorial radius (the length of the semi-axis
        > containing the prime meridian), the second number is the smaller
        > equatorial radius, and the third is the polar radius.

        Example: Radii of the Earth.

        BODY399_RADII     = ( 6378.1366   6378.1366   6356.7519 )"""

    def flattening(self) -> float:
        """Returns the flattening ratio, computed from the mean equatorial radius and the polar radius"""

    def is_sphere(self) -> bool:
        """Returns true if the polar radius is equal to the semi minor radius."""

    def is_spheroid(self) -> bool:
        """Returns true if the semi major and minor radii are equal"""

    def mean_equatorial_radius_km(self) -> float:
        """Returns the mean equatorial radius in kilometers"""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __getnewargs__(self) -> typing.Tuple:
        """Allows for pickling the object"""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class Ephemeris:
    """Initializes a new Ephemeris from the list of Orbit instances and a given object ID.

    In Python if you need to build an ephemeris with covariance, initialize with an empty list of
    orbit instances and then insert each EphemerisRecord with covariance."""

    degree: int
    interpolation: str

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, orbit_list: list, object_id: str) -> Ephemeris:
        """Initializes a new Ephemeris from the list of Orbit instances and a given object ID.

        In Python if you need to build an ephemeris with covariance, initialize with an empty list of
        orbit instances and then insert each EphemerisRecord with covariance."""

    def at(self, epoch: time.Epoch, almanac: Almanac) -> EphemerisRecord:
        """Interpolates the ephemeris state and covariance at the provided epoch.

        # Orbit Interpolation
        The orbital state is interpolated using high-fidelity numeric methods consistent
        with SPICE standards:
        * **Type 9 (Lagrange):** Uses an Nth-order Lagrange polynomial interpolation on
        unequal time steps. It interpolates each of the 6 state components (position
        and velocity) independently.
        * **Type 13 (Hermite):** Uses an Nth-order Hermite interpolation. This method
        explicitly uses the velocity data (derivatives) to constrain the interpolation
        of the position, ensuring that the resulting position curve is smooth and
        dynamically consistent with the velocity.

        # Covariance Interpolation (Log-Euclidean)
        If covariance data is available, this method performs **Log-Euclidean Riemannian
        Interpolation**. Unlike standard linear element-wise interpolation, this approach
        respects the geometric manifold of Symmetric Positive Definite (SPD) matrices.

        This guarantees that:
        1. **Positive Definiteness:** The interpolated covariance matrix is always mathematically
        valid (all eigenvalues are strictly positive), preventing numerical crashes in downstream filters.
        2. **Volume Preservation:** It prevents the artificial "swelling" (determinant increase)
        of uncertainty that occurs when linearly interpolating between two valid matrices.
        The interpolation follows the "geodesic" (shortest path) on the curved surface of
        covariance matrices."""

    def covar_at(
        self, epoch: time.Epoch, local_frame: LocalFrame, almanac: Almanac
    ) -> Covariance:
        """Interpolate the ephemeris covariance at the provided epoch.

        This method implements a "Rotate-Then-Interpolate" strategy to avoid physical
        artifacts when interpolating rotating covariances.

        1. Finds the nearest covariance before and after the requested epoch.
        2. Rotates BOTH endpoints into the requested `local_frame`.
        3. Interpolates between the two stable matrices using Log-Euclidean Riemannian interpolation."""

    def degree_at(self, epoch: time.Epoch) -> int:
        """Returns the interpolation degree for the segment valid at the provided epoch."""

    def domain(self) -> tuple:
        """Returns the time domain of this ephemeris."""

    def end_epoch(self) -> time.Epoch: ...
    @staticmethod
    def from_ccsds_oem_file(path: str) -> Ephemeris:
        """Initializes a new Ephemeris from a file path to CCSDS OEM file."""

    @staticmethod
    def from_stk_e_file(path: str) -> Ephemeris:
        """Initializes a new Ephemeris from a file path to Ansys STK .e file."""

    def get_object_id(self) -> str: ...
    def includes_covariance(self) -> bool:
        """Returns true if all of the data in this ephemeris includes covariance.

        This is a helper function which isn't used in other functions."""

    def insert(self, record: EphemerisRecord) -> None:
        """Inserts a new ephemeris entry to this ephemeris (it is automatically sorted chronologically)."""

    def insert_orbit(self, orbit: Orbit) -> None:
        """Inserts a new orbit (without covariance) to this ephemeris (it is automatically sorted chronologically)."""

    def interpolation_at(self, epoch: time.Epoch) -> str:
        """Returns the interpolation method for the segment valid at the provided epoch."""

    def is_empty(self) -> typing.Any:
        """Returns true when no segment contains a record."""

    def len(self) -> typing.Any:
        """Returns the number of records across all segments."""

    def nearest_after(self, epoch: time.Epoch, almanac: Almanac) -> EphemerisRecord:
        """Returns the nearest entry after the provided time"""

    def nearest_before(self, epoch: time.Epoch, almanac: Almanac) -> EphemerisRecord:
        """Returns the nearest entry before the provided time"""

    def nearest_covar_after(self, epoch: time.Epoch, almanac: Almanac) -> tuple:
        """Returns the nearest covariance after the provided epoch as a tuple (Epoch, Covariance)"""

    def nearest_covar_before(self, epoch: time.Epoch, almanac: Almanac) -> tuple:
        """Returns the nearest covariance before the provided epoch as a tuple (Epoch, Covariance)"""

    def nearest_orbit_after(self, epoch: time.Epoch, almanac: Almanac) -> Orbit:
        """Returns the nearest orbit after the provided time"""

    def nearest_orbit_before(self, epoch: time.Epoch, almanac: Almanac) -> Orbit:
        """Returns the nearest orbit before the provided time"""

    def object_id(self) -> str: ...
    def orbit_at(self, epoch: time.Epoch, almanac: Almanac) -> Orbit:
        """Interpolate the ephemeris at the provided epoch, returning only the orbit."""

    def resample(self, ts: time.TimeSeries, almanac: Almanac) -> Ephemeris:
        """Resample this ephemeris, with covariance, at the provided nonempty time series."""

    def set_object_id(self, object_id: str) -> typing.Any: ...
    def start_epoch(self) -> time.Epoch: ...
    def transform(self, new_frame: Frame, almanac: Almanac) -> Ephemeris:
        """Transforms this ephemeris into another frame, and rotates the covariance to that frame if the orientations are different.
        NOTE: The Nyquist-Shannon theorem is NOT applied here, so the new ephemeris may not be as precise as the original one.
        NOTE: If the orientations are different, the covariance will always be in the Inertial frame of the new frame."""

    def write_ccsds_oem(
        self,
        path: str,
        originator: typing.Optional[str] = None,
        object_name: typing.Optional[str] = None,
    ) -> None:
        """Exports this Ephemeris to CCSDS OEM at the provided path, optionally specifying an originator and/or an object name"""

    def write_spice_bsp(
        self, naif_id: int, output_fname: str, data_type: DataType
    ) -> None:
        """Converts this ephemeris to SPICE BSP/SPK file in the provided data type, saved to the provided output_fname."""

    def __iter__(self) -> typing.Any:
        """Implement iter(self)."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __reversed__(self) -> typing.Any: ...
    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class EphemerisRecord:
    """An ephemeris record which can be inserted into an Ephemeris for export to SPICE BSP or CCSDS OEM."""

    covar: Covariance
    orbit: Orbit

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, orbit: Orbit, covar: Covariance) -> EphemerisRecord:
        """An ephemeris record which can be inserted into an Ephemeris for export to SPICE BSP or CCSDS OEM."""

    def covar_in_frame(self, local_frame: LocalFrame) -> Covariance:
        """Returns the covariance in the desired orbit local frame, or None if this record does not define a covariance."""

    def sigma_for(self, oe: analysis.OrbitalElement) -> float:
        """Returns the 1-sigma uncertainty (Standard Deviation) for a given orbital element.

        The result is in the unit of the parameter (e.g., km for SMA, degrees for angles).

        This method uses the [OrbitGrad] structure (Hyperdual numbers) to compute the
        Jacobian of the element with respect to the inertial Cartesian state, and then
        rotates the covariance into that hyperdual dual space: J * P * J^T."""

@typing.final
class Frame:
    """A Frame uniquely defined by its ephemeris center and orientation. Refer to FrameDetail for frames combined with parameters."""

    ephemeris_id: int
    force_inertial: typing.Any
    frozen_epoch: time.Epoch
    orientation_id: int
    shape: Ellipsoid

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        ephemeris_id: int,
        orientation_id: int,
        mu_km3_s2: typing.Optional[float] = None,
        shape: typing.Optional[Ellipsoid] = None,
        force_inertial: typing.Optional[bool] = None,
        frozen_epoch: typing.Optional[time.Epoch] = None,
    ) -> Frame:
        """A Frame uniquely defined by its ephemeris center and orientation. Refer to FrameDetail for frames combined with parameters."""

    def ephem_origin_id_match(self, other_id: int) -> bool:
        """Returns true if the ephemeris origin is equal to the provided ID"""

    def ephem_origin_match(self, other: Frame) -> bool:
        """Returns true if the ephemeris origin is equal to the provided frame"""

    def flattening(self) -> float:
        """Returns the flattening ratio (unitless)"""

    @staticmethod
    def from_asn1(data: bytes) -> Frame:
        """Decodes an ASN.1 DER encoded byte array into a Frame."""

    @staticmethod
    def from_frameuid(frameuid: typing.Any) -> Frame:
        """Creates a Frame from a FrameUid"""

    def ids_match(self, other: Frame) -> bool:
        """Returns true if the orientation origin and ephemeris ID are both equal to the provided frame.
        This does NOT check if the frames are frozen at the same epoch"""

    def is_celestial(self) -> bool:
        """Returns whether this is a celestial frame"""

    def is_dynamic(self) -> bool:
        """Returns true if this is a dynamic frame, e.g. Mean/True of Date/Epoch"""

    def is_geodetic(self) -> bool:
        """Returns whether this is a geodetic frame"""

    def mean_equatorial_radius_km(self) -> float:
        """Returns the mean equatorial radius in km, if defined"""

    def mu_km3_s2(self) -> float:
        """Returns the gravitational parameters of this frame, if defined"""

    def orient_origin_id_match(self, other_id: int) -> bool:
        """Returns true if the orientation origin is equal to the provided ID"""

    def orient_origin_match(self, other: Frame) -> bool:
        """Returns true if the orientation origin is equal to the provided frame"""

    def polar_radius_km(self) -> float:
        """Returns the polar radius in km, if defined"""

    def semi_major_radius_km(self) -> float:
        """Returns the semi major radius of the tri-axial ellipoid shape of this frame, if defined"""

    def strip(self) -> None:
        """Removes the graviational parameter and the shape information from this frame.
        Use this to prevent astrodynamical computations."""

    def stripped(self) -> Frame:
        """Returns a copy of this frame with the gravitational parameter and the shape information from this frame.
        Use this to prevent astrodynamical computations."""

    def to_asn1(self) -> bytes:
        """Encodes this Frame into an ASN.1 DER encoded byte array."""

    def to_frameuid(self) -> FrameUid:
        """Converts this Frame to a FrameUid"""

    def with_ephem(self, new_ephem_id: int) -> Frame:
        """Returns a copy of this Frame whose ephemeris ID is set to the provided ID"""

    def with_mu_km3_s2(self, mu_km3_s2: float) -> Frame:
        """Returns a copy of this frame with the graviational parameter set to the new value."""

    def with_orient(self, new_orient_id: int) -> Frame:
        """Returns a copy of this Frame whose orientation ID is set to the provided ID"""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __getnewargs__(self) -> typing.Tuple:
        """Allows for pickling the object"""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class FrameUid:
    """A unique frame reference that only contains enough information to build the actual Frame object.
    It cannot be used for any computations, is it be used in any structure apart from error structures."""

    force_inertial: typing.Any
    frozen_epoch: time.Epoch

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, ephemeris_id: int, orientation_id: int) -> FrameUid:
        """A unique frame reference that only contains enough information to build the actual Frame object.
        It cannot be used for any computations, is it be used in any structure apart from error structures."""

    @staticmethod
    def from_frame(frame: Frame) -> FrameUid:
        """Creates a FrameUid from a Frame"""

    def to_frame(self) -> Frame:
        """Converts this FrameUid to a Frame"""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class Inertia:
    """Inertial tensor definition"""

    i_xx_kgm2: typing.Any
    i_xy_kgm2: typing.Any
    i_xz_kgm2: typing.Any
    i_yy_kgm2: typing.Any
    i_yz_kgm2: typing.Any
    i_zz_kgm2: typing.Any
    orientation_id: typing.Any

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        orientation_id: typing.Any,
        i_xx_kgm2: typing.Any,
        i_yy_kgm2: typing.Any,
        i_zz_kgm2: typing.Any,
        i_xy_kgm2: typing.Any = 0.0,
        i_xz_kgm2: typing.Any = 0.0,
        i_yz_kgm2: typing.Any = 0.0,
    ) -> Inertia:
        """Inertial tensor definition"""

    @staticmethod
    def from_asn1(data: bytes) -> Inertia:
        """Decodes an ASN.1 DER encoded byte array into an Inertia object."""

    def to_asn1(self) -> bytes:
        """Encodes this Inertia object into an ASN.1 DER encoded byte array."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class LocalFrame:
    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, value: str) -> LocalFrame: ...
    def __int__(self) -> None:
        """int(self)"""

    def __repr__(self) -> str:
        """Return repr(self)."""
    def __str__(self) -> str: ...
    EQW: LocalFrame = ...
    Inertial: LocalFrame = ...
    LVLH: LocalFrame = ...
    LVLHInertial: LocalFrame = ...
    NTW: LocalFrame = ...
    NTWInertial: LocalFrame = ...
    PQW: LocalFrame = ...
    RCN: LocalFrame = ...
    RIC: LocalFrame = ...
    RICInertial: LocalFrame = ...
    TNW: LocalFrame = ...
    TNWInertial: LocalFrame = ...
    VNC: LocalFrame = ...
    VNCInertial: LocalFrame = ...

@typing.final
class Location:
    """Location is defined by its latitude, longitude, height above the geoid, mean angular rotation of the geoid, and a frame UID.
    If the location includes a terrain mask, it will be used for obstruction checks when computing azimuth and elevation.
    **Note:** The mean Earth angular velocity is `0.004178079012116429` deg/s."""

    height_km: float
    latitude_deg: float
    longitude_deg: float
    terrain_mask: list
    terrain_mask_ignored: bool

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        latitude_deg: float,
        longitude_deg: float,
        height_km: float,
        frame: FrameUid,
        terrain_mask: list,
        terrain_mask_ignored: bool,
    ) -> Location:
        """Location is defined by its latitude, longitude, height above the geoid, mean angular rotation of the geoid, and a frame UID.
        If the location includes a terrain mask, it will be used for obstruction checks when computing azimuth and elevation.
        **Note:** The mean Earth angular velocity is `0.004178079012116429` deg/s."""

    def elevation_mask_at_azimuth_deg(self, azimuth_deg: float) -> float:
        """Returns the elevation mask at the provided azimuth, does NOT account for whether the mask is ignored or not."""

    @staticmethod
    def from_dhall(repr: str) -> Location:
        """Loads a Location from its Dhall representation"""

    def to_dhall(self) -> str:
        """Returns the Dhall representation of this Location"""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class Maneuver:
    """A single maneuver as described in a CCSDS OPM."""

    delta_mass_kg: float
    delta_v_km_s: numpy.ndarray
    duration: time.Duration
    epoch_ignition: time.Epoch
    ref_frame: LocalFrame

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        epoch_ignition: typing.Any,
        duration: typing.Any,
        delta_mass_kg: typing.Any,
        ref_frame: typing.Any,
        delta_v_km_s: typing.Any,
    ) -> Maneuver:
        """A single maneuver as described in a CCSDS OPM."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class Mass:
    """Defines a spacecraft mass a the sum of the dry (structural) mass and the propellant mass, both in kilogram"""

    dry_mass_kg: float
    extra_mass_kg: float
    prop_mass_kg: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        dry_mass_kg: typing.Any,
        prop_mass_kg: typing.Any = None,
        extra_mass_kg: typing.Any = None,
    ) -> Mass:
        """Defines a spacecraft mass a the sum of the dry (structural) mass and the propellant mass, both in kilogram"""

    def abs(self) -> Mass:
        """Returns a Mass structure that is guaranteed to be physically correct"""

    @staticmethod
    def from_asn1(data: bytes) -> Mass:
        """Decodes an ASN.1 DER encoded byte array into a Mass object."""

    def is_valid(self) -> bool:
        """Returns true if all the masses are greater or equal to zero"""

    def to_asn1(self) -> bytes:
        """Encodes this Mass object into an ASN.1 DER encoded byte array."""

    def total_mass_kg(self) -> float:
        """Returns the total mass in kg"""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class Occultation:
    """Stores the result of an occultation computation with the occultation percentage
    Refer to the [MathSpec](https://nyxspace.com/nyxspace/MathSpec/celestial/eclipse/) for modeling details."""

    back_frame: Frame
    epoch: time.Epoch
    front_frame: Frame
    percentage: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> Occultation:
        """Stores the result of an occultation computation with the occultation percentage
        Refer to the [MathSpec](https://nyxspace.com/nyxspace/MathSpec/celestial/eclipse/) for modeling details."""

    def factor(self) -> float:
        """Returns the percentage as a factor between 0 and 1"""

    def is_eclipse_computation(self) -> bool:
        """Returns true if the back object is the Sun, false otherwise"""

    def is_obstructed(self) -> bool:
        """Returns true if the occultation percentage is greater than or equal 99.999%"""

    def is_partial(self) -> bool:
        """Returns true if neither occulted nor visible (i.e. penumbra for solar eclipsing)"""

    def is_visible(self) -> bool:
        """Returns true if the occultation percentage is less than or equal 0.001%"""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class Opm:
    """A CCSDS Orbit Parameter Message (OPM): a single state vector"""

    covariance: Covariance
    drag_data: DragData
    maneuvers: typing.List[Maneuver]
    mass: Mass
    object_id: str
    object_name: str
    orbit: Orbit
    srp_data: SRPData

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, orbit: typing.Any) -> Opm:
        """A CCSDS Orbit Parameter Message (OPM): a single state vector"""

    def add_maneuver(self, maneuver: Maneuver) -> None:
        """Adds a maneuver to this OPM."""

    @staticmethod
    def from_ccsds_opm_file(path: str) -> Opm:
        """Initializes a new OPM from a file path to a CCSDS OPM file."""

    def write_ccsds_opm(
        self,
        path: str,
        originator: typing.Optional[str] = None,
        object_name: typing.Optional[str] = None,
    ) -> None:
        """Writes this OPM to CCSDS OPM at the provided path, optionally specifying an originator and/or an object name."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class Orbit:
    """Defines a Cartesian state in a given frame at a given epoch in a given time scale. Radius data is expressed in kilometers. Velocity data is expressed in kilometers per second.
    Regardless of the constructor used, this struct stores all the state information in Cartesian coordinates as these are always non singular.

    Unless noted otherwise, algorithms are from GMAT 2016a [StateConversionUtil.cpp](https://github.com/ChristopherRabotin/GMAT/blob/37201a6290e7f7b941bc98ee973a527a5857104b/src/base/util/StateConversionUtil.cpp)."""

    epoch: time.Epoch
    frame: Frame
    vx_km_s: float
    vy_km_s: float
    vz_km_s: float
    x_km: float
    y_km: float
    z_km: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, *args: typing.Tuple) -> Orbit:
        """Defines a Cartesian state in a given frame at a given epoch in a given time scale. Radius data is expressed in kilometers. Velocity data is expressed in kilometers per second.
        Regardless of the constructor used, this struct stores all the state information in Cartesian coordinates as these are always non singular.

        Unless noted otherwise, algorithms are from GMAT 2016a [StateConversionUtil.cpp](https://github.com/ChristopherRabotin/GMAT/blob/37201a6290e7f7b941bc98ee973a527a5857104b/src/base/util/StateConversionUtil.cpp)."""

    def abs_difference(self, other: Orbit) -> typing.Tuple:
        """Returns the absolute position and velocity differences in km and km/s between this orbit and another.
        Raises an error if the frames do not match (epochs do not need to match)."""

    def abs_pos_diff_km(self, other: Orbit) -> float:
        """Returns the absolute position difference in kilometer between this orbit and another.
        Raises an error if the frames do not match (epochs do not need to match)."""

    def abs_vel_diff_km_s(self, other: Orbit) -> float:
        """Returns the absolute velocity difference in kilometer per second between this orbit and another.
        Raises an error if the frames do not match (epochs do not need to match)."""

    def add_aop_deg(self, delta_aop_deg: float) -> Orbit:
        """Returns a copy of the state with a provided AOP added to the current one"""

    def add_apoapsis_periapsis_km(
        self, delta_ra_km: float, delta_rp_km: float
    ) -> Orbit:
        """Returns a copy of this state with the provided apoasis and periapsis added to the current values"""

    def add_ecc(self, delta_ecc: float) -> Orbit:
        """Returns a copy of the state with a provided ECC added to the current one"""

    def add_inc_deg(self, delta_inc_deg: float) -> Orbit:
        """Returns a copy of the state with a provided INC added to the current one"""

    def add_raan_deg(self, delta_raan_deg: float) -> Orbit:
        """Returns a copy of the state with a provided RAAN added to the current one"""

    def add_sma_km(self, delta_sma_km: float) -> Orbit:
        """Returns a copy of the state with a provided SMA added to the current one"""

    def add_ta_deg(self, delta_ta_deg: float) -> Orbit:
        """Returns a copy of the state with a provided TA added to the current one"""

    def altitude_km(self) -> float:
        """Returns the altitude in km"""

    def aol_deg(self) -> float:
        """Returns the argument of latitude in degrees

        NOTE: This computation uses vector geometry, ensuring proper conditioning with circular orbits.
        NOTE: If the orbit is near equatorial (inclination < 1e-6 deg), then the AoL is ill-defined
        and an error will be returned."""

    def aop_brouwer_short_deg(self) -> float:
        """Returns the Brouwer-short mean Argument of Perigee in degrees."""

    def aop_deg(self) -> float:
        """Returns the argument of periapsis in degrees"""

    def apoapsis_altitude_km(self) -> float:
        """Returns the altitude of apoapsis (or apogee around Earth), in kilometers."""

    def apoapsis_km(self) -> float:
        """Returns the radius of apoapsis (or apogee around Earth), in kilometers."""

    def at_epoch(self, new_epoch: time.Epoch) -> Orbit:
        """Adjusts the equinoctial mean longitude this orbit via the mean motion.

        # Astrodynamics note
        This is not a true propagation of the orbit. This is akin to a two body propagation ONLY without any other force models applied.
        Use Nyx for high fidelity propagation. This implementation uses equinoctial elements and should be well behaved for circular equatorial orbits."""

    def b_ltof(self) -> time.Duration:
        """Linearized Time of Flight (LTOF) along the incoming asymptote to B-Plane crossing:
        $\\text{LTOF} = -(\\mathbf{r} \\cdot \\hat{\\mathbf{S}}) / v_\\infty$.
        Positive when the spacecraft is inbound (prior to B-Plane crossing) and negative after crossing."""

    def b_plane(self) -> BPlane:
        """Computes the planetary targeting B-Plane (Body Plane) for a hyperbolic trajectory. Refer to [BPlane] for details."""

    def b_plane_angle_deg(self) -> float:
        """Returns the B plane angle in degrees between -180 and 180"""

    def b_plane_mag_km(self) -> float:
        """Returns the B plane vector magnitude, in kilometers"""

    def b_r_km(self) -> float:
        """Component of the impact parameter vector along the $\\hat{\\mathbf{R}}$ axis ($\\mathbf{B} \\cdot \\hat{\\mathbf{R}}$), in kilometers.
        Negative values indicate a flyby over the northern hemisphere relative to the frame's $+Z$ pole."""

    def b_t_km(self) -> float:
        """Component of the impact parameter vector along the $\\hat{\\mathbf{T}}$ axis ($\\mathbf{B} \\cdot \\hat{\\mathbf{T}}$), in kilometers.
        Positive values indicate a prograde pass; negative values indicate a retrograde pass."""

    def c3_km2_s2(self) -> float:
        """Returns the $C_3$ of this orbit in km^2/s^2"""

    def cartesian_pos_vel(self) -> numpy.ndarray:
        """Returns this state as a Cartesian vector of size 6 in [km, km, km, km/s, km/s, km/s]

        Note that the time is **not** returned in the vector."""

    def dcm3x3_from_eqw_to_inertial(self) -> rotation.DCM:
        """Builds the DCM from EQW to the state's inertial frame.

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute the unit orbital normal H.
        2. Compute E as the unit ascending node (Z × H), and Q = H × E.
        3. Build the DCM with columns [E, Q, H].
        4. Return the DCM structure."""

    def dcm3x3_from_lvlh_to_inertial(self) -> rotation.DCM:
        """Builds the DCM from LVLH to the state's inertial frame.

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute Z as the negative unit radius and Y as the negative unit orbital normal.
        2. Compute X = Y × Z.
        3. Build the DCM with columns [X, Y, Z].
        4. Return the DCM structure."""

    def dcm3x3_from_ntw_to_inertial(self) -> rotation.DCM:
        """Builds the DCM from NTW to the state's inertial frame.

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute the unit velocity T and orbital normal H.
        2. Compute N = T × H.
        3. Build the DCM with columns [N, T, H].
        4. Return the DCM structure."""

    def dcm3x3_from_pqw_to_inertial(self) -> rotation.DCM:
        """Builds the DCM from PQW to the state's inertial frame.

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute the unit orbital normal H.
        2. Compute P as the unit eccentricity vector, and Q = H × P.
        3. Build the DCM with columns [P, Q, H].
        4. Return the DCM structure."""

    def dcm3x3_from_rcn_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's RCN frame (radial, cross, normal)

        # Frame warning
        If the stattion is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute \\hat{r}, \\hat{h}, the unit vectors of the radius and orbital momentum.
        2. Compute the cross product of these
        3. Build the DCM with these unit vectors
        4. Return the DCM structure"""

    def dcm3x3_from_ric_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's RIC frame

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Build the c vector as the normalized orbital momentum vector
        2. Build the i vector as the cross product of \\hat{r} and c
        3. Build the RIC DCM as a 3x3 of the columns [\\hat{r}, \\hat{i}, \\hat{c}]
        4. Return the DCM structure **without** accounting for the transport theorem."""

    def dcm3x3_from_tnw_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's TNW frame (tangential, orbit normal, cross)

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute \\hat{t} = \\hat{v}, \\hat{w} = \\hat{h}, the unit vectors of velocity and orbital momentum.
        2. Compute \\hat{n} = \\hat{w} \\times \\hat{t}
        3. Build the DCM with columns [\\hat{t}, \\hat{n}, \\hat{w}]
        4. Return the DCM structure."""

    def dcm3x3_from_topocentric_to_body_fixed(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from the topocentric frame (SEZ) into the body fixed frame of this state.

        # Frame warning
        If the state is NOT in a body fixed frame (i.e. ITRF93), then this computation is INVALID.

        # Source
        From the GMAT MathSpec, page 30 section 2.6.9 and from `Calculate_RFT` in `TopocentricAxes.cpp`, this returns the
        rotation matrix from the topocentric frame (SEZ) to body fixed frame.
        In the GMAT MathSpec notation, R_{IF} is the DCM from body fixed to inertial. Similarly, R{FT} is from topocentric
        to body fixed."""

    def dcm3x3_from_vnc_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's VNC frame (velocity, normal, cross)

        # Frame warning
        If the stattion is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute \\hat{v}, \\hat{h}, the unit vectors of the radius and orbital momentum.
        2. Compute the cross product of these
        3. Build the DCM with these unit vectors
        4. Return the DCM structure."""

    def dcm_from_lvlh_to_inertial(self) -> rotation.DCM:
        """Builds the DCM from LVLH to the state's inertial frame.

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute Z as the negative unit radius and Y as the negative unit orbital normal.
        2. Compute X = Y × Z.
        3. Build the DCM with columns [X, Y, Z].
        4. Compute the DCM time derivative from the pre and post states (+/- 1 ms).
        5. Return the DCM structure with the time derivative if both states can be computed."""

    def dcm_from_ntw_to_inertial(self) -> rotation.DCM:
        """Builds the DCM from NTW to the state's inertial frame.

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute the unit velocity T and orbital normal H.
        2. Compute N = T × H.
        3. Build the DCM with columns [N, T, H].
        4. Compute the DCM time derivative from the pre and post states (+/- 1 ms).
        5. Return the DCM structure with the time derivative if both states can be computed."""

    def dcm_from_rcn_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's RCN frame (radial, cross, normal)

        # Frame warning
        If the stattion is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute \\hat{r}, \\hat{h}, the unit vectors of the radius and orbital momentum.
        2. Compute the cross product of these
        3. Build the DCM with these unit vectors
        4. Return the DCM structure with a 6x6 DCM with the time derivative of the VNC frame set.

        # Note on the time derivative
        If the pre or post states cannot be computed, then the time derivative of the DCM will _not_ be set.
        Further note that most astrodynamics tools do *not* account for the time derivative in the RIC frame."""

    def dcm_from_ric_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's RIC frame

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute the state data one millisecond before and one millisecond assuming two body dynamics
        2. Compute the DCM for this state, and the pre and post states
        3. Build the c vector as the normalized orbital momentum vector
        4. Build the i vector as the cross product of \\hat{r} and c
        5. Build the RIC DCM as a 3x3 of the columns [\\hat{r}, \\hat{i}, \\hat{c}], for the post, post, and current states
        6. Compute the difference between the DCMs of the pre and post states, to build the DCM time derivative
        7. Return the DCM structure with a 6x6 state DCM.

        # Note on the time derivative
        If the pre or post states cannot be computed, then the time derivative of the DCM will _not_ be set.
        Further note that most astrodynamics tools do *not* account for the time derivative in the RIC frame."""

    def dcm_from_tnw_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's TNW frame (tangential, orbit normal, cross)

        # Frame warning
        If the state is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute \\hat{t} = \\hat{v}, \\hat{w} = \\hat{h}, the unit vectors of velocity and orbital momentum.
        2. Compute \\hat{n} = \\hat{w} \\times \\hat{t}
        3. Build the DCM with columns [\\hat{t}, \\hat{n}, \\hat{w}]
        4. Compute the difference between the DCMs of the pre and post states (+/- 1 ms), to build the DCM time derivative
        5. Return the DCM structure with a 6x6 DCM with the time derivative of the TNW frame set."""

    def dcm_from_topocentric_to_body_fixed(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from the topocentric frame (SEZ) into the body fixed frame of this state.

        # Frame warnings
        + If the state is NOT in a body fixed frame (i.e. ITRF93), then this computation is INVALID.
        + (Usually) no time derivative can be computed: the orbit is expected to be a body fixed frame where the `at_epoch` function will fail. Exceptions for Moon body fixed frames.

        # UNUSED Arguments
        + `from`: ID of this new frame. Only used to set the "from" frame of the DCM. -- No longer used since 0.5.3

        # Source
        From the GMAT MathSpec, page 30 section 2.6.9 and from `Calculate_RFT` in `TopocentricAxes.cpp`, this returns the
        rotation matrix from the topocentric frame (SEZ) to body fixed frame.
        In the GMAT MathSpec notation, R_{IF} is the DCM from body fixed to inertial. Similarly, R{FT} is from topocentric
        to body fixed."""

    def dcm_from_vnc_to_inertial(self) -> rotation.DCM:
        """Builds the rotation matrix that rotates from this state's inertial frame to this state's VNC frame (velocity, normal, cross)

        # Frame warning
        If the stattion is NOT in an inertial frame, then this computation is INVALID.

        # Algorithm
        1. Compute \\hat{v}, \\hat{h}, the unit vectors of the radius and orbital momentum.
        2. Compute the cross product of these
        3. Build the DCM with these unit vectors
        4. Compute the difference between the DCMs of the pre and post states (+/- 1 ms), to build the DCM time derivative
        4. Return the DCM structure with a 6x6 DCM with the time derivative of the VNC frame set.

        # Note on the time derivative
        If the pre or post states cannot be computed, then the time derivative of the DCM will _not_ be set.
        Further note that most astrodynamics tools do *not* account for the time derivative in the RIC frame."""

    def dcm3x3_to_inertial(self, local_frame: LocalFrame) -> rotation.DCM:
        """Returns the instantaneous local axes of an inertial state without transport."""

    def dcm_to_inertial(self, local_frame: LocalFrame) -> rotation.DCM:
        """Returns the DCM to rotate this orbit from the provided local frame to the inertial frame."""

    def declination_deg(self) -> float:
        """Returns the declination of this orbit in degrees"""

    def distance_to_km(self, other: Orbit) -> float:
        """Returns the distance in kilometers between this state and another state, if both frame match (epoch does not need to match)."""

    def duration_to_radius(self, radius_km: float) -> time.Duration:
        """Calculates the duration to reach a specific radius in the orbit.

        This function computes the time it will take for the orbiting body to reach
        the given `radius_km` from its current position. The calculation assumes
        two-body dynamics and considers the direction of motion.

        # Assumptions & Limitations

        - Assumes pure Keplerian motion.
        - For elliptical orbits, if the radius is reachable at two points (ascending and descending parts
        of the orbit), this function calculates the time to reach the radius corresponding to the
        true anomaly in `[0, PI]` (typically the ascending part or up to apoapsis if starting past periapsis).
        - For circular orbits, if the radius is within the apoapse and periapse, then a duration of zero is returned.
        - For hyperbolic/parabolic orbits, the true anomaly at radius is also computed in `[0, PI]`. If this
        point is in the past, the function returns an error, as it doesn't look for solutions on the
        departing leg if `nu > PI` would be required (unless current TA is already > PI and target radius is further along).
        The current implementation strictly uses the `acos` result, so `nu_rad_at_radius` is always `0 <= nu <= PI`.
        This means it finds the time to reach the radius on the path from periapsis up to the point where true anomaly is PI."""

    def ea_deg(self) -> float:
        """Returns the eccentric anomaly in degrees

        This is a conversion from GMAT's StateConversionUtil::TrueToEccentricAnomaly"""

    def ecc(self) -> float:
        """Returns the eccentricity (no unit)"""

    def ecc_brouwer_short(self) -> float:
        """Returns the Brouwer-short mean eccentricity."""

    def energy_km2_s2(self) -> float:
        """Returns the specific mechanical energy in km^2/s^2"""

    def eq_within(
        self, other: Orbit, radial_tol_km: float, velocity_tol_km_s: float
    ) -> bool:
        """Returns whether this orbit and another are equal within the specified radial and velocity absolute tolerances"""

    def equinoctial_a_km(self) -> float:
        """Returns the equinoctial semi-major axis (a) in km."""

    def equinoctial_elements(self) -> list[float]:
        """Returns the six equinoctial elements in order: sma (km), h, k, p, q, lambda (deg)"""

    def equinoctial_h(self) -> float:
        """Returns the equinoctial element h (ecc * sin(aop + raan))."""

    def equinoctial_k(self) -> float:
        """Returns the equinoctial element k (ecc * cos(aop + raan))."""

    def equinoctial_lambda_mean_deg(self) -> float:
        """Returns the equinoctial mean longitude (lambda = raan + aop + ma) in degrees."""

    def equinoctial_p(self) -> float:
        """Returns the equinoctial element p (sin(inc/2) * sin(raan))."""

    def equinoctial_q(self) -> float:
        """Returns the equinoctial element q (sin(inc/2) * cos(raan))."""

    def fpa_deg(self) -> float:
        """Returns the flight path angle in degrees"""

    @staticmethod
    def from_asn1(data: bytes) -> Orbit:
        """Decodes an ASN.1 DER encoded byte array into a CartesianState (Orbit)."""

    @staticmethod
    def from_cartesian(
        x_km: float,
        y_km: float,
        z_km: float,
        vx_km_s: float,
        vy_km_s: float,
        vz_km_s: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Creates a new Cartesian state in the provided frame at the provided Epoch.

        **Units:** km, km, km, km/s, km/s, km/s"""

    @staticmethod
    def from_cartesian_npy(
        pos_vel: numpy.ndarray, epoch: time.Epoch, frame: Frame
    ) -> Orbit:
        """Creates a new Cartesian state from a numpy array, an epoch, and a frame.

        **Units:** km, km, km, km/s, km/s, km/s"""

    @staticmethod
    def from_equinoctial(
        sma_km: float,
        h: float,
        k: float,
        p: float,
        q: float,
        lambda_deg: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Attempts to create a new Orbit from the Equinoctial orbital elements.

        # Implementation notes
        Note that this function computes the Keplerian elements from the equinoctial and then
        calls the try_keplerian_mean_anomaly initializer."""

    @staticmethod
    def from_keplerian(
        sma_km: float,
        ecc: float,
        inc_deg: float,
        raan_deg: float,
        aop_deg: float,
        ta_deg: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Creates a new Orbit around the provided Celestial or Geoid frame from the Keplerian orbital elements.

        **Units:** km, none, degrees, degrees, degrees, degrees

        NOTE: The state is defined in Cartesian coordinates as they are non-singular. This causes rounding
        errors when creating a state from its Keplerian orbital elements (cf. the state tests).
        One should expect these errors to be on the order of 1e-12."""

    @staticmethod
    def from_keplerian_altitude(
        sma_altitude_km: float,
        ecc: float,
        inc_deg: float,
        raan_deg: float,
        aop_deg: float,
        ta_deg: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Creates a new Orbit from the provided semi-major axis altitude in kilometers"""

    @staticmethod
    def from_keplerian_apsis_altitude(
        apo_alt_km: float,
        peri_alt_km: float,
        inc_deg: float,
        raan_deg: float,
        aop_deg: float,
        ta_deg: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Creates a new Orbit from the provided altitudes of apoapsis and periapsis, in kilometers"""

    @staticmethod
    def from_keplerian_apsis_radii(
        r_a_km: float,
        r_p_km: float,
        inc_deg: float,
        raan_deg: float,
        aop_deg: float,
        ta_deg: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Attempts to create a new Orbit from the provided radii of apoapsis and periapsis, in kilometers"""

    @staticmethod
    def from_keplerian_mean_anomaly(
        sma_km: float,
        ecc: float,
        inc_deg: float,
        raan_deg: float,
        aop_deg: float,
        ma_deg: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Initializes a new orbit from the Keplerian orbital elements using the mean anomaly instead of the true anomaly.

        # Implementation notes
        This function starts by converting the mean anomaly to true anomaly, and then it initializes the orbit
        using the keplerian(..) method.
        The conversion is from GMAT's MeanToTrueAnomaly function, transliterated originally by Claude and GPT4 with human adjustments."""

    @staticmethod
    def from_latlongalt(
        latitude_deg: float,
        longitude_deg: float,
        height_km: float,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Creates a new Orbit from the latitude (φ), longitude (λ) and height (in km) with respect to the frame's ellipsoid, and with ZERO angular velocity in this frame.
        Use this initializer for creating a fixed point in the ITRF93 frame for example: the correct angular velocity will be applied when transforming this to EME2000 for example.

        Refer to [try_latlongalt_omega] if you need to build a fixed point with a non-zero angular velocity in the definition frame.

        NOTE: This computation differs from the spherical coordinates because we consider the flattening of body.
        Reference: G. Xu and Y. Xu, "GPS", DOI 10.1007/978-3-662-50367-6_2, 2016"""

    @staticmethod
    def from_latlongalt_omega(
        latitude_deg: float,
        longitude_deg: float,
        height_km: float,
        angular_velocity_rad_s: numpy.ndarray,
        epoch: time.Epoch,
        frame: Frame,
    ) -> Orbit:
        """Creates a new Orbit from the latitude (φ), longitude (λ) and height (in km) with respect to the frame's ellipsoid given the angular velocity vector.
        NOTE: Only specify the angular velocity if there's an EXTRA angular velocity of the lat/long/alt point in the provided frame.

        Consider using the [Almanac]'s [angular_velocity_wrt_j2000_rad_s] function or [angular_velocity_rad_s] to retrieve the exact angular velocity vector between two orientations.
        Example: build a lat/long/alt point referenced in the ITRF93 frame but by specifying the Frame as the EME2000 frame and providing the angular velocity between the ITRF93 and EME2000 frame at the desired time.

        NOTE: This computation differs from the spherical coordinates because we consider the flattening of body.
        Reference: G. Xu and Y. Xu, "GPS", DOI 10.1007/978-3-662-50367-6_2, 2016"""

    def height_km(self) -> float:
        """Returns the geodetic height in km.

        Reference: Vallado, 4th Ed., Algorithm 12 page 172."""

    def hmag(self) -> float:
        """Returns the norm of the orbital momentum"""

    def hx(self) -> float:
        """Returns the orbital momentum value on the X axis"""

    def hy(self) -> float:
        """Returns the orbital momentum value on the Y axis"""

    def hyperbolic_anomaly_deg(self) -> float:
        """Returns the hyperbolic anomaly in degrees, negative on the inbound leg and unbounded.
        Returns an error if the orbit is not hyperbolic."""

    def hz(self) -> float:
        """Returns the orbital momentum value on the Z axis"""

    def inc_brouwer_short_deg(self) -> float:
        """Returns the Brouwer-short mean inclination in degrees."""

    def inc_deg(self) -> float:
        """Returns the inclination in degrees"""

    def is_brouwer_short_valid(self) -> bool:
        """Returns whether this state satisfies the requirement to compute the Mean Brouwer Short orbital
        element set.

        This is a conversion from GMAT's StateConversionUtil::CartesianToBrouwerMeanShort.
        The details are at the log level `info`.
        NOTE: Mean Brouwer Short are only defined around Earth. However, `nyx` does *not* check the
        main celestial body around which the state is defined (GMAT does perform this verification)."""

    def latitude_deg(self) -> float:
        """Returns the geodetic latitude (φ) in degrees. Value is between -180 and +180 degrees.

        # Frame warning
        This state MUST be in the body fixed frame (e.g. ITRF93) prior to calling this function, or the computation is **invalid**."""

    def latlongalt(self) -> typing.Tuple:
        """Returns the geodetic latitude, geodetic longitude, and geodetic height, respectively in degrees, degrees, and kilometers.

        # Algorithm
        This uses the Heikkinen procedure, which is not iterative. The results match Vallado and GMAT."""

    def light_time(self) -> time.Duration:
        """Returns the light time duration between this object and the origin of its reference frame."""

    def longitude_360_deg(self) -> float:
        """Returns the geodetic longitude (λ) in degrees. Value is between 0 and 360 degrees.

        # Frame warning
        This state MUST be in the body fixed frame (e.g. ITRF93) prior to calling this function, or the computation is **invalid**."""

    def longitude_deg(self) -> float:
        """Returns the geodetic longitude (λ) in degrees. Value is between -180 and 180 degrees.

        # Frame warning
        This state MUST be in the body fixed frame (e.g. ITRF93) prior to calling this function, or the computation is **invalid**."""

    def ltan_deg(self) -> float:
        """Returns the Longitude of the Ascending Node (LTAN), or an error of equatorial orbits"""

    def ma_brouwer_short_deg(self) -> float:
        """Returns the Brouwer-short mean Mean Anomaly in degrees."""

    def ma_deg(self) -> float:
        """Returns the mean anomaly in degrees.

        - For elliptic orbits (e < 1.0 - ECC_EPSILON), returns M in [0.0, 360.0[.
        - For hyperbolic orbits (e > 1.0 + ECC_EPSILON), returns M_h in ]-inf, +inf[ degrees.

        This is a mostly conversion from GMAT's StateConversionUtil::TrueToMeanAnomaly

        # Errors
        Returns `PhysicsError::ParabolicEccentricity` if `|e - 1.0| < ECC_EPSILON`.
        Returns `PhysicsError::Circular` if `e < ECC_EPSILON` (propagated from `ea_deg`/`ta_deg`)."""

    def mean_motion_deg_s(self) -> float:
        """Returns the mean motion in degrees per seconds"""

    def periapsis_altitude_km(self) -> float:
        """Returns the altitude of periapsis (or perigee around Earth), in kilometers."""

    def periapsis_km(self) -> float:
        """Returns the radius of periapsis (or perigee around Earth), in kilometers."""

    def period(self) -> time.Duration:
        """Returns the period"""

    def raan_brouwer_short_deg(self) -> float:
        """Returns the Brouwer-short mean Right Ascension of the Ascending Node in degrees."""

    def raan_deg(self) -> float:
        """Returns the right ascension of the ascending node in degrees"""

    def radius_km(self) -> numpy.ndarray:
        """radius vector in km"""

    def rel_difference(self, other: Orbit) -> typing.Tuple:
        """Returns the relative difference between this orbit and another for the position and velocity, respectively the first and second return values.
        Both return values are UNITLESS because the relative difference is computed as the absolute difference divided by the rmag and vmag of this object.
        Raises an error if the frames do not match, if the position is zero or the velocity is zero."""

    def rel_pos_diff(self, other: Orbit) -> float:
        """Returns the relative position difference (unitless) between this orbit and another.
        This is computed by dividing the absolute difference by the norm of this object's radius vector.
        If the radius is zero, this function raises a math error.
        Raises an error if the frames do not match or  (epochs do not need to match)."""

    def rel_vel_diff(self, other: Orbit) -> float:
        """Returns the absolute velocity difference in kilometer per second between this orbit and another.
        Raises an error if the frames do not match (epochs do not need to match)."""

    def ric_difference(self, other: Orbit) -> Orbit:
        """Returns a Cartesian state representing the RIC difference between self and other, in position and velocity (with transport theorem).
        Refer to dcm_from_ric_to_inertial for details on the RIC frame.

        # Algorithm
        1. Compute the difference between `other` and `self`
        2. Compute the RIC DCM of `self`
        3. Rotate the difference into the RIC frame of `self`
        4. Strip the astrodynamical information from the frame, enabling only computations from `CartesianState`"""

    def ric_difference_unchecked(self, other: Orbit) -> Orbit:
        """Returns a Cartesian state representing the RIC difference between self and other, in position and velocity (with transport theorem).
        Refer to dcm_from_ric_to_inertial for details on the RIC frame.
        The `unchecked` variant does not check that both epochs match!

        # Algorithm
        1. Compute the difference between `other` and `self`
        2. Compute the RIC DCM of `self`
        3. Rotate the difference into the RIC frame of `self`
        4. Strip the astrodynamical information from the frame, enabling only computations from `CartesianState`"""

    def right_ascension_deg(self) -> float:
        """Returns the right ascension of this orbit in degrees"""

    def rmag_km(self) -> float:
        """Returns the magnitude of the radius vector in km"""

    def rms_radius_km(self, other: Orbit) -> float:
        """Returns the root sum squared (RMS) radius difference between this state and another state, if both frames match (epoch does not need to match)"""

    def rms_velocity_km_s(self, other: Orbit) -> float:
        """Returns the root sum squared (RMS) velocity difference between this state and another state, if both frames match (epoch does not need to match)"""

    def rss_radius_km(self, other: Orbit) -> float:
        """Returns the root mean squared (RSS) radius difference between this state and another state, if both frames match (epoch does not need to match)"""

    def rss_velocity_km_s(self, other: Orbit) -> float:
        """Returns the root mean squared (RSS) velocity difference between this state and another state, if both frames match (epoch does not need to match)"""

    def semi_minor_axis_km(self) -> float:
        """Returns the semi minor axis in km, includes code for a hyperbolic orbit"""

    def semi_parameter_km(self) -> float:
        """Returns the semi parameter (or semilatus rectum)"""

    def set_aop_deg(self, new_aop_deg: float) -> None:
        """Mutates this orbit to change the AOP"""

    def set_ecc(self, new_ecc: float) -> None:
        """Mutates this orbit to change the ECC"""

    def set_inc_deg(self, new_inc_deg: float) -> None:
        """Mutates this orbit to change the INC"""

    def set_raan_deg(self, new_raan_deg: float) -> None:
        """Mutates this orbit to change the RAAN"""

    def set_sma_km(self, new_sma_km: float) -> None:
        """Mutates this orbit to change the SMA"""

    def set_ta_deg(self, new_ta_deg: float) -> None:
        """Mutates this orbit to change the TA"""

    def sma_altitude_km(self) -> float:
        """Returns the SMA altitude in km"""

    def sma_brouwer_short_km(self) -> float:
        """Returns the Brouwer-short mean semi-major axis in km."""

    def sma_km(self) -> float:
        """Returns the semi-major axis in km"""

    def ta_deg(self) -> float:
        """Returns the true anomaly in degrees between 0 and 360.0

        NOTE: This function will return a PhysicsError::Circular if the eccentricity is less than [ECC_EPSILON] (1e-11) because the line of apses is not defined,
        and therefore the periapsis location is not defined."""

    def ta_dot_deg_s(self) -> float:
        """Returns the time derivative of the true anomaly computed as the 360.0 degrees divided by the orbital period (in seconds)."""

    def tlong_deg(self) -> float:
        """Returns the true longitude in degrees"""

    def tnw_difference(self, other: Orbit) -> Orbit:
        """Returns a Cartesian state representing the TNW difference between self and other, in position and velocity (with transport theorem).
        Refer to dcm_from_tnw_to_inertial for details on the TNW frame.

        # Algorithm
        1. Compute the difference between `other` and `self`
        2. Compute the TNW DCM of `self`
        3. Rotate the difference into the TNW frame of `self`
        4. Strip the astrodynamical information from the frame, enabling only computations from `CartesianState`"""

    def tnw_difference_unchecked(self, other: Orbit) -> Orbit:
        """Returns a Cartesian state representing the TNW difference between self and other, in position and velocity (with transport theorem).
        Refer to dcm_from_tnw_to_inertial for details on the TNW frame.
        The `unchecked` variant does not check that both epochs match!

        # Algorithm
        1. Compute the difference between `other` and `self`
        2. Compute the TNW DCM of `self`
        3. Rotate the difference into the TNW frame of `self`
        4. Strip the astrodynamical information from the frame, enabling only computations from `CartesianState`"""

    def to_asn1(self) -> bytes:
        """Encodes this CartesianState (Orbit) into an ASN.1 DER encoded byte array."""

    def velocity_declination_deg(self) -> float:
        """Returns the velocity declination of this orbit in degrees"""

    def velocity_km_s(self) -> numpy.ndarray:
        """velocity vector in km/s"""

    def vinf_periapsis_km(self, turn_angle_degrees: float) -> float:
        """Returns the radius of periapse in kilometers for the provided turn angle of this hyperbolic orbit.
        Returns an error if the orbit is not hyperbolic."""

    def vinf_turn_angle_deg(self, periapsis_km: float) -> float:
        """Returns the turn angle in degrees for the provided radius of periapse passage of this hyperbolic orbit
        Returns an error if the orbit is not hyperbolic."""

    def vmag_km_s(self) -> float:
        """Returns the magnitude of the velocity vector in km/s"""

    def vnc_difference(self, other: Orbit) -> Orbit:
        """Returns a Cartesian state representing the VNC difference between self and other, in position and velocity (with transport theorem).
        Refer to dcm_from_vnc_to_inertial for details on the VNC frame.

        # Algorithm
        1. Compute the difference between `other` and `self`
        2. Compute the VNC DCM of `self`
        3. Rotate the difference into the VNC frame of `self`
        4. Strip the astrodynamical information from the frame, enabling only computations from `CartesianState`"""

    def vnc_difference_unchecked(self, other: Orbit) -> Orbit:
        """Returns a Cartesian state representing the VNC difference between self and other, in position and velocity (with transport theorem).
        Refer to dcm_from_vnc_to_inertial for details on the VNC frame.
        The `unchecked` variant does not check that both epochs match!

        # Algorithm
        1. Compute the difference between `other` and `self`
        2. Compute the VNC DCM of `self`
        3. Rotate the difference into the VNC frame of `self`
        4. Strip the astrodynamical information from the frame, enabling only computations from `CartesianState`"""

    def with_aop_deg(self, new_aop_deg: float) -> Orbit:
        """Returns a copy of the state with a new AOP"""

    def with_apoapsis_periapsis_km(self, new_ra_km: float, new_rp_km: float) -> Orbit:
        """Returns a copy of this state with the provided apoasis and periapsis"""

    def with_ecc(self, new_ecc: float) -> Orbit:
        """Returns a copy of the state with a new ECC"""

    def with_inc_deg(self, new_inc_deg: float) -> Orbit:
        """Returns a copy of the state with a new INC"""

    def with_raan_deg(self, new_raan_deg: float) -> Orbit:
        """Returns a copy of the state with a new RAAN"""

    def with_sma_km(self, new_sma_km: float) -> Orbit:
        """Returns a copy of the state with a new SMA"""

    def with_ta_deg(self, new_ta_deg: float) -> Orbit:
        """Returns a copy of the state with a new TA"""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __getnewargs__(self) -> typing.Tuple: ...
    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class SRPData:
    area_m2: float
    coeff_reflectivity: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls, area_m2: typing.Any, coeff_reflectivity: typing.Any = None
    ) -> SRPData: ...
    @staticmethod
    def from_asn1(data: bytes) -> SRPData:
        """Decodes an ASN.1 DER encoded byte array into an SRPData object."""

    def to_asn1(self) -> bytes:
        """Encodes this SRPData object into an ASN.1 DER encoded byte array."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class SpacecraftData:
    """Spacecraft constants can store the some of the spacecraft constant data as the CCSDS Orbit Parameter Message (OPM) and CCSDS Attitude Parameter Messages (APM)"""

    drag_data: typing.Any
    inertia: typing.Any
    mass: typing.Any
    srp_data: typing.Any

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        mass: typing.Any = None,
        srp_data: typing.Any = None,
        drag_data: typing.Any = None,
        inertia: typing.Any = None,
    ) -> SpacecraftData:
        """Spacecraft constants can store the some of the spacecraft constant data as the CCSDS Orbit Parameter Message (OPM) and CCSDS Attitude Parameter Messages (APM)"""

    @staticmethod
    def from_asn1(data: bytes) -> SpacecraftData:
        """Decodes an ASN.1 DER encoded byte array into a SpacecraftData object."""

    def to_asn1(self) -> bytes:
        """Encodes this SpacecraftData object into an ASN.1 DER encoded byte array."""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class SpacecraftDataSet:
    """A wrapper around a location dataset kernel (PyO3 does not handle type aliases).
    Use this class to load and unload kernels. Manipulate using its SpacecraftDhallSet representation."""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> SpacecraftDataSet:
        """A wrapper around a location dataset kernel (PyO3 does not handle type aliases).
        Use this class to load and unload kernels. Manipulate using its SpacecraftDhallSet representation."""

    @staticmethod
    def load(path: str) -> SpacecraftDataSet:
        """Loads a Spacecraft Dataset kernel from the provided path"""

    def save_as(self, path: str, overwrite: typing.Optional[bool] = False) -> None:
        """Save this dataset as a kernel, optionally specifying whether to overwrite the existing file."""

    def to_dhallset(self) -> SpacecraftDhallSet:
        """Converts this location dataset into a manipulable location Dhall set."""

@typing.final
class SpacecraftDhallSet:
    """A Dhall-serializable Spacecraft DhallSet that serves as an optional intermediate to the SpacecraftDataSet kernels."""

    data: list

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, data: list) -> SpacecraftDhallSet:
        """A Dhall-serializable Spacecraft DhallSet that serves as an optional intermediate to the SpacecraftDataSet kernels."""

    def dumps(self) -> str:
        """Returns the Dhall representation of this SpacecraftDhallSet. Equivalent to to_dhall."""

    @staticmethod
    def from_dhall(repr: str) -> SpacecraftDhallSet:
        """Loads this Spacecraft dataset from its Dhall representation as a string"""

    @staticmethod
    def loads(repr: str) -> SpacecraftDhallSet:
        """Loads this Spacecraft dataset from its Dhall representation as a string. Equivalent to from_dhall."""

    def to_dataset(self) -> SpacecraftDataSet:
        """Converts this location Dhall set into a Python-compatible Spacecraft DataSet."""

    def to_dhall(self) -> str:
        """Returns the Dhall representation of this Spacecraft"""

@typing.final
class SpacecraftDhallSetEntry:
    """Entry of a Spacecraft Dhall set"""

    id: typing.Any
    name: typing.Any
    value: typing.Any

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        value: SpacecraftData,
        id: typing.Optional[int] = None,
        name: typing.Any = None,
    ) -> SpacecraftDhallSetEntry:
        """Entry of a Spacecraft Dhall set"""

    def __eq__(self, value: typing.Any) -> bool:
        """Return self==value."""

    def __ge__(self, value: typing.Any) -> bool:
        """Return self>=value."""

    def __gt__(self, value: typing.Any) -> bool:
        """Return self>value."""

    def __le__(self, value: typing.Any) -> bool:
        """Return self<=value."""

    def __lt__(self, value: typing.Any) -> bool:
        """Return self<value."""

    def __ne__(self, value: typing.Any) -> bool:
        """Return self!=value."""

@typing.final
class TerrainMask:
    """TerrainMask is used to compute obstructions during AER calculations."""

    azimuth_deg: float
    elevation_mask_deg: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, azimuth_deg: float, elevation_mask_deg: float) -> TerrainMask:
        """TerrainMask is used to compute obstructions during AER calculations."""

    @staticmethod
    def from_flat_terrain(elevation_mask_deg: float) -> list:
        """Creates a flat terrain mask with the provided elevation mask in degrees"""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""
