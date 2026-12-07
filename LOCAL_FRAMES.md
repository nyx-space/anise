# Orbit-relative frames

ANISE's local orbital axes follow the [SANA Orbit-Relative Reference Frames
registry](https://sanaregistry.org/r/orbit_relative_reference_frames/).
The input Cartesian state must be expressed in an inertial frame.

Let r and v be position and velocity, and W = unit(r × v). Each row lists
the local X, Y and Z axes, expressed in the input inertial frame.

| Name | X | Y | Z |
| --- | --- | --- | --- |
| RSW (RIC/RTN) | unit(r) | W × unit(r) | W |
| VNC | unit(v) | W | unit(v) × W |
| TNW | unit(v) | W × unit(v) | W |
| NTW | unit(v) × W | unit(v) | W |
| LVLH | W × unit(r) | −W | −unit(r) |
| EQW | ascending-node direction E | W × E | W |
| PQW | periapsis direction P | W × P | W |

LVLH uses SANA's nadir-Z convention, not spacecraft-specific alternatives.
EQW is undefined for equatorial orbits. PQW is undefined for circular orbits
(eccentricity below ANISE's existing ECC_EPSILON). These cases return errors,
as do degenerate new-frame axes, rather than inventing a direction.

## Rotating versus quasi-inertial

Bare RSW/RIC/RTN, VNC, TNW, NTW and LVLH names default to `_ROTATING`.
Their full DCM includes the existing two-body, ±1 ms finite-difference derivative.
The corresponding `_INERTIAL` names select the same instantaneous axes with
no derivative, treating the local axes as fixed at the evaluation epoch.
This distinction affects velocity and 6×6 covariance transport. The derivative
is a two-body approximation, not a propagated mission-attitude solution.

EQW and PQW have only `_INERTIAL` entries in this registry. Bare EQW/PQW
therefore select those quasi-inertial definitions. EQW_ROTATING and PQW_ROTATING
are rejected. Sun-dependent NSW and topocentric SEZ are outside this
orbit-only LocalFrame interface; the existing SEZ methods remain separate.

`Orbit::dcm3x3_to_inertial(frame)` returns axes without a derivative;
`Orbit::dcm_to_inertial(frame)` respects the rotating/inertial selection.

## Names and file I/O

`LocalFrame::from_str` accepts the explicit names and the legacy short aliases.
`Display` emits an explicit SANA token (the legacy RCN alias remains RCN).
OEM covariance and OPM covariance/maneuver I/O preserve the existing RTN and
TNW output tokens for those rotating frames; newly supported frames use explicit
SANA tokens. RCN is written as RTN, preserving the existing OPM alias behavior
and its equivalent axes. Explicit inertial/rotating selections remain distinct. Existing RIC/VNC/RCN/TNW enum variants
remain available, as do their old Serde spellings. The new inertial variants
are RICInertial, VNCInertial, TNWInertial, NTWInertial and LVLHInertial.

Python also provides `LocalFrame.from_name("NTW_INERTIAL")`; `str(frame)` gives
the explicit name. New enum variants require a wildcard when matching from
another crate, as LocalFrame is now non-exhaustive.
