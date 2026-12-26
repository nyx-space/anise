from __future__ import annotations
from anise.astro import Ellipsoid as Ellipsoid
from anise import astro
from anise import rotation
import numpy
import typing

class FovShape:
    @typing.final
    class Conical(FovShape):
        """Circular Field of View (e.g., simple antenna, laser)"""

        half_angle_deg: float

        def __new__(cls, half_angle_deg: float) -> FovShape.Conical:
            """Circular Field of View (e.g., simple antenna, laser)"""
        __match_args__: tuple[str, ...] = ("half_angle_deg",)

    @typing.final
    class Rectangular(FovShape):
        """Rectangular Field of View (e.g., camera sensors)

        **Convention:** Assumes the instrument frame is defined such that:
        * +Z is the Boresight
        * +X is the "Width" direction
        * +Y is the "Height" direction"""

        x_half_angle_deg: float
        y_half_angle_deg: float

        def __new__(
            cls, x_half_angle_deg: float, y_half_angle_deg: float
        ) -> FovShape.Rectangular:
            """Rectangular Field of View (e.g., camera sensors)

            **Convention:** Assumes the instrument frame is defined such that:
            * +Z is the Boresight
            * +X is the "Width" direction
            * +Y is the "Height" direction"""
        __match_args__: tuple[str, ...] = ("x_half_angle_deg", "y_half_angle_deg")

@typing.final
class Instrument:
    """Instrument is defined by a mounting Euler Parameter, a mounting translation ("level arm"), and a field of view of the instrument.
    Notations: frame N is inertial; frame B is body; frame I is instrument."""

    fov: FovShape
    offset_i_km: numpy.ndarray
    q_to_i: rotation.Quaternion

    def __new__(
        cls, q_to_i: rotation.Quaternion, offset: numpy.ndarray, fov: FovShape
    ) -> Instrument:
        """Instrument is defined by a mounting Euler Parameter, a mounting translation ("level arm"), and a field of view of the instrument.
        Notations: frame N is inertial; frame B is body; frame I is instrument."""

    def footprint(
        self,
        sc_q_n_to_b: rotation.Quaternion,
        sc_state_target: astro.Orbit,
        q_n_to_target: rotation.Quaternion,
        resolution: int,
    ) -> list[astro.Orbit]:
        """Computes the footprint (swath) of the instrument on a target body.

        This function projects the edges of the Field of View onto the provided target ellipsoid.

        # Arguments
        * `sc_q_n_to_b` - The orientation of the spacecraft body relative to Inertial.
        * `sc_state_target` - The inertial state (position/velocity) of the spacecraft.
        * `q_n_to_target` - The orientation of the target body frame relative to Inertial.
        * `resolution` - The number of points to generate along the FOV boundary.

        # Returns
        A vector of `Orbit` objects, each representing a point on the surface of the target
        expressed in the `target_frame` (Fixed)."""

    def fov_margin_deg(
        self,
        sc_q_to_b: rotation.Quaternion,
        sc_state: astro.Orbit,
        target_state: astro.Orbit,
    ) -> float:
        """Calculates the angular margin to the FOV boundary in degrees.

        # Arguments
        * sc_q_to_b: rotation from the sc_state frame to the body frame in which is expressed the instrument rotation.
        * sc_state: state of the spacecraft, typically in an inertial frame
        * target_state: state of the target object in the same frame as the sc_state, e.g. IAU Moon if sc_state is in IAU Moon

        This is a continuous function suitable for event detection (root finding).
        * `> 0.0`: Target is INSIDE.
        * `< 0.0`: Target is OUTSIDE.
        * `= 0.0`: Target is ON THE BOUNDARY.

        NOTE: This call will return an error if the reference frames are not adequate.
        Example:
        - If the mounting rotation "from" frame does not match in sc_attitude_to_body "to" frame IDs
        - If the target state frame ID is not identical to the instrument's inertial state given the sc_attitude Euler Parameter."""

    def is_target_in_fov(
        self,
        sc_attitude_inertial_to_body: rotation.Quaternion,
        sc_state: astro.Orbit,
        target_state: astro.Orbit,
    ) -> bool:
        """Checks if a target is visible within the Field of View."""

    def transform_state(
        self, q_sc_to_b: rotation.Quaternion, sc_state: astro.Orbit
    ) -> tuple[rotation.Quaternion, astro.Orbit]:
        """Computes the state (orientation + Cartesian state) of the instrument
        at a specific instant, given the spacecraft's state.

        The quaternion carries no angular rate, so the returned velocity is the
        spacecraft velocity. Use transform_state_with_rate for a rotating body.

        NOTE: This call will return an error if the reference frames are not adequate.
        Example:
        - If the mounting quaterion (q_to_i) frame does not match in sc_attitude_to_body "to" frame IDs"""

    def transform_state_with_rate(
        self,
        q_sc_to_b: rotation.Quaternion,
        sc_state: astro.Orbit,
        omega_body_rad_s: numpy.ndarray,
    ) -> tuple[rotation.Quaternion, astro.Orbit]:
        """Transform the instrument state including the velocity of the rotating lever arm.
        Supply the body angular velocity relative to the spacecraft state's frame,
        expressed in body axes in radians per second."""

    def __repr__(self) -> str:
        """Return repr(self)."""

    def __str__(self) -> str:
        """Return str(self)."""
