-- Latest planetary ephemerides, planetary constants, high precision Moon rotation, and daily Earth orientation parameter
{ files =
  [ { crc32 = Some 0x7286750a
    , uri =
        "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/de440s.bsp"
    }
  , { crc32 = Some 0x706c81b1
    , uri =
        "https://public-data.nyxspace.com/kernels/anise/1.0.0/pck11_earth_iers_tt.pca"
    }
  , { crc32 = Some 0x7ca1c151
    , uri =
        "https://public-data.nyxspace.com/kernels/anise/1.0.0/moon_fk_de440_250416.epa"
    }
  , { crc32 = Some 0xcde5ca7d
    , uri =
        "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/moon_pa_de440_200625.bpc"
    }
  , { crc32 = None Natural
    , uri =
        "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/earth_latest_high_prec.bpc"
    }
  ]
}
