from __future__ import annotations
import typing

def convert_fk(
    fk_file_path: str,
    anise_output_path: str,
    show_comments: typing.Optional[bool] = None,
    overwrite: typing.Optional[bool] = None,
) -> None:
    """Converts a KPL/FK file, that defines frame constants like fixed rotations, and frame name to ID mappings into the EulerParameterDataSet equivalent ANISE file.
    KPL/FK files must be converted into "EPA" (Euler Parameter ANISE) files before being loaded into ANISE."""

def convert_tpc(
    pck_file_path: str,
    gm_file_path: str,
    anise_output_path: str,
    overwrite: typing.Optional[bool] = None,
    use_iers_earth_gm: typing.Optional[bool] = None,
) -> None:
    """Converts two KPL/TPC files, one defining the planetary constants as text, and the other defining the gravity parameters, into the PlanetaryDataSet equivalent ANISE file.
    KPL/TPC files must be converted into "PCA" (Planetary Constant ANISE) files before being loaded into ANISE.
    Set `use_iers_earth_gm=True` to use the recommended IERS Technical Note 36 TT-compatible Earth GM (`398600.4415 km^3/s^2`, matching EGM2008)."""
