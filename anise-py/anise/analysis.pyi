from __future__ import annotations
from anise import Aberration
from anise import Almanac
from anise import astro
from anise import rotation
from anise import time
import typing

class Condition:
    """Defines an event condition"""

    @typing.final
    class Between(Condition):
        _0: float
        _1: float

        def __new__(cls, _0: float, _1: float) -> Condition.Between: ...
        def __getitem__(self, key: int, /) -> float: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0", "_1")

    @typing.final
    class Equals(Condition):
        _0: float

        def __new__(cls, _0: float) -> Condition.Equals: ...
        def __getitem__(self, key: int, /) -> float: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class GreaterThan(Condition):
        _0: float

        def __new__(cls, _0: float) -> Condition.GreaterThan: ...
        def __getitem__(self, key: int, /) -> float: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class LessThan(Condition):
        _0: float

        def __new__(cls, _0: float) -> Condition.LessThan: ...
        def __getitem__(self, key: int, /) -> float: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Maximum(Condition):
        def __new__(cls) -> Condition.Maximum: ...
        def __getitem__(self, key: int, /) -> typing.NoReturn: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ()

    @typing.final
    class Minimum(Condition):
        def __new__(cls) -> Condition.Minimum: ...
        def __getitem__(self, key: int, /) -> typing.NoReturn: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ()

class DcmExpr:
    @typing.final
    class Identity(DcmExpr):
        from_id: int
        to_id: int

        def __new__(cls, from_id: int, to_id: int) -> DcmExpr.Identity: ...
        __match_args__: tuple[str, ...] = ("from_id", "to_id")

    @typing.final
    class Quaternion(DcmExpr):
        from_id: int
        to_id: int
        w: float
        x: float
        y: float
        z: float

        def __new__(
            cls, x: float, y: float, z: float, w: float, from_id: int, to_id: int
        ) -> DcmExpr.Quaternion: ...
        __match_args__: tuple[str, ...] = ("x", "y", "z", "w", "from_id", "to_id")

    @typing.final
    class R1(DcmExpr):
        angle_rad: float
        from_id: int
        to_id: int

        def __new__(cls, angle_rad: float, from_id: int, to_id: int) -> DcmExpr.R1: ...
        __match_args__: tuple[str, ...] = ("angle_rad", "from_id", "to_id")

    @typing.final
    class R2(DcmExpr):
        angle_rad: float
        from_id: int
        to_id: int

        def __new__(cls, angle_rad: float, from_id: int, to_id: int) -> DcmExpr.R2: ...
        __match_args__: tuple[str, ...] = ("angle_rad", "from_id", "to_id")

    @typing.final
    class R3(DcmExpr):
        angle_rad: float
        from_id: int
        to_id: int

        def __new__(cls, angle_rad: float, from_id: int, to_id: int) -> DcmExpr.R3: ...
        __match_args__: tuple[str, ...] = ("angle_rad", "from_id", "to_id")

    @typing.final
    class RCN(DcmExpr):
        from_id: int
        state: StateSpec
        to_id: int

        def __new__(cls, state: StateSpec, from_id: int, to_id: int) -> DcmExpr.RCN: ...
        __match_args__: tuple[str, ...] = ("state", "from_id", "to_id")

    @typing.final
    class RIC(DcmExpr):
        from_id: int
        state: StateSpec
        to_id: int

        def __new__(cls, state: StateSpec, from_id: int, to_id: int) -> DcmExpr.RIC: ...
        __match_args__: tuple[str, ...] = ("state", "from_id", "to_id")

    @typing.final
    class SEZ(DcmExpr):
        from_id: int
        state: StateSpec
        to_id: int

        def __new__(cls, state: StateSpec, from_id: int, to_id: int) -> DcmExpr.SEZ: ...
        __match_args__: tuple[str, ...] = ("state", "from_id", "to_id")

    @typing.final
    class TNW(DcmExpr):
        from_id: int
        state: StateSpec
        to_id: int

        def __new__(cls, state: StateSpec, from_id: int, to_id: int) -> DcmExpr.TNW: ...
        __match_args__: tuple[str, ...] = ("state", "from_id", "to_id")

    @typing.final
    class Triad(DcmExpr):
        """Builds a DCM from TRIAD/Align-Clock vectors"""

        from_id: int
        primary_axis: VectorExpr
        primary_vec: VectorExpr
        secondary_axis: VectorExpr
        secondary_vec: VectorExpr
        to_id: int

        def __new__(
            cls,
            primary_axis: VectorExpr,
            primary_vec: VectorExpr,
            secondary_axis: VectorExpr,
            secondary_vec: VectorExpr,
            from_id: int,
            to_id: int,
        ) -> DcmExpr.Triad:
            """Builds a DCM from TRIAD/Align-Clock vectors"""
        __match_args__: tuple[str, ...] = (
            "primary_axis",
            "primary_vec",
            "secondary_axis",
            "secondary_vec",
            "from_id",
            "to_id",
        )

    @typing.final
    class VNC(DcmExpr):
        from_id: int
        state: StateSpec
        to_id: int

        def __new__(cls, state: StateSpec, from_id: int, to_id: int) -> DcmExpr.VNC: ...
        __match_args__: tuple[str, ...] = ("state", "from_id", "to_id")

    def evaluate(self, epoch: time.Epoch, almanac: Almanac) -> rotation.DCM:
        """Compute this DcmExpr at the provided Epoch"""

@typing.final
class Event:
    """Defines a state parameter event finder from the desired value of the scalar expression to compute, precision on timing and value, and the aberration."""

    ab_corr: Aberration | None
    condition: Condition
    epoch_precision: time.Duration
    scalar: ScalarExpr

    def __new__(
        cls,
        scalar: ScalarExpr,
        condition: Condition,
        epoch_precision: time.Duration,
        ab_corr: typing.Optional[Aberration] = None,
    ) -> Event:
        """Defines a state parameter event finder from the desired value of the scalar expression to compute, precision on timing and value, and the aberration."""

    @classmethod
    def apoapsis(cls) -> Event:
        """Apoapsis event finder, with an epoch precision of 0.1 seconds"""

    @classmethod
    def eclipse(cls, eclipsing_frame: astro.Frame) -> Event:
        """Eclipse event finder, including penumbras: returns events where the eclipsing percentage is greater than 1%."""

    def eval(self, orbit: astro.Orbit, almanac: Almanac) -> float:
        """Compute the event finding function of this event provided an Orbit and Almanac.
        If we're "in the event", the evaluation will be greater or equal to zero."""

    def eval_string(self, orbit: astro.Orbit, almanac: Almanac) -> str:
        """Pretty print the evaluation of this event for the provided Orbit and Almanac"""

    @classmethod
    def from_s_expr(cls, expr: str) -> Event:
        """Convert the S-Expression to a Event"""

    @classmethod
    def penumbra(cls, eclipsing_frame: astro.Frame) -> Event:
        """Penumbral eclipse event finder: returns events where the eclipsing percentage is greater than 1% and less than 99%."""

    @classmethod
    def periapsis(cls) -> Event:
        """Periapsis event finder, with an epoch precision of 0.1 seconds"""

    def to_s_expr(self) -> str:
        """Converts this Event to its S-Expression"""

    @classmethod
    def total_eclipse(cls, eclipsing_frame: astro.Frame) -> Event:
        """Total eclipse event finder: returns events where the eclipsing percentage is greater than 98.9%."""

    @classmethod
    def visible_from_location_id(
        cls,
        location_id: int,
        obstructing_body: typing.Optional[astro.Frame] = None,
        ab_corr: typing.Optional[Aberration] = None,
    ) -> Event:
        """Report events where the object is above the terrain (or horizon if terrain is not set) when seen from the provided location ID."""

    def __eq__(self, value: object, /) -> bool:
        """Return self==value."""

    def __ge__(self, value: object, /) -> bool:
        """Return self>=value."""

    def __gt__(self, value: object, /) -> bool:
        """Return self>value."""

    def __le__(self, value: object, /) -> bool:
        """Return self<=value."""

    def __lt__(self, value: object, /) -> bool:
        """Return self<value."""

    def __ne__(self, value: object, /) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class EventArc:
    fall: EventDetails
    rise: EventDetails

    def duration(self) -> time.Duration: ...
    def end_epoch(self) -> time.Epoch: ...
    def midpoint_epoch(self) -> time.Epoch: ...
    def start_epoch(self) -> time.Epoch: ...
    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class EventDetails:
    """Represents the details of an event occurring along a trajectory.

    `EventDetails` encapsulates the state at which a particular event occurs in a trajectory, along with additional information about the nature of the event. This struct is particularly useful for understanding the dynamics of the event, such as whether it represents a rising or falling edge, or if the edge is unclear."""

    edge: EventEdge
    next_value: float | None
    orbit: astro.Orbit
    pm_duration: time.Duration
    prev_value: float | None
    repr: str
    value: float

    def describe(self) -> str: ...
    def __eq__(self, value: object, /) -> bool:
        """Return self==value."""

    def __ge__(self, value: object, /) -> bool:
        """Return self>=value."""

    def __gt__(self, value: object, /) -> bool:
        """Return self>value."""

    def __le__(self, value: object, /) -> bool:
        """Return self<=value."""

    def __lt__(self, value: object, /) -> bool:
        """Return self<value."""

    def __ne__(self, value: object, /) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

@typing.final
class EventEdge:
    """Enumerates the possible edges of an event in a trajectory.

    `EventEdge` is used to describe the nature of a trajectory event, particularly in terms of its temporal dynamics relative to a specified condition or threshold. This enum helps in distinguishing whether the event is occurring at a rising edge, a falling edge, or if the edge is unclear due to insufficient data or ambiguous conditions."""

    def __eq__(self, value: object, /) -> bool:
        """Return self==value."""

    def __ge__(self, value: object, /) -> bool:
        """Return self>=value."""

    def __gt__(self, value: object, /) -> bool:
        """Return self>value."""

    def __int__(self) -> int:
        """int(self)"""

    def __le__(self, value: object, /) -> bool:
        """Return self<=value."""

    def __lt__(self, value: object, /) -> bool:
        """Return self<value."""

    def __ne__(self, value: object, /) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""
    Falling: EventEdge = ...
    LocalMax: EventEdge = ...
    LocalMin: EventEdge = ...
    Rising: EventEdge = ...
    Unclear: EventEdge = ...

class FrameSpec:
    """FrameSpec allows defining a frame that can be computed from another set of loaded frames, which include a center."""

    @typing.final
    class Loaded(FrameSpec):
        _0: astro.Frame

        def __new__(cls, _0: astro.Frame) -> FrameSpec.Loaded: ...
        def __getitem__(self, key: int, /) -> astro.Frame: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Manual(FrameSpec):
        defn: OrthogonalFrame
        name: str

        def __new__(cls, name: str, defn: OrthogonalFrame) -> FrameSpec.Manual: ...
        __match_args__: tuple[str, ...] = ("name", "defn")

@typing.final
class OrbitalElement:
    """Orbital element defines all of the supported orbital elements in ANISE, which are all built from a State."""

    def evaluate(self, orbit: astro.Orbit) -> float:
        """Evaluate the orbital element enum variant for the provided orbit"""

    def __eq__(self, value: object, /) -> bool:
        """Return self==value."""

    def __ge__(self, value: object, /) -> bool:
        """Return self>=value."""

    def __gt__(self, value: object, /) -> bool:
        """Return self>value."""

    def __int__(self) -> int:
        """int(self)"""

    def __le__(self, value: object, /) -> bool:
        """Return self<=value."""

    def __lt__(self, value: object, /) -> bool:
        """Return self<value."""

    def __ne__(self, value: object, /) -> bool:
        """Return self!=value."""

    def __repr__(self) -> str:
        """Return repr(self)."""
    Altitude: OrbitalElement = ...
    AoL: OrbitalElement = ...
    AoP: OrbitalElement = ...
    ApoapsisAltitude: OrbitalElement = ...
    ApoapsisRadius: OrbitalElement = ...
    BPlaneAngle: OrbitalElement = ...
    BPlaneBR: OrbitalElement = ...
    BPlaneBT: OrbitalElement = ...
    BPlaneLTOF: OrbitalElement = ...
    BPlaneMag: OrbitalElement = ...
    BrouwerMeanShortAoP: OrbitalElement = ...
    BrouwerMeanShortEccentricity: OrbitalElement = ...
    BrouwerMeanShortInclination: OrbitalElement = ...
    BrouwerMeanShortMeanAnomaly: OrbitalElement = ...
    BrouwerMeanShortRAAN: OrbitalElement = ...
    BrouwerMeanShortSemiMajorAxis: OrbitalElement = ...
    C3: OrbitalElement = ...
    Custom: OrbitalElement = ...
    Declination: OrbitalElement = ...
    EccentricAnomaly: OrbitalElement = ...
    Eccentricity: OrbitalElement = ...
    Energy: OrbitalElement = ...
    EquinoctialH: OrbitalElement = ...
    EquinoctialK: OrbitalElement = ...
    EquinoctialLambda: OrbitalElement = ...
    EquinoctialP: OrbitalElement = ...
    EquinoctialQ: OrbitalElement = ...
    FlightPathAngle: OrbitalElement = ...
    HX: OrbitalElement = ...
    HY: OrbitalElement = ...
    HZ: OrbitalElement = ...
    Height: OrbitalElement = ...
    Hmag: OrbitalElement = ...
    HyperbolicAnomaly: OrbitalElement = ...
    Inclination: OrbitalElement = ...
    Latitude: OrbitalElement = ...
    LightTime: OrbitalElement = ...
    Longitude: OrbitalElement = ...
    MeanAnomaly: OrbitalElement = ...
    PeriapsisAltitude: OrbitalElement = ...
    PeriapsisRadius: OrbitalElement = ...
    Period: OrbitalElement = ...
    RAAN: OrbitalElement = ...
    RightAscension: OrbitalElement = ...
    Rmag: OrbitalElement = ...
    SemiMajorAxis: OrbitalElement = ...
    SemiMajorAxisAltitude: OrbitalElement = ...
    SemiMinorAxis: OrbitalElement = ...
    SemiParameter: OrbitalElement = ...
    TrueAnomaly: OrbitalElement = ...
    TrueLongitude: OrbitalElement = ...
    VX: OrbitalElement = ...
    VY: OrbitalElement = ...
    VZ: OrbitalElement = ...
    VelocityDeclination: OrbitalElement = ...
    Vmag: OrbitalElement = ...
    X: OrbitalElement = ...
    Y: OrbitalElement = ...
    Z: OrbitalElement = ...

class OrthogonalFrame:
    @typing.final
    class XY(OrthogonalFrame):
        x: VectorExpr
        y: VectorExpr

        def __new__(cls, x: VectorExpr, y: VectorExpr) -> OrthogonalFrame.XY: ...
        __match_args__: tuple[str, ...] = ("x", "y")

    @typing.final
    class XZ(OrthogonalFrame):
        x: VectorExpr
        z: VectorExpr

        def __new__(cls, x: VectorExpr, z: VectorExpr) -> OrthogonalFrame.XZ: ...
        __match_args__: tuple[str, ...] = ("x", "z")

    @typing.final
    class YZ(OrthogonalFrame):
        y: VectorExpr
        z: VectorExpr

        def __new__(cls, y: VectorExpr, z: VectorExpr) -> OrthogonalFrame.YZ: ...
        __match_args__: tuple[str, ...] = ("y", "z")

@typing.final
class Plane:
    """Plane selector, sets the missing component of the rotated vector to zero.
    For example, Plane::YZ zeroes the X component of the vector once it is in the frame."""

    def __int__(self) -> int:
        """int(self)"""

    def __repr__(self) -> str:
        """Return repr(self)."""
    XY: Plane = ...
    XZ: Plane = ...
    YZ: Plane = ...

@typing.final
class ReportScalars:
    """A basic report builder that can be serialized seperately from the execution.
    The scalars must be a tuple of (ScalarExpr, String) where the String is the alias (optional)."""

    def __new__(
        cls, scalars: list[tuple[ScalarExpr, str | None]], state_spec: StateSpec
    ) -> ReportScalars:
        """A basic report builder that can be serialized seperately from the execution.
        The scalars must be a tuple of (ScalarExpr, String) where the String is the alias (optional)."""

    @classmethod
    def from_s_expr(cls, expr: str) -> ReportScalars:
        """Convert the S-Expression to a report builder"""

    def to_s_expr(self) -> str:
        """Converts this report builder to its S-Expression"""

class ScalarExpr:
    """ScalarExpr defines a scalar computation from a (set of) vector expression(s)."""

    @typing.final
    class Abs(ScalarExpr):
        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Abs: ...
        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Acos(ScalarExpr):
        """Compute the arccos, returned in degrees"""

        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Acos:
            """Compute the arccos, returned in degrees"""

        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Add(ScalarExpr):
        a: ScalarExpr
        b: ScalarExpr

        def __new__(cls, a: ScalarExpr, b: ScalarExpr) -> ScalarExpr.Add: ...
        __match_args__: tuple[str, ...] = ("a", "b")

    @typing.final
    class AngleBetween(ScalarExpr):
        """Angle between two vectors, in degrees"""

        a: VectorExpr
        b: VectorExpr

        def __new__(cls, a: VectorExpr, b: VectorExpr) -> ScalarExpr.AngleBetween:
            """Angle between two vectors, in degrees"""
        __match_args__: tuple[str, ...] = ("a", "b")

    @typing.final
    class ApparentSolarTime(ScalarExpr):
        """Compute the apparent (local) solar time in the observer frame, in hours"""

        obs_frame: astro.Frame

        def __new__(cls, obs_frame: astro.Frame) -> ScalarExpr.ApparentSolarTime:
            """Compute the apparent (local) solar time in the observer frame, in hours"""
        __match_args__: tuple[str, ...] = ("obs_frame",)

    @typing.final
    class Asin(ScalarExpr):
        """Compute the arcsin, returned in degrees"""

        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Asin:
            """Compute the arcsin, returned in degrees"""

        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Atan2(ScalarExpr):
        """Compute the arctan2 (i.e. arctan with quadrant check), returned in degrees"""

        x: ScalarExpr
        y: ScalarExpr

        def __new__(cls, y: ScalarExpr, x: ScalarExpr) -> ScalarExpr.Atan2:
            """Compute the arctan2 (i.e. arctan with quadrant check), returned in degrees"""
        __match_args__: tuple[str, ...] = ("y", "x")

    @typing.final
    class AzimuthFromLocation(ScalarExpr):
        location_id: int
        obstructing_body: astro.Frame | None

        def __new__(
            cls, location_id: int, obstructing_body: astro.Frame | None
        ) -> ScalarExpr.AzimuthFromLocation: ...
        __match_args__: tuple[str, ...] = ("location_id", "obstructing_body")

    @typing.final
    class BetaAngle(ScalarExpr):
        """Computes the beta angle, in degrees. Aberration correction is that of the state spec."""

        def __new__(cls) -> ScalarExpr.BetaAngle:
            """Computes the beta angle, in degrees. Aberration correction is that of the state spec."""

        def __getitem__(self, key: int, /) -> typing.NoReturn: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ()

    @typing.final
    class Constant(ScalarExpr):
        _0: float

        def __new__(cls, _0: float) -> ScalarExpr.Constant: ...
        def __getitem__(self, key: int, /) -> float: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Cos(ScalarExpr):
        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Cos: ...
        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class DotProduct(ScalarExpr):
        a: VectorExpr
        b: VectorExpr

        def __new__(cls, a: VectorExpr, b: VectorExpr) -> ScalarExpr.DotProduct: ...
        __match_args__: tuple[str, ...] = ("a", "b")

    @typing.final
    class Element(ScalarExpr):
        _0: OrbitalElement

        def __new__(cls, _0: OrbitalElement) -> ScalarExpr.Element: ...
        def __getitem__(self, key: int, /) -> OrbitalElement: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class ElevationFromLocation(ScalarExpr):
        location_id: int
        obstructing_body: astro.Frame | None

        def __new__(
            cls, location_id: int, obstructing_body: astro.Frame | None
        ) -> ScalarExpr.ElevationFromLocation: ...
        __match_args__: tuple[str, ...] = ("location_id", "obstructing_body")

    @typing.final
    class Flattening(ScalarExpr):
        celestial_object: int

        def __new__(cls, celestial_object: int) -> ScalarExpr.Flattening: ...
        __match_args__: tuple[str, ...] = ("celestial_object",)

    @typing.final
    class FovMargin(ScalarExpr):
        """FovMargin requires the spacecraft frame in sc_observer_frame and the StateSpec **must** be the target location on target obdy (e.g. IAU Moon)."""

        instrument_id: int
        sc_dcm_to_body: DcmExpr
        target: StateSpec

        def __new__(
            cls, instrument_id: int, sc_dcm_to_body: DcmExpr, target: StateSpec
        ) -> ScalarExpr.FovMargin:
            """FovMargin requires the spacecraft frame in sc_observer_frame and the StateSpec **must** be the target location on target obdy (e.g. IAU Moon)."""
        __match_args__: tuple[str, ...] = ("instrument_id", "sc_dcm_to_body", "target")

    @typing.final
    class FovMarginToLocation(ScalarExpr):
        instrument_id: int
        location_id: int
        sc_dcm_to_body: DcmExpr

        def __new__(
            cls, instrument_id: int, sc_dcm_to_body: DcmExpr, location_id: int
        ) -> ScalarExpr.FovMarginToLocation: ...
        __match_args__: tuple[str, ...] = (
            "instrument_id",
            "sc_dcm_to_body",
            "location_id",
        )

    @typing.final
    class GravParam(ScalarExpr):
        celestial_object: int

        def __new__(cls, celestial_object: int) -> ScalarExpr.GravParam: ...
        __match_args__: tuple[str, ...] = ("celestial_object",)

    @typing.final
    class Invert(ScalarExpr):
        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Invert: ...
        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class LightTimeFromLocation(ScalarExpr):
        location_id: int
        obstructing_body: astro.Frame | None

        def __new__(
            cls, location_id: int, obstructing_body: astro.Frame | None
        ) -> ScalarExpr.LightTimeFromLocation: ...
        __match_args__: tuple[str, ...] = ("location_id", "obstructing_body")

    @typing.final
    class LocalSolarTime(ScalarExpr):
        """Compute the local solar time, in hours"""

        def __new__(cls) -> ScalarExpr.LocalSolarTime:
            """Compute the local solar time, in hours"""

        def __getitem__(self, key: int, /) -> typing.NoReturn: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ()

    @typing.final
    class LocalTimeAscNode(ScalarExpr):
        """Computes the local time of the ascending node, in hours"""

        def __new__(cls) -> ScalarExpr.LocalTimeAscNode:
            """Computes the local time of the ascending node, in hours"""

        def __getitem__(self, key: int, /) -> typing.NoReturn: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ()

    @typing.final
    class LocalTimeDescNode(ScalarExpr):
        """Computes the local time of the descending node, in hours"""

        def __new__(cls) -> ScalarExpr.LocalTimeDescNode:
            """Computes the local time of the descending node, in hours"""

        def __getitem__(self, key: int, /) -> typing.NoReturn: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ()

    @typing.final
    class MeanEquatorialRadius(ScalarExpr):
        """Mean radius of the provided body, must be loaded in the almanac"""

        celestial_object: int

        def __new__(cls, celestial_object: int) -> ScalarExpr.MeanEquatorialRadius:
            """Mean radius of the provided body, must be loaded in the almanac"""
        __match_args__: tuple[str, ...] = ("celestial_object",)

    @typing.final
    class Modulo(ScalarExpr):
        """Computes v % m"""

        m: ScalarExpr
        v: ScalarExpr

        def __new__(cls, v: ScalarExpr, m: ScalarExpr) -> ScalarExpr.Modulo:
            """Computes v % m"""
        __match_args__: tuple[str, ...] = ("v", "m")

    @typing.final
    class Mul(ScalarExpr):
        a: ScalarExpr
        b: ScalarExpr

        def __new__(cls, a: ScalarExpr, b: ScalarExpr) -> ScalarExpr.Mul: ...
        __match_args__: tuple[str, ...] = ("a", "b")

    @typing.final
    class Negate(ScalarExpr):
        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Negate: ...
        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Norm(ScalarExpr):
        _0: VectorExpr

        def __new__(cls, _0: VectorExpr) -> ScalarExpr.Norm: ...
        def __getitem__(self, key: int, /) -> VectorExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class NormSquared(ScalarExpr):
        _0: VectorExpr

        def __new__(cls, _0: VectorExpr) -> ScalarExpr.NormSquared: ...
        def __getitem__(self, key: int, /) -> VectorExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class OccultationPercentage(ScalarExpr):
        """Computes the occultation percentage of the back_frame due to the front_frame. Aberration correction is that of the state spec."""

        back_frame: astro.Frame
        front_frame: astro.Frame

        def __new__(
            cls, back_frame: astro.Frame, front_frame: astro.Frame
        ) -> ScalarExpr.OccultationPercentage:
            """Computes the occultation percentage of the back_frame due to the front_frame. Aberration correction is that of the state spec."""
        __match_args__: tuple[str, ...] = ("back_frame", "front_frame")

    @typing.final
    class PolarRadius(ScalarExpr):
        celestial_object: int

        def __new__(cls, celestial_object: int) -> ScalarExpr.PolarRadius: ...
        __match_args__: tuple[str, ...] = ("celestial_object",)

    @typing.final
    class Powf(ScalarExpr):
        n: float
        scalar: ScalarExpr

        def __new__(cls, scalar: ScalarExpr, n: float) -> ScalarExpr.Powf: ...
        __match_args__: tuple[str, ...] = ("scalar", "n")

    @typing.final
    class Powi(ScalarExpr):
        n: int
        scalar: ScalarExpr

        def __new__(cls, scalar: ScalarExpr, n: int) -> ScalarExpr.Powi: ...
        __match_args__: tuple[str, ...] = ("scalar", "n")

    @typing.final
    class RangeFromLocation(ScalarExpr):
        location_id: int
        obstructing_body: astro.Frame | None

        def __new__(
            cls, location_id: int, obstructing_body: astro.Frame | None
        ) -> ScalarExpr.RangeFromLocation: ...
        __match_args__: tuple[str, ...] = ("location_id", "obstructing_body")

    @typing.final
    class RangeRateFromLocation(ScalarExpr):
        location_id: int
        obstructing_body: astro.Frame | None

        def __new__(
            cls, location_id: int, obstructing_body: astro.Frame | None
        ) -> ScalarExpr.RangeRateFromLocation: ...
        __match_args__: tuple[str, ...] = ("location_id", "obstructing_body")

    @typing.final
    class RicDiff(ScalarExpr):
        _0: StateSpec

        def __new__(cls, _0: StateSpec) -> ScalarExpr.RicDiff: ...
        def __getitem__(self, key: int, /) -> StateSpec: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class SemiMajorEquatorialRadius(ScalarExpr):
        celestial_object: int

        def __new__(
            cls, celestial_object: int
        ) -> ScalarExpr.SemiMajorEquatorialRadius: ...
        __match_args__: tuple[str, ...] = ("celestial_object",)

    @typing.final
    class SemiMinorEquatorialRadius(ScalarExpr):
        celestial_object: int

        def __new__(
            cls, celestial_object: int
        ) -> ScalarExpr.SemiMinorEquatorialRadius: ...
        __match_args__: tuple[str, ...] = ("celestial_object",)

    @typing.final
    class Sin(ScalarExpr):
        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Sin: ...
        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class SolarEclipsePercentage(ScalarExpr):
        """Computes the eclipsing percentage due to the eclipsing frame. Aberration correction is that of the state spec."""

        eclipsing_frame: astro.Frame

        def __new__(
            cls, eclipsing_frame: astro.Frame
        ) -> ScalarExpr.SolarEclipsePercentage:
            """Computes the eclipsing percentage due to the eclipsing frame. Aberration correction is that of the state spec."""
        __match_args__: tuple[str, ...] = ("eclipsing_frame",)

    @typing.final
    class Sqrt(ScalarExpr):
        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Sqrt: ...
        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class SunAngle(ScalarExpr):
        """Computes the Sun angle where observer_id is the ID of the spacecraft for example.
        If the frame of the state spec is in an Earth frame, then this computes the Sun Probe Earth angle.
        Refer to the sun_angle_deg function for detailed documentation."""

        observer_id: int

        def __new__(cls, observer_id: int) -> ScalarExpr.SunAngle:
            """Computes the Sun angle where observer_id is the ID of the spacecraft for example.
            If the frame of the state spec is in an Earth frame, then this computes the Sun Probe Earth angle.
            Refer to the sun_angle_deg function for detailed documentation."""
        __match_args__: tuple[str, ...] = ("observer_id",)

    @typing.final
    class Tan(ScalarExpr):
        _0: ScalarExpr

        def __new__(cls, _0: ScalarExpr) -> ScalarExpr.Tan: ...
        def __getitem__(self, key: int, /) -> ScalarExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class VectorX(ScalarExpr):
        _0: VectorExpr

        def __new__(cls, _0: VectorExpr) -> ScalarExpr.VectorX: ...
        def __getitem__(self, key: int, /) -> VectorExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class VectorY(ScalarExpr):
        _0: VectorExpr

        def __new__(cls, _0: VectorExpr) -> ScalarExpr.VectorY: ...
        def __getitem__(self, key: int, /) -> VectorExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class VectorZ(ScalarExpr):
        _0: VectorExpr

        def __new__(cls, _0: VectorExpr) -> ScalarExpr.VectorZ: ...
        def __getitem__(self, key: int, /) -> VectorExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    def evaluate(
        self,
        orbit: astro.Orbit,
        almanac: Almanac,
        ab_corr: typing.Optional[Aberration] = None,
    ) -> float:
        """Compute this ScalarExpr for the provided Orbit"""

    @classmethod
    def from_s_expr(cls, expr: str) -> ScalarExpr:
        """Convert the S-Expression to a ScalarExpr"""

    def to_s_expr(self) -> str:
        """Converts this ScalarExpr to its S-Expression"""

@typing.final
class StateSpec:
    """StateSpec allows defining a state from the target to the observer"""

    ab_corr: Aberration | None
    observer_frame: FrameSpec
    target_id: int

    def __new__(
        cls,
        target_id: int,
        observer_frame: FrameSpec,
        ab_corr: typing.Optional[Aberration] = None,
    ) -> StateSpec:
        """StateSpec allows defining a state from the target to the observer"""

    def evaluate(self, epoch: time.Epoch, almanac: Almanac) -> astro.Orbit:
        """Evaluate the orbital element enum variant for the provided orbit"""

    @classmethod
    def from_s_expr(cls, expr: str) -> StateSpec:
        """Convert the S-Expression to a StateSpec"""

    def to_s_expr(self) -> str:
        """Converts this StateSpec to its S-Expression"""

    def __eq__(self, value: object, /) -> bool:
        """Return self==value."""

    def __ge__(self, value: object, /) -> bool:
        """Return self>=value."""

    def __gt__(self, value: object, /) -> bool:
        """Return self>value."""

    def __le__(self, value: object, /) -> bool:
        """Return self<=value."""

    def __lt__(self, value: object, /) -> bool:
        """Return self<value."""

    def __ne__(self, value: object, /) -> bool:
        """Return self!=value."""

class VectorExpr:
    @typing.final
    class Add(VectorExpr):
        a: VectorExpr
        b: VectorExpr

        def __new__(cls, a: VectorExpr, b: VectorExpr) -> VectorExpr.Add: ...
        __match_args__: tuple[str, ...] = ("a", "b")

    @typing.final
    class CrossProduct(VectorExpr):
        """Cross product between two vector expression"""

        a: VectorExpr
        b: VectorExpr

        def __new__(cls, a: VectorExpr, b: VectorExpr) -> VectorExpr.CrossProduct:
            """Cross product between two vector expression"""
        __match_args__: tuple[str, ...] = ("a", "b")

    @typing.final
    class EccentricityVector(VectorExpr):
        """Eccentricity vector of this state specification"""

        _0: StateSpec

        def __new__(cls, _0: StateSpec) -> VectorExpr.EccentricityVector:
            """Eccentricity vector of this state specification"""

        def __getitem__(self, key: int, /) -> StateSpec: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Fixed(VectorExpr):
        """Vector with unspecified units, for arbitrary computations"""

        x: float
        y: float
        z: float

        def __new__(cls, x: float, y: float, z: float) -> VectorExpr.Fixed:
            """Vector with unspecified units, for arbitrary computations"""
        __match_args__: tuple[str, ...] = ("x", "y", "z")

    @typing.final
    class Negate(VectorExpr):
        """Negate a vector."""

        _0: VectorExpr

        def __new__(cls, _0: VectorExpr) -> VectorExpr.Negate:
            """Negate a vector."""

        def __getitem__(self, key: int, /) -> VectorExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class OrbitalMomentum(VectorExpr):
        """Orbital moment (H) vector of this state specification"""

        _0: StateSpec

        def __new__(cls, _0: StateSpec) -> VectorExpr.OrbitalMomentum:
            """Orbital moment (H) vector of this state specification"""

        def __getitem__(self, key: int, /) -> StateSpec: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Project(VectorExpr):
        """Multiplies the DCM of thr frame with this vector, thereby rotating it into the provided orthogonal frame, optionally projecting onto the plan, optionally projecting onto the plane"""

        frame: OrthogonalFrame
        plane: Plane | None
        v: VectorExpr

        def __new__(
            cls, v: VectorExpr, frame: OrthogonalFrame, plane: Plane | None
        ) -> VectorExpr.Project:
            """Multiplies the DCM of thr frame with this vector, thereby rotating it into the provided orthogonal frame, optionally projecting onto the plan, optionally projecting onto the plane"""
        __match_args__: tuple[str, ...] = ("v", "frame", "plane")

    @typing.final
    class Radius(VectorExpr):
        """Radius/position vector of this state specification"""

        _0: StateSpec

        def __new__(cls, _0: StateSpec) -> VectorExpr.Radius:
            """Radius/position vector of this state specification"""

        def __getitem__(self, key: int, /) -> StateSpec: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class Rotate(VectorExpr):
        dcm: DcmExpr
        v: VectorExpr

        def __new__(cls, v: VectorExpr, dcm: DcmExpr) -> VectorExpr.Rotate: ...
        __match_args__: tuple[str, ...] = ("v", "dcm")

    @typing.final
    class Unit(VectorExpr):
        """Unit vector of this vector expression, returns zero vector if norm less than 1e-12"""

        _0: VectorExpr

        def __new__(cls, _0: VectorExpr) -> VectorExpr.Unit:
            """Unit vector of this vector expression, returns zero vector if norm less than 1e-12"""

        def __getitem__(self, key: int, /) -> VectorExpr: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

    @typing.final
    class VecProjection(VectorExpr):
        """Vector projection of a onto b"""

        a: VectorExpr
        b: VectorExpr

        def __new__(cls, a: VectorExpr, b: VectorExpr) -> VectorExpr.VecProjection:
            """Vector projection of a onto b"""
        __match_args__: tuple[str, ...] = ("a", "b")

    @typing.final
    class Velocity(VectorExpr):
        """Velocity vector of this state specification"""

        _0: StateSpec

        def __new__(cls, _0: StateSpec) -> VectorExpr.Velocity:
            """Velocity vector of this state specification"""

        def __getitem__(self, key: int, /) -> StateSpec: ...
        def __len__(self) -> int:
            """Return len(self)."""
        __match_args__: tuple[str, ...] = ("_0",)

@typing.final
class VisibilityArc:
    aer_data: list[astro.AzElRange]
    fall: EventDetails
    location: astro.Location
    location_ref: str
    rise: EventDetails
    sample_rate: time.Duration

    def duration(self) -> time.Duration: ...
    def end_epoch(self) -> time.Epoch: ...
    def start_epoch(self) -> time.Epoch: ...
    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

def find_arc_intersections(
    timelines: list[list[EventArc]],
) -> list[tuple[time.Epoch, time.Epoch]]:
    """Finds the intersection of multiple event arc timelines.

    Input: A Vec where each element is a timeline (Vec<EventArc>)
    e.g., [ timeline_A_arcs, timeline_B_arcs, ... ]

    Output: A Vec of (Epoch, Epoch) windows where *all* timelines were active."""
