from __future__ import annotations
from anise import Aberration
from anise import Almanac
from anise import astro
from anise import time
import typing

@typing.final
class Condition:
    """Defines an event condition"""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> Condition:
        """Defines an event condition"""
    Between: type = ...
    Equals: type = ...
    GreaterThan: type = ...
    LessThan: type = ...
    Maximum: type = ...
    Minimum: type = ...

@typing.final
class Event:
    """Defines a state parameter event finder from the desired value of the scalar expression to compute, precision on timing and value, and the aberration."""

    ab_corr: Aberration
    condition: Condition
    epoch_precision: time.Duration
    scalar: ScalarExpr

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        scalar: ScalarExpr,
        condition: Condition,
        epoch_precision: time.Duration,
        ab_corr: typing.Optional[Aberration] = None,
    ) -> Event:
        """Defines a state parameter event finder from the desired value of the scalar expression to compute, precision on timing and value, and the aberration."""

    @staticmethod
    def apoapsis() -> Event:
        """Apoapsis event finder, with an epoch precision of 0.1 seconds"""

    @staticmethod
    def eclipse(eclipsing_frame: astro.Frame) -> Event:
        """Eclipse event finder, including penumbras: returns events where the eclipsing percentage is greater than 1%."""

    def eval(self, orbit: astro.Orbit, almanac: Almanac) -> float:
        """Compute the event finding function of this event provided an Orbit and Almanac.
        If we're "in the event", the evaluation will be greater or equal to zero."""

    def eval_string(self, orbit: astro.Orbit, almanac: Almanac) -> str:
        """Pretty print the evaluation of this event for the provided Orbit and Almanac"""

    @staticmethod
    def from_s_expr(expr: str) -> Event:
        """Convert the S-Expression to a Event"""

    @staticmethod
    def penumbra(eclipsing_frame: astro.Frame) -> Event:
        """Penumbral eclipse event finder: returns events where the eclipsing percentage is greater than 1% and less than 99%."""

    @staticmethod
    def periapsis() -> Event:
        """Periapsis event finder, with an epoch precision of 0.1 seconds"""

    def to_s_expr(self) -> str:
        """Converts this Event to its S-Expression"""

    @staticmethod
    def total_eclipse(eclipsing_frame: astro.Frame) -> Event:
        """Total eclipse event finder: returns events where the eclipsing percentage is greater than 98.9%."""

    @staticmethod
    def visible_from_location_id(
        location_id: int,
        obstructing_body: typing.Optional[astro.Frame] = None,
        ab_corr: typing.Any = None,
    ) -> Event:
        """Report events where the object is above the terrain (or horizon if terrain is not set) when seen from the provided location ID."""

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
class EventArc:
    fall: EventDetails
    rise: EventDetails

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> EventArc: ...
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
    next_value: float
    orbit: astro.Orbit
    pm_duration: time.Duration
    prev_value: float
    repr: str
    value: float

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> EventDetails:
        """Represents the details of an event occurring along a trajectory.

        `EventDetails` encapsulates the state at which a particular event occurs in a trajectory, along with additional information about the nature of the event. This struct is particularly useful for understanding the dynamics of the event, such as whether it represents a rising or falling edge, or if the edge is unclear."""

    def describe(self) -> str: ...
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
class EventEdge:
    """Enumerates the possible edges of an event in a trajectory.

    `EventEdge` is used to describe the nature of a trajectory event, particularly in terms of its temporal dynamics relative to a specified condition or threshold. This enum helps in distinguishing whether the event is occurring at a rising edge, a falling edge, or if the edge is unclear due to insufficient data or ambiguous conditions."""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> EventEdge:
        """Enumerates the possible edges of an event in a trajectory.

        `EventEdge` is used to describe the nature of a trajectory event, particularly in terms of its temporal dynamics relative to a specified condition or threshold. This enum helps in distinguishing whether the event is occurring at a rising edge, a falling edge, or if the edge is unclear due to insufficient data or ambiguous conditions."""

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
    Falling: EventEdge = ...
    LocalMax: EventEdge = ...
    LocalMin: EventEdge = ...
    Rising: EventEdge = ...
    Unclear: EventEdge = ...

@typing.final
class FrameSpec:
    """FrameSpec allows defining a frame that can be computed from another set of loaded frames, which include a center."""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> FrameSpec:
        """FrameSpec allows defining a frame that can be computed from another set of loaded frames, which include a center."""
    Loaded: type = ...
    Manual: type = ...

@typing.final
class OrbitalElement:
    """Orbital element defines all of the supported orbital elements in ANISE, which are all built from a State."""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> OrbitalElement:
        """Orbital element defines all of the supported orbital elements in ANISE, which are all built from a State."""

    def evaluate(self, orbit: astro.Orbit) -> float:
        """Evaluate the orbital element enum variant for the provided orbit"""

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

@typing.final
class OrthogonalFrame:
    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> OrthogonalFrame: ...
    XY: type = ...
    XZ: type = ...
    YZ: type = ...

@typing.final
class Plane:
    """Plane selector, sets the missing component to zero.
    For example, Plane::YZ will multiply the DCM by [[1, 0. 0], [0, 1, 0], [0, 0, 0]]"""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> Plane:
        """Plane selector, sets the missing component to zero.
        For example, Plane::YZ will multiply the DCM by [[1, 0. 0], [0, 1, 0], [0, 0, 0]]"""

    def __int__(self) -> None:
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

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls, scalars: list, state_spec: StateSpec) -> ReportScalars:
        """A basic report builder that can be serialized seperately from the execution.
        The scalars must be a tuple of (ScalarExpr, String) where the String is the alias (optional)."""

    @staticmethod
    def from_s_expr(expr: str) -> ReportScalars:
        """Convert the S-Expression to a report builder"""

    def to_s_expr(self) -> str:
        """Converts this report builder to its S-Expression"""

@typing.final
class ScalarExpr:
    """ScalarExpr defines a scalar computation from a (set of) vector expression(s)."""

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> ScalarExpr:
        """ScalarExpr defines a scalar computation from a (set of) vector expression(s)."""

    def evaluate(
        self,
        orbit: astro.Orbit,
        almanac: Almanac,
        ab_corr: typing.Optional[Aberration] = None,
    ) -> float:
        """Compute this ScalarExpr for the provided Orbit"""

    @staticmethod
    def from_s_expr(expr: str) -> ScalarExpr:
        """Convert the S-Expression to a ScalarExpr"""

    def to_s_expr(self) -> str:
        """Converts this ScalarExpr to its S-Expression"""
    Abs: type = ...
    Acos: type = ...
    Add: type = ...
    AngleBetween: type = ...
    ApparentSolarTime: type = ...
    Asin: type = ...
    Atan2: type = ...
    AzimuthFromLocation: type = ...
    BetaAngle: type = ...
    Constant: type = ...
    Cos: type = ...
    DotProduct: type = ...
    Element: type = ...
    ElevationFromLocation: type = ...
    Flattening: type = ...
    FovMargin: type = ...
    FovMarginToLocation: type = ...
    GravParam: type = ...
    Invert: type = ...
    LightTimeFromLocation: type = ...
    LocalSolarTime: type = ...
    LocalTimeAscNode: type = ...
    LocalTimeDescNode: type = ...
    MeanEquatorialRadius: type = ...
    Modulo: type = ...
    Mul: type = ...
    Negate: type = ...
    Norm: type = ...
    NormSquared: type = ...
    OccultationPercentage: type = ...
    PolarRadius: type = ...
    Powf: type = ...
    Powi: type = ...
    RangeFromLocation: type = ...
    RangeRateFromLocation: type = ...
    RicDiff: type = ...
    SemiMajorEquatorialRadius: type = ...
    SemiMinorEquatorialRadius: type = ...
    Sin: type = ...
    SolarEclipsePercentage: type = ...
    Sqrt: type = ...
    SunAngle: type = ...
    Tan: type = ...
    VectorX: type = ...
    VectorY: type = ...
    VectorZ: type = ...

@typing.final
class StateSpec:
    """StateSpec allows defining a state from the target to the observer"""

    ab_corr: Aberration
    observer_frame: FrameSpec
    target_id: FrameSpec

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(
        cls,
        target_id: typing.Any,
        observer_frame: FrameSpec,
        ab_corr: typing.Optional[Aberration] = None,
    ) -> StateSpec:
        """StateSpec allows defining a state from the target to the observer"""

    def evaluate(self, epoch: time.Epoch, almanac: Almanac) -> astro.Orbit:
        """Evaluate the orbital element enum variant for the provided orbit"""

    @staticmethod
    def from_s_expr(expr: str) -> StateSpec:
        """Convert the S-Expression to a StateSpec"""

    def to_s_expr(self) -> str:
        """Converts this StateSpec to its S-Expression"""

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
class VectorExpr:
    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> VectorExpr: ...
    Add: type = ...
    CrossProduct: type = ...
    EccentricityVector: type = ...
    Fixed: type = ...
    Negate: type = ...
    OrbitalMomentum: type = ...
    Project: type = ...
    Radius: type = ...
    Rotate: type = ...
    Unit: type = ...
    VecProjection: type = ...
    Velocity: type = ...

@typing.final
class VisibilityArc:
    aer_data: list
    fall: EventDetails
    location: astro.Location
    location_ref: str
    rise: EventDetails
    sample_rate: time.Duration

    def __init__(self, *args: typing.Any, **kwargs: typing.Any) -> None:
        """Initialize self.  See help(type(self)) for accurate signature."""

    def __new__(cls) -> VisibilityArc: ...
    def duration(self) -> time.Duration: ...
    def end_epoch(self) -> time.Epoch: ...
    def start_epoch(self) -> time.Epoch: ...
    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""

def find_arc_intersections(timelines: list[list[EventArc]]) -> list[tuple]:
    """Finds the intersection of multiple event arc timelines.

    Input: A Vec where each element is a timeline (Vec<EventArc>)
    e.g., [ timeline_A_arcs, timeline_B_arcs, ... ]

    Output: A Vec of (Epoch, Epoch) windows where *all* timelines were active."""
